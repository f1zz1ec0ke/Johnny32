// Load the built screensaver as the system does, and watch it. Run by
// check.sh, which sets JC_CONFIG so that nobody's settings are touched.

#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <ScreenSaver/ScreenSaver.h>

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
    check(wrong == 0, [NSString stringWithFormat:@"every pixel is the engine's (%d differ)", wrong]);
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
        JCLocalTime noon = {.year = 2026, .month = 7, .day = 1, .hour = 12, .minute = 0};
        jc_step(engine, 0, noon);
        check(jc_step(engine, 100, noon), @"the engine draws its title card");
        ScreenSaverView *one = display(class, NSMakeRect(0, 0, 800, JC_HEIGHT), YES);
        ScreenSaverView *two = display(class, NSMakeRect(0, 0, 1440, 960), YES);
        [one startAnimation];
        [two startAnimation];
        spin(0.5);
        comparePicture(one, jc_picture(engine));
        check(CGRectEqualToRect(island(two).frame, CGRectMake(80, 0, 1280, 960)),
              @"a bigger display gets a bigger island, in proportion");
        check([island(two).magnificationFilter isEqual:kCAFilterNearest], @"with square pixels");
        jc_close(engine);
        [one stopAnimation];
        [two stopAnimation];

        setenv("JC_INTRO", "0", 1);
        [one startAnimation];
        [two startAnimation];
        int count = pictures(one, 4);
        check(count >= 50 && count <= 74,
              [NSString stringWithFormat:@"it runs at the engine's pace: %d in 4s of 73", count]);
        check(island(one).contents == island(two).contents, @"both displays show one island");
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
            jc_step(engine, now, noon);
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
