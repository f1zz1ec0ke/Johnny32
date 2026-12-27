// Load the built screensaver as the system does, and watch it. Run by
// check.sh, which sets JC_CONFIG so that nobody's settings are touched.

#import <Cocoa/Cocoa.h>
#import <IOSurface/IOSurface.h>
#import <QuartzCore/QuartzCore.h>
#import <ScreenSaver/ScreenSaver.h>
#include <dlfcn.h>
#include <mach/mach.h>
#include <malloc/malloc.h>
#include <sys/resource.h>

#include "johnny_saver.h"

static int failures = 0;

static void check(BOOL ok, NSString *what) {
    printf("%s  %s\n", ok ? "ok  " : "FAIL", what.UTF8String);
    failures += !ok;
}

static void spin(double seconds) {
    NSDate *until = [NSDate dateWithTimeIntervalSinceNow:seconds];
    while (until.timeIntervalSinceNow > 0) {
        [NSRunLoop.mainRunLoop runMode:NSDefaultRunLoopMode beforeDate:until];
    }
}

static CALayer *island(ScreenSaverView *view) {
    return view.layer.sublayers[0];
}

static NSString *settings(void) {
    return [NSString stringWithContentsOfFile:@(getenv("JC_CONFIG"))
                                     encoding:NSUTF8StringEncoding
                                        error:NULL];
}

/// How many different pictures a view shows in `seconds`.
static int pictures(ScreenSaverView *view, double seconds) {
    int count = 0;
    id last = island(view).contents;
    NSDate *until = [NSDate dateWithTimeIntervalSinceNow:seconds];
    while (until.timeIntervalSinceNow > 0) {
        spin(0.005);
        id now = island(view).contents;
        count += now != last;
        last = now;
    }
    return count;
}

static ScreenSaverView *display(Class class, NSRect frame, BOOL preview) {
    ScreenSaverView *view = [[class alloc] initWithFrame:frame isPreview:preview];
    NSWindow *window = [[NSWindow alloc] initWithContentRect:frame
                                                   styleMask:NSWindowStyleMaskBorderless
                                                     backing:NSBackingStoreBuffered
                                                       defer:NO];
    window.releasedWhenClosed = NO;
    [window.contentView addSubview:view];
    [window orderFront:nil];
    // The view does not keep its window, and the system's outlive all this.
    static NSMutableArray *windows;
    windows = windows ?: [NSMutableArray array];
    [windows addObject:window];
    return view;
}

/// The pixels of an image, `0x00RRGGBB`, top row first.
static NSData *pixels(CGImageRef image) {
    size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
    NSMutableData *data = [NSMutableData dataWithLength:width * height * sizeof(uint32_t)];
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGBitmapInfo layout =
        (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | (CGBitmapInfo)kCGBitmapByteOrder32Little;
    CGContextRef context = CGBitmapContextCreate(data.mutableBytes, width, height, 8,
                                                 width * sizeof(uint32_t), space, layout);
    CGContextDrawImage(context, CGRectMake(0, 0, width, height), image);
    CGContextRelease(context);
    CGColorSpaceRelease(space);
    uint32_t *all = data.mutableBytes;
    for (size_t i = 0; i < width * height; i++) {
        all[i] &= 0xFFFFFF;
    }
    return data;
}

/// The middle of each of the engine's dots in an image of its picture: the
/// picture itself, if the dots are where they should be and sharp.
static NSData *dots(CGImageRef image) {
    size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
    const uint32_t *all = pixels(image).bytes;
    NSMutableData *data = [NSMutableData dataWithLength:JC_WIDTH * JC_HEIGHT * sizeof(uint32_t)];
    uint32_t *dot = data.mutableBytes;
    for (size_t y = 0; y < JC_HEIGHT; y++) {
        for (size_t x = 0; x < JC_WIDTH; x++) {
            *dot++ = all[(2 * y + 1) * height / (2 * JC_HEIGHT) * width +
                         (2 * x + 1) * width / (2 * JC_WIDTH)];
        }
    }
    return data;
}

/// How far apart two pictures are where they differ most, of 255.
static int apart(NSData *one, const uint32_t *two) {
    const uint32_t *dot = one.bytes;
    int most = 0;
    for (size_t i = 0; i < JC_WIDTH * JC_HEIGHT; i++) {
        for (int shift = 0; shift < 24; shift += 8) {
            most = MAX(most, abs((int)(dot[i] >> shift & 255) - (int)(two[i] >> shift & 255)));
        }
    }
    return most;
}

/// What a view is showing, whichever way it does that.
static CGImageRef contents(ScreenSaverView *view) {
    id shown = island(view).contents;
    if (![shown isKindOfClass:IOSurface.class]) {
        return (__bridge CGImageRef)shown;
    }
    IOSurface *surface = shown;
    [surface lockWithOptions:kIOSurfaceLockReadOnly seed:NULL];
    size_t stride = (size_t)surface.bytesPerRow, height = (size_t)surface.height;
    NSData *bytes = [NSData dataWithBytes:surface.baseAddress length:stride * height];
    [surface unlockWithOptions:kIOSurfaceLockReadOnly seed:NULL];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)bytes);
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGBitmapInfo layout =
        (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | (CGBitmapInfo)kCGBitmapByteOrder32Little;
    CGImageRef image = CGImageCreate((size_t)surface.width, height, 8, 32, stride, space, layout,
                                     provider, NULL, false, kCGRenderingIntentDefault);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return (CGImageRef)CFAutorelease(image);
}

/// A view that the picture does not go into a whole number of times.
static void compareEnlarged(ScreenSaverView *view, const uint32_t *want) {
    CGFloat scale = view.window.backingScaleFactor;
    size_t width = (size_t)(view.bounds.size.width * scale);
    size_t height = (size_t)(view.bounds.size.height * scale);
    CGImageRef shown = contents(view);
    BOOL fits = CGImageGetWidth(shown) == width && CGImageGetHeight(shown) == height &&
                CGRectEqualToRect(island(view).frame, view.bounds);
    check(fits, [NSString stringWithFormat:@"the island is enlarged to %zu by %zu pixels", width,
                                           height]);
    if (!fits) {
        return;
    }
    JCEnlarger *enlarger = jc_enlarger_new(width, height);
    size_t first = 0, lines = 0;
    const uint32_t *even = jc_enlarge(enlarger, want, &first, &lines);
    check(memcmp(pixels(shown).bytes, even, width * height * sizeof *even) == 0,
          @"with every dot the same size");
    jc_enlarger_free(enlarger);
    check(apart(dots(shown), want) == 0, @"and each its own colour");

    // And after the window server has had it. Newer SDKs leave this function
    // out, and newer systems may, but a program could always see its own
    // windows with it.
    typedef CGImageRef (*Capture)(CGRect, uint32_t, uint32_t, uint32_t);
    Capture capture = (Capture)dlsym(RTLD_DEFAULT, "CGWindowListCreateImage");
    CGImageRef seen = capture ? capture(CGRectNull, kCGWindowListOptionIncludingWindow,
                                        (uint32_t)view.window.windowNumber,
                                        kCGWindowImageBoundsIgnoreFraming |
                                            kCGWindowImageBestResolution)
                              : NULL;
    if (!seen || CGImageGetWidth(seen) != width || CGImageGetHeight(seen) != height) {
        printf("--    no picture of the window itself (%zu by %zu)\n",
               seen ? CGImageGetWidth(seen) : 0, seen ? CGImageGetHeight(seen) : 0);
    } else {
        // Through the display's own colours and back.
        int most = apart(dots(seen), want);
        check(most <= 8, [NSString stringWithFormat:@"and so it is in the window (%d of 255 off)",
                                                    most]);
    }
    CGImageRelease(seen);
}

/// Seconds of processor that this program has used, or the window server.
static double used(BOOL server) {
    if (server) {
        FILE *ps = popen("ps -axo time,comm | grep '[W]indowServer$'", "r");
        double minutes = 0, seconds = 0;
        if (fscanf(ps, "%lf:%lf", &minutes, &seconds) != 2) {
            minutes = seconds = 0;
        }
        pclose(ps);
        return minutes * 60 + seconds;
    }
    struct rusage r;
    getrusage(RUSAGE_SELF, &r);
    return r.ru_utime.tv_sec + r.ru_stime.tv_sec + (r.ru_utime.tv_usec + r.ru_stime.tv_usec) / 1e6;
}

/// Run one view by itself and see what it takes.
static void measure(ScreenSaverView *view) {
    [view startAnimation];
    spin(0.5);
    double own = used(NO), server = used(YES);
    int count = pictures(view, 4);
    own = used(NO) - own;
    server = used(YES) - server;
    CGImageRef shown = contents(view);
    check(count >= 40, [NSString stringWithFormat:@"%zu by %zu keeps up: %d in 4s, for %.0f%% of a "
                                                  @"processor and %.0f%% in the window server",
                                                  CGImageGetWidth(shown), CGImageGetHeight(shown),
                                                  count, own * 25, server * 25]);
    [view stopAnimation];
}

/// Memory this program has asked for and not given back.
static double heap(void) {
    malloc_statistics_t all;
    malloc_zone_statistics(NULL, &all);
    return all.size_in_use / 1048576.0;
}

/// All the memory the system counts against this program. It includes some that
/// was given back, which is kept for a while in case it is wanted again.
static double footprint(void) {
    task_vm_info_data_t all;
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&all, &count);
    return all.phys_footprint / 1048576.0;
}

/// The system keeps the views it is done with and makes new ones, so what they
/// keep adds up.
static void putAway(Class class, NSRect frame) {
    NSHashTable *surfaces = [NSHashTable weakObjectsHashTable];
    NSMutableString *footprints = [NSMutableString string];
    double before = heap(), most = 0, first = 0, last = 0;
    NSUInteger seen = 0;
    for (int i = 0; i < 8; i++) {
        @autoreleasepool {
            ScreenSaverView *view = display(class, frame, YES);
            [view startAnimation];
            for (int j = 0; j < 7; j++) {
                spin(0.1);
                id shown = island(view).contents;
                if (shown) {
                    [surfaces addObject:shown];
                }
            }
            most = MAX(most, heap() - before);
            seen = MAX(seen, surfaces.allObjects.count);
            [view stopAnimation];
            // What it does by itself after half a minute.
            [view performSelectorOnMainThread:@selector(clear) withObject:nil waitUntilDone:YES];
        }
        spin(0.3);
        last = footprint();
        first = i ? first : last;
        [footprints appendFormat:@" %.0f", last];
    }
    double after = heap() - before;
    NSUInteger kept = surfaces.allObjects.count;
    check(most > 20 && after < 5,
          [NSString stringWithFormat:@"views that are put away give back their memory: %.0f MB, "
                                     @"then %.0f",
                                     most, after]);
    check(seen > 1 && kept == 0,
          [NSString stringWithFormat:@"and what they shared with the window server: %lu, then %lu",
                                     (unsigned long)seen, (unsigned long)kept]);
    // One picture of this size from each would be 24 MB a time.
    check(last - first < 100,
          [NSString stringWithFormat:@"so eight of them do not add up:%@ MB", footprints]);
}

/// Draw a view as high as the engine's picture and wider, and hold it to that
/// picture. Actual size, because Core Graphics smooths what it enlarges here;
/// the window server, which is what enlarges it on a display, does not.
static void comparePicture(ScreenSaverView *view, const uint32_t *want) {
    int width = (int)view.bounds.size.width, height = (int)view.bounds.size.height;
    uint32_t *got = calloc((size_t)width * (size_t)height, sizeof *got);
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGBitmapInfo layout =
        (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | (CGBitmapInfo)kCGBitmapByteOrder32Little;
    CGContextRef context = CGBitmapContextCreate(got, (size_t)width, (size_t)height, 8,
                                                 (size_t)width * 4, space, layout);
    [view.layer renderInContext:context];
    CGContextRelease(context);
    CGColorSpaceRelease(space);

    int left = (width - JC_WIDTH) / 2;
    int wrong = 0, lit = 0, spill = 0;
    for (int y = 0; y < height; y++) {
        for (int x = 0; x < width; x++) {
            uint32_t pixel = got[y * width + x] & 0xFFFFFF;
            if (x < left || x >= width - left) {
                spill += pixel != 0;
                continue;
            }
            uint32_t source = want[y * JC_WIDTH + x - left] & 0xFFFFFF;
            lit += source != 0;
            for (int shift = 0; shift < 24; shift += 8) {
                if (abs((int)(pixel >> shift & 255) - (int)(source >> shift & 255)) > 2) {
                    wrong++;
                    break;
                }
            }
        }
    }
    free(got);
    check(lit > width * height / 10, @"the title card is not a black screen");
    check(wrong == 0,
          [NSString stringWithFormat:@"every pixel is the engine's (%d differ)", wrong]);
    check(spill == 0, [NSString stringWithFormat:@"black either side (%d are not)", spill]);
}

static NSButton *button(NSView *view, NSString *title) {
    if ([view isKindOfClass:NSButton.class] && [((NSButton *)view).title isEqual:title]) {
        return (NSButton *)view;
    }
    for (NSView *child in view.subviews) {
        NSButton *found = button(child, title);
        if (found) {
            return found;
        }
    }
    return nil;
}

int main(int argc, const char **argv) {
    @autoreleasepool {
        if (argc != 2 || !getenv("JC_CONFIG")) {
            fprintf(stderr, "run check.sh instead\n");
            return 2;
        }
        [NSApplication.sharedApplication
            setActivationPolicy:NSApplicationActivationPolicyAccessory];
        NSBundle *bundle = [NSBundle bundleWithPath:@(argv[1])];
        NSError *error = nil;
        BOOL loaded = [bundle loadAndReturnError:&error];
        check(loaded, [NSString stringWithFormat:@"the bundle loads%@",
                                                 error ? error.localizedDescription : @""]);
        Class class = bundle.principalClass;
        check([class isSubclassOfClass:ScreenSaverView.class], @"its class is a ScreenSaverView");
        if (failures) {
            return 1;
        }

        // The title card stays put, so there is a picture to compare. Both
        // views say they are previews, as legacyScreenSaver makes them.
        setenv("JC_INTRO", "1000000", 1);
        JCSaver *engine = jc_open(bundle.resourcePath.fileSystemRepresentation,
                                  getenv("JC_CONFIG"), 1, true);
        check(jc_error(engine) == NULL, @"the data is in the bundle");
        jc_step(engine, 0);
        check(jc_step(engine, 100), @"the engine draws its title card");
        ScreenSaverView *one = display(class, NSMakeRect(0, 0, 800, JC_HEIGHT), YES);
        ScreenSaverView *two = display(class, NSMakeRect(0, 0, 1440, 960), YES);
        ScreenSaverView *three = display(class, NSMakeRect(0, 0, 1440, 1080), YES);
        [one startAnimation];
        [two startAnimation];
        [three startAnimation];
        spin(0.5);
        comparePicture(one, jc_picture(engine));
        check(CGRectEqualToRect(island(two).frame, CGRectMake(80, 0, 1280, 960)),
              @"a bigger display gets a bigger island, in proportion");
        check([island(two).magnificationFilter isEqual:kCAFilterNearest], @"with square pixels");
        compareEnlarged(three, jc_picture(engine));
        jc_close(engine);
        [one stopAnimation];
        [two stopAnimation];
        [three stopAnimation];

        setenv("JC_INTRO", "0", 1);
        [one startAnimation];
        [two startAnimation];
        [three startAnimation];
        int count = pictures(one, 4);
        check(count >= 50 && count <= 74,
              [NSString stringWithFormat:@"it runs at the engine's pace: %d in 4s of 73", count]);
        NSData *shown = dots(contents(one));
        check([shown isEqual:dots(contents(two))] && [shown isEqual:dots(contents(three))],
              @"every display shows one island");
        check([settings() containsString:@"NumDays=1"], @"the story is kept while it runs");

        [NSDistributedNotificationCenter.defaultCenter
            postNotificationName:@"com.apple.screensaver.willstop"
                          object:nil
                        userInfo:nil
              deliverImmediately:YES];
        spin(0.5);
        check(pictures(one, 1) == 0, @"it stops when the screensaver goes away");
        [one startAnimation];
        check(pictures(one, 1) > 5, @"and starts again");
        [one stopAnimation];
        check(pictures(one, 1) == 0, @"it stops when it is told to");

        CGFloat scale = one.window.backingScaleFactor;
        measure(two);
        measure(three);
        NSRect large = NSMakeRect(0, 0, 2880 / scale, 2160 / scale);
        measure(display(class, large, YES));
        putAway(class, large);

        ScreenSaverView *thumbnail = display(class, NSMakeRect(0, 0, 296, 184), YES);
        [thumbnail startAnimation];
        check(pictures(thumbnail, 1) > 5, @"the thumbnail runs");

        check(thumbnail.hasConfigureSheet, @"there are options");
        NSWindow *sheet = thumbnail.configureSheet;
        check(sheet.frame.size.width > 200 && sheet.frame.size.height > 150,
              [NSString stringWithFormat:@"the options are laid out: %@",
                                         NSStringFromSize(sheet.frame.size)]);
        [button(sheet.contentView, @"Clouds") performClick:nil];
        [button(sheet.contentView, @"OK") performClick:nil];
        NSString *after = settings();
        check([after containsString:@"Clouds=0"] && [after containsString:@"Waves=1"] &&
                  [after containsString:@"StartTime=900"] && [after containsString:@"Speed=100"],
              @"OK saves what changed and nothing else");
        check([after containsString:@"NumDays=1"], @"and leaves the story alone");
        check(pictures(thumbnail, 1) > 5, @"the thumbnail starts over with them");
        [thumbnail stopAnimation];

        // Run the engine flat out until it asks for a sound. They are all of
        // one kind: 8-bit mono at 11,025 Hz.
        engine = jc_open(bundle.resourcePath.fileSystemRepresentation, getenv("JC_CONFIG"), 1,
                         false);
        size_t length = 0;
        const uint8_t *wave = NULL;
        for (uint64_t now = 0; !wave && now < 600000; now += 55) {
            jc_step(engine, now);
            wave = jc_take_sound(engine, &length);
        }
        NSSound *sound = wave ? [[NSSound alloc] initWithData:[NSData dataWithBytes:wave
                                                                             length:length]]
                              : nil;
        check(sound.duration > 0, @"the sounds are ones a Mac can play");
        jc_close(engine);

        setenv("JC_DATA", "/nowhere", 1);
        [one startAnimation];
        CATextLayer *text = (CATextLayer *)one.layer.sublayers[1];
        check(!text.hidden && [text.string containsString:@"RESOURCE.001 in /nowhere"],
              @"missing data is a message on the screen");
        [one stopAnimation];

        printf("%d failed\n", failures);
        return failures != 0;
    }
}
