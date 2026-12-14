#import <AppKit/AppKit.h>
#import <objc/message.h>
#import <objc/runtime.h>

@interface WBOverlayWindowState : NSObject
@property(nonatomic) NSWindowCollectionBehavior collectionBehavior;
@property(nonatomic) NSWindowStyleMask styleMask;
@property(nonatomic, strong) id resizeMonitor;
- (void)stopResize;
@end

@implementation WBOverlayWindowState
- (void)stopResize {
    if (self.resizeMonitor != nil) {
        [NSEvent removeMonitor:self.resizeMonitor];
        self.resizeMonitor = nil;
    }
}

- (void)dealloc {
    if (_resizeMonitor != nil) [NSEvent removeMonitor:_resizeMonitor];
}
@end

static char overlayStateKey;

// Keep a titled NSWindow under the web toolbar. AppKit needs that style for
// native zoom on the current display, the Window menu and full-screen Spaces.
static void hideNativeControls(NSWindow *window) {
    window.titleVisibility = NSWindowTitleHidden;
    window.titlebarAppearsTransparent = YES;
    [window standardWindowButton:NSWindowCloseButton].hidden = YES;
    [window standardWindowButton:NSWindowMiniaturizeButton].hidden = YES;
    [window standardWindowButton:NSWindowZoomButton].hidden = YES;
}

void wb_native_install_main_titlebar(void *handle) {
    NSWindow *window = (__bridge NSWindow *)handle;
    if (window == nil) return;
    hideNativeControls(window);
    // AppKit can recreate the native titlebar when leaving a Space.
    [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidExitFullScreenNotification
        object:window queue:nil usingBlock:^(NSNotification *event) {
            hideNativeControls(event.object);
        }];
}

static void setWindowStyle(NSWindow *window, NSWindowStyleMask style) {
    NSResponder *responder = window.firstResponder;
    window.styleMask = style;
    if (responder != nil) [window makeFirstResponder:responder];
}

NSRect wb_native_overlay_resize_rect(NSRect start, NSRect bounds, NSSize minimum,
                                    NSPoint delta, bool upper, bool resizeHeight) {
    const CGFloat right = NSMaxX(start);
    const CGFloat left = MIN(right - minimum.width, MAX(NSMinX(bounds), NSMinX(start) + delta.x));
    NSRect frame = NSMakeRect(left, NSMinY(start), right - left, NSHeight(start));
    if (resizeHeight && upper) {
        const CGFloat top = MAX(NSMinY(start) + minimum.height, MIN(NSMaxY(bounds), NSMaxY(start) + delta.y));
        frame.size.height = top - NSMinY(start);
    } else if (resizeHeight) {
        const CGFloat bottom = MIN(NSMaxY(start) - minimum.height, MAX(NSMinY(bounds), NSMinY(start) + delta.y));
        frame.origin.y = bottom;
        frame.size.height = NSMaxY(start) - bottom;
    }
    return frame;
}

void wb_native_start_overlay_resize(void *handle, bool upper, bool resizeHeight, double minimumHeight) {
    NSWindow *window = (__bridge NSWindow *)handle;
    WBOverlayWindowState *state = objc_getAssociatedObject(window, &overlayStateKey);
    NSScreen *screen = window.screen;
    if (state == nil || screen == nil || ([NSEvent pressedMouseButtons] & 1) == 0) return;

    [state stopResize];
    const NSRect start = window.frame;
    const NSRect bounds = screen.visibleFrame;
    const NSPoint pointer = NSEvent.mouseLocation;
    const NSSize minimum = NSMakeSize(window.minSize.width, MAX(window.minSize.height, minimumHeight));
    __weak NSWindow *weakWindow = window;
    __weak WBOverlayWindowState *weakState = state;
    NSEventMask events = NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp | NSEventMaskLeftMouseDown;
    state.resizeMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:events
        handler:^NSEvent *(NSEvent *event) {
            if (event.type != NSEventTypeLeftMouseDragged) {
                [weakState stopResize];
                return event;
            }
            NSWindow *target = weakWindow;
            if (target == nil || event.window != target) return event;

            const NSPoint location = NSEvent.mouseLocation;
            const NSPoint delta = NSMakePoint(location.x - pointer.x, location.y - pointer.y);
            NSRect frame = wb_native_overlay_resize_rect(start, bounds, minimum, delta, upper, resizeHeight);
            if (!resizeHeight) {
                // Width changes can wrap a toolbar control to another row. Let
                // the webview fit that height while the pointer sets the width.
                frame.origin.y = NSMinY(target.frame);
                frame.size.height = NSHeight(target.frame);
            }
            [target setFrame:frame display:YES];
            return nil;
        }];
}

// NSWindowStyleMaskNonactivatingPanel is supported at NSPanel construction.
// Changing the style mask on a live window does not synchronize the window
// server's activation tag. Guard the AppKit selector and leave the ordinary
// window intact when it is unavailable.
bool wb_native_set_overlay_mode(void *handle, bool enabled) {
    NSWindow *window = (__bridge NSWindow *)handle;
    WBOverlayWindowState *state = objc_getAssociatedObject(window, &overlayStateKey);
    SEL preventsActivation = NSSelectorFromString(@"_setPreventsActivation:");
    if (enabled && state == nil) {
        if (![window respondsToSelector:preventsActivation] || (window.styleMask & NSWindowStyleMaskFullScreen)) {
            return false;
        }
        state = [WBOverlayWindowState new];
        state.collectionBehavior = window.collectionBehavior;
        state.styleMask = window.styleMask;
        objc_setAssociatedObject(window, &overlayStateKey, state, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        // Toggling Tauri decorations would discard FullSizeContentView on return.
        setWindowStyle(window, NSWindowStyleMaskBorderless | NSWindowStyleMaskResizable);
        ((void (*)(id, SEL, BOOL))objc_msgSend)(window, preventsActivation, YES);
        window.collectionBehavior = (state.collectionBehavior & ~(NSWindowCollectionBehaviorMoveToActiveSpace
            | NSWindowCollectionBehaviorFullScreenPrimary))
            | NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
        [window orderFrontRegardless];
    } else if (!enabled && state != nil) {
        [state stopResize];
        ((void (*)(id, SEL, BOOL))objc_msgSend)(window, preventsActivation, NO);
        window.collectionBehavior = state.collectionBehavior;
        setWindowStyle(window, state.styleMask);
        hideNativeControls(window);
        objc_setAssociatedObject(window, &overlayStateKey, nil, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    }
    return true;
}
