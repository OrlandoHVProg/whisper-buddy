#import <AppKit/AppKit.h>
#include "../../src/whisperbuddy/integrations_macos.m"

static CFAbsoluteTime started;
static BOOL pickerOnly;
static BOOL showWindowOnly;

static void finish(void *context, char *json) {
    (void)context;
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    wb_native_free(json);
    NSDictionary *result = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    double elapsed = (CFAbsoluteTimeGetCurrent() - started) * 1000;
    NSString *error = result[@"error"];
    if (error != nil) {
        fprintf(stderr, "ScreenCaptureKit: %s (%.1f ms)\n", error.UTF8String, elapsed);
        exit(1);
    }
    if (result[@"value"] == NSNull.null && pickerOnly) {
        printf("ScreenCaptureKit picker cancellation PASS %.1f ms including interaction\n", elapsed);
        exit(0);
    }
    NSString *url = [result[@"value"] isKindOfClass:NSString.class] ? result[@"value"] : @"";
    NSString *prefix = @"data:image/png;base64,";
    if (pickerOnly || ![url hasPrefix:prefix]) {
        fputs("Expected a fixture PNG, or cancellation in picker mode.\n", stderr);
        exit(1);
    }
    NSData *png = [[NSData alloc] initWithBase64EncodedString:[url substringFromIndex:prefix.length] options:0];
    CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)png, NULL);
    CGImageRef image = source == NULL ? NULL : CGImageSourceCreateImageAtIndex(source, 0, NULL);
    if (image == NULL) {
        fputs("The screenshot did not decode as PNG.\n", stderr);
        exit(1);
    }
    unsigned char pixel[4] = {0};
    CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
    CGContextRef bitmap = CGBitmapContextCreate(pixel, 1, 1, 8, 4, colors,
                                                (CGBitmapInfo)kCGImageAlphaNoneSkipLast);
    CGContextDrawImage(bitmap, CGRectMake(0, 0, 1, 1), image);
    CGContextRelease(bitmap);
    CGColorSpaceRelease(colors);
    size_t width = CGImageGetWidth(image), height = CGImageGetHeight(image);
    CGImageRelease(image);
    CFRelease(source);
    if (width == 0 || height == 0 || width > 1280 || height > 1280 ||
        pixel[0] < 120 || pixel[1] > 90 || pixel[2] > 90) {
        fputs("Unexpected screenshot dimensions or fixture color.\n", stderr);
        exit(1);
    }
    printf("ScreenCaptureKit own-window PNG PASS %.1f ms, %zux%zu px, %lu bytes, RGB %u,%u,%u\n",
           elapsed, width, height, (unsigned long)png.length, pixel[0], pixel[1], pixel[2]);
    exit(0);
}

@interface WBCaptureProbe : NSObject <NSApplicationDelegate>
@property (strong) NSWindow *window;
@end

@implementation WBCaptureProbe

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    self.window = [[NSWindow alloc] initWithContentRect:NSMakeRect(200, 220, 500, 280)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable backing:NSBackingStoreBuffered defer:NO];
    self.window.title = @"WhisperBuddy Screenshot Fixture";
    self.window.backgroundColor = [NSColor colorWithRed:0.85 green:0.11 blue:0.19 alpha:1];
    NSTextField *label = [NSTextField labelWithString:@"WhisperBuddy test window · 30 days"];
    label.font = [NSFont boldSystemFontOfSize:22];
    label.textColor = NSColor.whiteColor;
    label.frame = NSMakeRect(40, 45, 450, 36);
    [self.window.contentView addSubview:label];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    if (showWindowOnly) {
        return;
    }
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 400 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{
        started = CFAbsoluteTimeGetCurrent();
        if (pickerOnly) {
            wb_native_screenshot_preview(true, finish, NULL);
        } else if (@available(macOS 14.4, *)) {
            [SCShareableContent getCurrentProcessShareableContentWithCompletionHandler:
                ^(SCShareableContent *content, NSError *error) {
                    for (SCWindow *candidate in content.windows) {
                        if (candidate.owningApplication.processID == getpid() &&
                            [candidate.title isEqualToString:self.window.title]) {
                            SCContentFilter *filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:candidate];
                            wb_capture_preview(filter, ^(NSString *preview, NSString *failure) {
                                finish(NULL, wb_json(preview, failure));
                            });
                            return;
                        }
                    }
                    finish(NULL, wb_json(nil, error.localizedDescription ?: @"Fixture window unavailable."));
                }];
        } else {
            finish(NULL, wb_json(nil, @"The probe requires macOS 14.4 or later."));
        }
    });
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)sender {
    (void)sender;
    return showWindowOnly;
}

@end

int main(int argc, char **argv) {
    pickerOnly = argc == 2 && strcmp(argv[1], "--cancel-picker") == 0;
    showWindowOnly = argc == 2 && strcmp(argv[1], "--show-window") == 0;
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        WBCaptureProbe *delegate = [WBCaptureProbe new];
        NSApp.delegate = delegate;
        [NSApp run];
    }
    return 1;
}
