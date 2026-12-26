// The macOS screensaver.
//
// The system loads this bundle into a process of its own, makes one view per
// display and another for the thumbnail in System Settings, and tells each to
// start. The engine is behind johnny_saver.h; this file puts its picture on
// the screen, plays its sounds and asks for the options.
//
// Two habits of that process, legacyScreenSaver, shape what is below:
//
//  * Since Sonoma it seldom calls `stopAnimation` when the screensaver goes
//    away, keeps the views, and makes new ones next time. So the engine
//    belongs to a player the views share, and the player also listens for the
//    notification the system posts when the screen comes back.
//  * It is sandboxed. It can read its own bundle, which is why `build.sh`
//    puts the data in there, and write to its own container, which is where
//    `NSApplicationSupportDirectory` leads and johnny.ini goes.

#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>
#import <ScreenSaver/ScreenSaver.h>
#include <time.h>

#include "johnny_saver.h"

@class JohnnyCastawayPlayer;

@interface JohnnyCastawayView : ScreenSaverView
- (void)show:(id)picture message:(NSString *)message;
- (void)clearSoon;
@end

static NSNotificationName const OptionsChanged = @"JohnnyCastawayOptionsChanged";

/// johnny.ini, or `JC_CONFIG` if that is set, as for the tools.
static NSString *configPath(void) {
    const char *given = getenv("JC_CONFIG");
    if (given) {
        return @(given);
    }
    NSFileManager *files = NSFileManager.defaultManager;
    NSURL *support = [files URLsForDirectory:NSApplicationSupportDirectory
                                   inDomains:NSUserDomainMask].firstObject;
    NSURL *folder = [support URLByAppendingPathComponent:@"Johnny Castaway" isDirectory:YES];
    [files createDirectoryAtURL:folder
        withIntermediateDirectories:YES
                         attributes:nil
                              error:NULL];
    return [folder URLByAppendingPathComponent:@"johnny.ini"].path;
}

#pragma mark - The player

/// One engine, and the views its picture is on. Every display shows the same
/// island, as on Windows, and there is one set of noises however many there
/// are. The thumbnail in System Settings has a player to itself, which is
/// silent and leaves the story alone.
@interface JohnnyCastawayPlayer : NSObject
+ (instancetype)shared;
- (instancetype)initForPreview:(BOOL)preview;
- (void)add:(JohnnyCastawayView *)view;
- (void)remove:(JohnnyCastawayView *)view;
@end

@implementation JohnnyCastawayPlayer {
    BOOL _preview;
    BOOL _asleep;
    NSHashTable<JohnnyCastawayView *> *_views;
    JCSaver *_saver;
    NSTimer *_timer;
    id _activity;
    NSSound *_sound;
    id _picture;
    NSString *_message;
}

+ (instancetype)shared {
    static JohnnyCastawayPlayer *player;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        player = [[JohnnyCastawayPlayer alloc] initForPreview:NO];
    });
    return player;
}

- (instancetype)initForPreview:(BOOL)preview {
    self = [super init];
    if (self) {
        _preview = preview;
        _views = [NSHashTable weakObjectsHashTable];
        [NSNotificationCenter.defaultCenter addObserver:self
                                               selector:@selector(optionsChanged:)
                                                   name:OptionsChanged
                                                 object:nil];
        NSNotificationCenter *workspace = NSWorkspace.sharedWorkspace.notificationCenter;
        [workspace addObserver:self
                      selector:@selector(displaysSlept:)
                          name:NSWorkspaceScreensDidSleepNotification
                        object:nil];
        [workspace addObserver:self
                      selector:@selector(displaysWoke:)
                          name:NSWorkspaceScreensDidWakeNotification
                        object:nil];
        if (!preview) {
            // Delivered at once: by default these wait until the process is
            // the active application, and this one never is.
            [NSDistributedNotificationCenter.defaultCenter
                       addObserver:self
                          selector:@selector(screensaverWillStop:)
                              name:@"com.apple.screensaver.willstop"
                            object:nil
                suspensionBehavior:NSNotificationSuspensionBehaviorDeliverImmediately];
        }
    }
    return self;
}

- (void)dealloc {
    [NSNotificationCenter.defaultCenter removeObserver:self];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
    [self close];
}

- (void)add:(JohnnyCastawayView *)view {
    [_views addObject:view];
    if (_saver) {
        [view show:_picture message:_message];
    } else {
        [self open];
    }
}

- (void)remove:(JohnnyCastawayView *)view {
    if (![_views containsObject:view]) {
        return;
    }
    [_views removeObject:view];
    [view clearSoon];
    if (_views.allObjects.count == 0) {
        [self close];
    }
}

- (void)open {
    NSString *data = [NSBundle bundleForClass:self.class].resourcePath;
    _saver = jc_open(data.fileSystemRepresentation, configPath().fileSystemRepresentation,
                     arc4random(), _preview);
    _picture = nil;
    const char *error = jc_error(_saver);
    _message = error ? @(error) : nil;
    [self show];
    [self startOrStop];
}

- (void)close {
    if (_saver) {
        jc_close(_saver);
        _saver = NULL;
    }
    [self startOrStop];
}

/// The timer runs while there is an engine to drive and a display to see it.
- (void)startOrStop {
    BOOL wanted = _saver && !_message && !_asleep;
    if (wanted == (_timer != nil)) {
        return;
    }
    if (!wanted) {
        [_timer invalidate];
        _timer = nil;
        [_sound stop];
        _sound = nil;
        [NSProcessInfo.processInfo endActivity:_activity];
        _activity = nil;
        return;
    }
    __weak JohnnyCastawayPlayer *weak = self;
    _timer = [NSTimer timerWithTimeInterval:jc_interval(_saver)
                                    repeats:YES
                                      block:^(NSTimer *timer) {
                                          (void)timer;
                                          [weak step];
                                      }];
    [NSRunLoop.mainRunLoop addTimer:_timer forMode:NSRunLoopCommonModes];
    // To the system this looks like a background process with nothing to do,
    // and it slows the timers of those.
    _activity = [NSProcessInfo.processInfo
        beginActivityWithOptions:NSActivityUserInitiatedAllowingIdleSystemSleep
                          reason:@"Johnny Castaway is on the screen"];
}

- (void)step {
    // A view the system dropped without a word is no longer in the table.
    if (_views.allObjects.count == 0) {
        [self close];
        return;
    }
    time_t clock = time(NULL);
    struct tm *t = localtime(&clock);
    JCLocalTime local = {
        .year = t->tm_year + 1900,
        .month = (uint32_t)t->tm_mon + 1,
        .day = (uint32_t)t->tm_mday,
        .hour = (uint32_t)t->tm_hour,
        .minute = (uint32_t)t->tm_min,
    };
    BOOL drew = jc_step(_saver, (uint64_t)(CACurrentMediaTime() * 1000), local);

    const char *error = jc_error(_saver);
    if (error) {
        _message = @(error);
        _picture = nil;
        [self show];
        [self startOrStop];
        return;
    }
    size_t length = 0;
    const uint8_t *wave = jc_take_sound(_saver, &length);
    if (wave) {
        // One noise at a time: each cuts off the last, as `sndPlaySound` did.
        [_sound stop];
        _sound = [[NSSound alloc] initWithData:[NSData dataWithBytes:wave length:length]];
        [_sound play];
    }
    if (drew) {
        _picture = [self copyPicture];
        [self show];
    }
}

- (void)show {
    for (JohnnyCastawayView *view in _views.allObjects) {
        [view show:_picture message:_message];
    }
}

/// The engine's picture as a `CGImage`. The bytes are copied, because the
/// window server reads them while the engine draws the next one.
- (id)copyPicture {
    size_t stride = JC_WIDTH * sizeof(uint32_t);
    NSData *pixels = [NSData dataWithBytes:jc_picture(_saver) length:stride * JC_HEIGHT];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)pixels);
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGBitmapInfo layout =
        (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | (CGBitmapInfo)kCGBitmapByteOrder32Little;
    CGImageRef image = CGImageCreate(JC_WIDTH, JC_HEIGHT, 8, 32, stride, space, layout, provider,
                                     NULL, false, kCGRenderingIntentDefault);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return CFBridgingRelease(image);
}

- (void)screensaverWillStop:(NSNotification *)notification {
    (void)notification;
    for (JohnnyCastawayView *view in _views.allObjects) {
        [self remove:view];
    }
}

- (void)optionsChanged:(NSNotification *)notification {
    (void)notification;
    if (_saver) {
        [self close];
        [self open];
    }
}

- (void)displaysSlept:(NSNotification *)notification {
    (void)notification;
    _asleep = YES;
    [self startOrStop];
}

- (void)displaysWoke:(NSNotification *)notification {
    (void)notification;
    _asleep = NO;
    [self startOrStop];
}

@end

#pragma mark - The view

@implementation JohnnyCastawayView {
    JohnnyCastawayPlayer *_player;
    CALayer *_island;
    CATextLayer *_text;

    NSWindow *_sheet;
    NSButton *_sounds;
    NSButton *_clouds;
    NSButton *_waves;
    NSDatePicker *_dawn;
    NSPopUpButton *_speed;
}

- (instancetype)initWithFrame:(NSRect)frame isPreview:(BOOL)isPreview {
    self = [super initWithFrame:frame isPreview:isPreview];
    if (self) {
        // The player has its own timer; `animateOneFrame` has nothing to do.
        self.animationTimeInterval = 1;

        CALayer *root = [CALayer layer];
        root.backgroundColor = CGColorGetConstantColor(kCGColorBlack);
        self.layer = root;
        self.wantsLayer = YES;

        _island = [CALayer layer];
        // Square pixels when it is blown up, but not when it is the thumbnail.
        _island.magnificationFilter = kCAFilterNearest;
        _island.minificationFilter = kCAFilterLinear;
        [root addSublayer:_island];

        _text = [CATextLayer layer];
        _text.wrapped = YES;
        _text.alignmentMode = kCAAlignmentCenter;
        _text.foregroundColor = CGColorGetConstantColor(kCGColorWhite);
        _text.hidden = YES;
        [root addSublayer:_text];
        [self place];
    }
    return self;
}

- (void)setFrameSize:(NSSize)size {
    [super setFrameSize:size];
    [self place];
}

/// The largest 4:3 rectangle that fits, in the middle, with black around it.
- (void)place {
    CGSize size = self.bounds.size;
    CGFloat scale = MIN(size.width / JC_WIDTH, size.height / JC_HEIGHT);
    CGFloat w = JC_WIDTH * scale, h = JC_HEIGHT * scale;
    [CATransaction begin];
    CATransaction.disableActions = YES;
    _island.frame = CGRectMake((size.width - w) / 2, (size.height - h) / 2, w, h);
    _text.frame = CGRectInset(_island.frame, w / 12, h / 4);
    _text.fontSize = MAX(9, h / 28);
    _text.contentsScale = self.window ? self.window.backingScaleFactor : 2;
    [CATransaction commit];
}

- (void)show:(id)picture message:(NSString *)message {
    [CATransaction begin];
    CATransaction.disableActions = YES;
    _island.contents = picture;
    _text.string = message;
    _text.hidden = message == nil;
    [CATransaction commit];
}

/// Let go of the picture, but not until the system has had time to fade it.
- (void)clearSoon {
    [self performSelector:@selector(clear) withObject:nil afterDelay:30];
}

- (void)clear {
    [self show:nil message:nil];
}

- (void)startAnimation {
    [super startAnimation];
    [NSObject cancelPreviousPerformRequestsWithTarget:self selector:@selector(clear) object:nil];
    if (!_player) {
        // By size, because `isPreview` cannot be trusted: legacyScreenSaver
        // passes YES for whole displays too. The thumbnail is 296 by 184.
        NSSize size = self.bounds.size;
        BOOL whole = size.width > 400 && size.height > 300;
        _player = whole ? JohnnyCastawayPlayer.shared
                        : [[JohnnyCastawayPlayer alloc] initForPreview:YES];
    }
    [_player add:self];
}

- (void)stopAnimation {
    [super stopAnimation];
    [_player remove:self];
}

- (void)viewDidMoveToWindow {
    [super viewDidMoveToWindow];
    if (self.window) {
        [self place];
    } else {
        [_player remove:self];
    }
}

#pragma mark Options

- (BOOL)hasConfigureSheet {
    return YES;
}

static NSButton *checkbox(NSString *title, BOOL on) {
    NSButton *button = [NSButton checkboxWithTitle:title target:nil action:NULL];
    button.state = on ? NSControlStateValueOn : NSControlStateValueOff;
    return button;
}

static NSCalendar *gregorian(void) {
    return [NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian];
}

- (NSWindow *)configureSheet {
    JCOptions now = jc_load_options(configPath().fileSystemRepresentation);

    _sounds = checkbox(@"Sound effects", now.sounds);
    _clouds = checkbox(@"Clouds", now.clouds);
    _waves = checkbox(@"Waves", now.waves);

    // Any date without a change of clocks in it will do.
    NSDateComponents *dawn = [NSDateComponents new];
    dawn.year = 2001;
    dawn.month = 1;
    dawn.day = 1;
    dawn.hour = now.start_time / 100;
    dawn.minute = now.start_time % 100;
    _dawn = [NSDatePicker new];
    _dawn.datePickerStyle = NSDatePickerStyleTextFieldAndStepper;
    _dawn.datePickerElements = NSDatePickerElementFlagHourMinute;
    _dawn.dateValue = [gregorian() dateFromComponents:dawn];

    // The usual speeds, and whatever the file has if it is not one of them.
    NSMutableIndexSet *speeds = [NSMutableIndexSet indexSetWithIndex:now.speed];
    for (NSNumber *speed in @[ @25, @50, @75, @100, @125, @150, @200 ]) {
        [speeds addIndex:speed.unsignedIntegerValue];
    }
    _speed = [NSPopUpButton new];
    NSPopUpButton *menu = _speed;
    [speeds enumerateIndexesUsingBlock:^(NSUInteger speed, BOOL *stop) {
        (void)stop;
        [menu addItemWithTitle:[NSString stringWithFormat:@"%lu%%", (unsigned long)speed]];
        menu.lastItem.tag = (NSInteger)speed;
    }];
    [_speed selectItemWithTag:now.speed];

    NSTextField *note = [NSTextField
        labelWithString:@"His day is eight hours long, and the last two are night."];
    note.font = [NSFont systemFontOfSize:NSFont.smallSystemFontSize];
    note.textColor = NSColor.secondaryLabelColor;

    NSButton *cancel = [NSButton buttonWithTitle:@"Cancel"
                                          target:self
                                          action:@selector(dismissOptions:)];
    cancel.keyEquivalent = @"\033";
    NSButton *ok = [NSButton buttonWithTitle:@"OK" target:self action:@selector(saveOptions:)];
    ok.keyEquivalent = @"\r";

    NSView *none = NSGridCell.emptyContentView;
    NSGridView *grid = [NSGridView gridViewWithViews:@[
        @[ none, _sounds ],
        @[ none, _clouds ],
        @[ none, _waves ],
        @[ [NSTextField labelWithString:@"Johnny’s day begins at:"], _dawn ],
        @[ none, note ],
        @[ [NSTextField labelWithString:@"Speed:"], _speed ],
        @[ none, [NSStackView stackViewWithViews:@[ cancel, ok ]] ],
    ]];
    grid.rowSpacing = 8;
    grid.rowAlignment = NSGridRowAlignmentFirstBaseline;
    [grid columnAtIndex:0].xPlacement = NSGridCellPlacementTrailing;
    NSGridRow *buttons = [grid rowAtIndex:grid.numberOfRows - 1];
    buttons.topPadding = 12;
    [buttons cellAtIndex:1].xPlacement = NSGridCellPlacementTrailing;

    NSView *content = [NSView new];
    grid.translatesAutoresizingMaskIntoConstraints = NO;
    [content addSubview:grid];
    [NSLayoutConstraint activateConstraints:@[
        [grid.topAnchor constraintEqualToAnchor:content.topAnchor constant:20],
        [grid.bottomAnchor constraintEqualToAnchor:content.bottomAnchor constant:-20],
        [grid.leadingAnchor constraintEqualToAnchor:content.leadingAnchor constant:20],
        [grid.trailingAnchor constraintEqualToAnchor:content.trailingAnchor constant:-20],
    ]];

    _sheet = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 400, 300)
                                         styleMask:NSWindowStyleMaskTitled
                                           backing:NSBackingStoreBuffered
                                             defer:YES];
    _sheet.releasedWhenClosed = NO;
    _sheet.title = @"Johnny Castaway";
    _sheet.contentView = content;
    [_sheet setContentSize:content.fittingSize];
    return _sheet;
}

- (void)saveOptions:(id)sender {
    NSDateComponents *dawn = [gregorian() components:NSCalendarUnitHour | NSCalendarUnitMinute
                                            fromDate:_dawn.dateValue];
    JCOptions options = {
        .sounds = _sounds.state == NSControlStateValueOn,
        .clouds = _clouds.state == NSControlStateValueOn,
        .waves = _waves.state == NSControlStateValueOn,
        .start_time = (uint16_t)(dawn.hour * 100 + dawn.minute),
        .speed = (uint32_t)_speed.selectedTag,
    };
    NSString *path = configPath();
    if (!jc_save_options(path.fileSystemRepresentation, options)) {
        NSAlert *alert = [NSAlert new];
        alert.messageText = @"The options could not be saved.";
        alert.informativeText = path;
        [alert runModal];
    }
    [self dismissOptions:sender];
    [NSNotificationCenter.defaultCenter postNotificationName:OptionsChanged object:nil];
}

- (void)dismissOptions:(id)sender {
    (void)sender;
    if (_sheet.sheetParent) {
        [_sheet.sheetParent endSheet:_sheet];
    } else {
        [_sheet close];
    }
    _sheet = nil;
}

@end
