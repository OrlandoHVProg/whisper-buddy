#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import <objc/runtime.h>

bool wb_native_set_overlay_mode(void *window, bool enabled);
void wb_native_install_main_titlebar(void *window);
NSRect wb_native_overlay_resize_rect(NSRect start, NSRect bounds, NSSize minimum,
                                    NSPoint delta, bool upper, bool resizeHeight);
extern int CGSMainConnectionID(void);
extern CGError CGSGetWindowTags(int connection, CGWindowID window, uint64_t tags[2], size_t bitCount);

@interface WBProbeWindow : NSWindow
@property(nonatomic) BOOL focusable;
@end

@implementation WBProbeWindow
- (BOOL)canBecomeMainWindow { return self.focusable; }
- (BOOL)canBecomeKeyWindow { return self.focusable; }
@end

static bool check_state(const char *stage, NSWindow *window, bool nonactivating) {
    [CATransaction flush];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.1]];
    uint64_t tags[2] = {0};
    CGError status = CGSGetWindowTags(CGSMainConnectionID(), (CGWindowID)window.windowNumber, tags, 64);
    bool tagged = (tags[0] & (UINT64_C(1) << 16)) != 0;
    printf("%s: WindowServer=%d preventsActivation=%d canBecomeKey=%d canBecomeMain=%d class=%s sharingType=%lu\n",
           stage, status, tagged, window.canBecomeKeyWindow, window.canBecomeMainWindow,
           class_getName(object_getClass(window)), (unsigned long)window.sharingType);
    return window.sharingType == NSWindowSharingNone && status == kCGErrorSuccess && tagged == nonactivating
        && window.canBecomeKeyWindow != nonactivating && window.canBecomeMainWindow != nonactivating;
}

static bool check_main_titlebar(NSWindow *window) {
    const NSWindowStyleMask required = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
        | NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskFullSizeContentView;
    printf("Main titlebar style=%lu behavior=%lu hidden=%d transparent=%d close=%d minimize=%d zoom=%d\n",
           (unsigned long)window.styleMask, (unsigned long)window.collectionBehavior,
           window.titleVisibility == NSWindowTitleHidden, window.titlebarAppearsTransparent,
           [window standardWindowButton:NSWindowCloseButton].hidden,
           [window standardWindowButton:NSWindowMiniaturizeButton].hidden,
           [window standardWindowButton:NSWindowZoomButton].hidden);
    return (window.styleMask & required) == required && window.titleVisibility == NSWindowTitleHidden
        && window.titlebarAppearsTransparent
        && [window standardWindowButton:NSWindowCloseButton].hidden
        && [window standardWindowButton:NSWindowMiniaturizeButton].hidden
        && [window standardWindowButton:NSWindowZoomButton].hidden;
}

static bool check_resize_geometry(void) {
    const NSRect start = NSMakeRect(-800, 200, 690, 480);
    const NSRect bounds = NSMakeRect(-1440, 40, 1440, 860);
    const NSSize minimum = NSMakeSize(510, 365);
    bool upper = NSEqualRects(
        wb_native_overlay_resize_rect(start, bounds, minimum, NSMakePoint(-150, 100), true, true),
        NSMakeRect(-950, 200, 840, 580));
    bool lower = NSEqualRects(
        wb_native_overlay_resize_rect(start, bounds, minimum, NSMakePoint(90, -60), false, true),
        NSMakeRect(-710, 140, 600, 540));
    bool maxScreen = NSEqualRects(
        wb_native_overlay_resize_rect(start, bounds, minimum, NSMakePoint(-2000, 2000), true, true),
        NSMakeRect(-1440, 200, 1330, 700));
    bool minSize = NSEqualRects(
        wb_native_overlay_resize_rect(start, bounds, minimum, NSMakePoint(1000, 1000), false, true),
        NSMakeRect(-620, 315, 510, 365));
    bool widthOnly = NSEqualRects(
        wb_native_overlay_resize_rect(start, bounds, minimum, NSMakePoint(40, 90), false, false),
        NSMakeRect(-760, 200, 650, 480));
    printf("Resize geometry: upper=%d lower=%d screen=%d minimum=%d width-only=%d\n",
           upper, lower, maxScreen, minSize, widthOnly);
    return upper && lower && maxScreen && minSize && widthOnly;
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        pid_t foreground = NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        NSRect rect = NSMakeRect(0, 0, 1, 1);
        NSPanel *reference = [[NSPanel alloc] initWithContentRect:rect
                                                      styleMask:NSWindowStyleMaskNonactivatingPanel
                                                        backing:NSBackingStoreBuffered defer:NO];
        reference.alphaValue = 0.01;
        reference.sharingType = NSWindowSharingNone;
        [reference orderFrontRegardless];
        bool referencePassed = check_state("AppKit reference panel", reference, true);
        [reference orderOut:nil];

        const NSWindowStyleMask mainStyle = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
            | NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskFullSizeContentView;
        WBProbeWindow *window = [[WBProbeWindow alloc] initWithContentRect:NSMakeRect(0, 0, 240, 100)
                                                          styleMask:mainStyle
                                                            backing:NSBackingStoreBuffered defer:NO];
        wb_native_install_main_titlebar((__bridge void *)window);
        window.alphaValue = 0.01;
        window.sharingType = NSWindowSharingNone;
        window.focusable = YES;
        [window orderFrontRegardless];
        SEL selector = NSSelectorFromString(@"_setPreventsActivation:");
        Method method = class_getInstanceMethod(object_getClass(window), selector);
        printf("AppKit selector encoding=%s; BOOL=%s\n", method ? method_getTypeEncoding(method) : "missing", @encode(BOOL));
        // AppKit installs a KVO subclass on the first display pass of a titled
        // window. Snapshot its actual runtime class after that pass, before
        // either overlay transition, and keep checking it in both modes.
        bool normal = check_state("Normal", window, false) && check_main_titlebar(window);
        Class original = object_getClass(window);
        NSWindowCollectionBehavior originalBehavior = window.collectionBehavior;
        NSWindowStyleMask originalStyle = window.styleMask;
        bool changed = wb_native_set_overlay_mode((__bridge void *)window, true);
        window.focusable = NO;
        bool compact = check_state("Floating", window, true) && object_getClass(window) == original
            && !(window.styleMask & NSWindowStyleMaskTitled) && (window.styleMask & NSWindowStyleMaskResizable);
        bool restored = wb_native_set_overlay_mode((__bridge void *)window, false);
        window.focusable = YES;
        bool back = check_state("Restored", window, false) && object_getClass(window) == original
            && window.collectionBehavior == originalBehavior && window.styleMask == originalStyle
            && check_main_titlebar(window);
        bool sameForeground = foreground == NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier;
        printf("Original class=%s behavior=%lu style=%lu, restored behavior=%lu style=%lu\n",
               class_getName(original), (unsigned long)originalBehavior, (unsigned long)originalStyle,
               (unsigned long)window.collectionBehavior, (unsigned long)window.styleMask);
        printf("Foreground retained=%d reference=%d normal=%d changed=%d compact=%d restored=%d back=%d\n",
               sameForeground, referencePassed, normal, changed, compact, restored, back);
        bool geometry = check_resize_geometry();
        return !(referencePassed && normal && changed && compact && restored && back && sameForeground && geometry);
    }
}
