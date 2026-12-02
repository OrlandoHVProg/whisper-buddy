#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <EventKit/EventKit.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <PDFKit/PDFKit.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Vision/Vision.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// The Rust caller owns the returned JSON buffer and releases it with wb_native_free.
typedef void (*WBCompletion)(void *context, char *json);

static char *wb_json(id value, NSString *error) {
    NSDictionary *envelope = error == nil ? @{@"value": value ?: NSNull.null}
                                         : @{@"error": error};
    NSData *encoded = [NSJSONSerialization dataWithJSONObject:envelope options:0 error:nil];
    NSString *string = [[NSString alloc] initWithData:encoded encoding:NSUTF8StringEncoding];
    return strdup(string.UTF8String ?: "{\"error\":\"Could not encode the macOS result.\"}");
}

void wb_native_free(char *value) {
    free(value);
}

static NSString *wb_recognize_image(CGImageRef image, NSError **error) {
    VNRecognizeTextRequest *request = [VNRecognizeTextRequest new];
    request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
    request.recognitionLanguages = @[@"en-US", @"es-ES"];
    request.usesLanguageCorrection = YES;
    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
    if (![handler performRequests:@[request] error:error]) return nil;
    NSMutableArray<NSString *> *lines = [NSMutableArray array];
    for (VNRecognizedTextObservation *observation in request.results) {
        VNRecognizedText *match = [observation topCandidates:1].firstObject;
        if (match.string.length > 0) [lines addObject:match.string];
    }
    return [lines componentsJoinedByString:@"\n"];
}

char *wb_native_screenshot_text(const uint8_t *bytes, size_t length) {
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:bytes length:length];
        CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
        if (source == NULL) return wb_json(nil, @"No se pudo leer la imagen de la captura.");
        NSDictionary *options = @{(__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
                                  (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize: @4096};
        CGImageRef image = CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)options);
        CFRelease(source);
        if (image == NULL) return wb_json(nil, @"No se pudo leer la imagen de la captura.");
        NSError *error = nil;
        NSString *text = wb_recognize_image(image, &error);
        CGImageRelease(image);
        return text != nil ? wb_json(text, nil) : wb_json(nil, @"No se pudo reconocer el texto de la captura.");
    }
}

static NSString *wb_recognize_page(PDFPage *page, NSError **error) {
    CGPDFPageRef source = page.pageRef;
    if (source == NULL) {
        return nil;
    }
    CGRect bounds = [page boundsForBox:kPDFDisplayBoxCropBox];
    double longest = fmax(bounds.size.width, bounds.size.height);
    if (!isfinite(longest) || longest <= 0) {
        return nil;
    }
    double scale = fmin(4.0, 2500.0 / longest);
    size_t width = (size_t)fmax(1.0, ceil(bounds.size.width * scale));
    size_t height = (size_t)fmax(1.0, ceil(bounds.size.height * scale));
    CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
    CGContextRef bitmap = CGBitmapContextCreate(NULL, width, height, 8, 0, colors,
                                                (CGBitmapInfo)kCGImageAlphaNoneSkipLast);
    CGColorSpaceRelease(colors);
    if (bitmap == NULL) {
        return nil;
    }
    CGRect imageBounds = CGRectMake(0, 0, width, height);
    CGContextSetRGBFillColor(bitmap, 1, 1, 1, 1);
    CGContextFillRect(bitmap, imageBounds);
    CGContextConcatCTM(bitmap, CGPDFPageGetDrawingTransform(source, kCGPDFCropBox,
                                                             imageBounds, 0, true));
    CGContextDrawPDFPage(bitmap, source);
    CGImageRef image = CGBitmapContextCreateImage(bitmap);
    CGContextRelease(bitmap);
    if (image == NULL) {
        return nil;
    }

    NSString *text = wb_recognize_image(image, error);
    CGImageRelease(image);
    return text;
}

char *wb_native_pdf_pages(const char *path) {
    @autoreleasepool {
        NSString *file = [NSString stringWithUTF8String:path];
        if (file == nil) {
            return wb_json(nil, @"The PDF path is invalid.");
        }
        PDFDocument *document = [[PDFDocument alloc] initWithURL:[NSURL fileURLWithPath:file]];
        if (document == nil || document.isLocked || document.pageCount == 0) {
            return wb_json(nil, @"The PDF could not be read. Check that it opens without a password.");
        }
        if (document.pageCount > 500) {
            return wb_json(nil, @"Choose a PDF of at most 500 pages.");
        }
        NSMutableArray *pages = [NSMutableArray arrayWithCapacity:document.pageCount];
        NSCharacterSet *whitespace = NSCharacterSet.whitespaceAndNewlineCharacterSet;
        for (NSUInteger index = 0; index < document.pageCount; index++) {
            @autoreleasepool {
                PDFPage *page = [document pageAtIndex:index];
                if (page == nil) {
                    return wb_json(nil, [NSString stringWithFormat:@"PDF page %lu could not be read.", index + 1]);
                }
                NSString *text = [page.string stringByTrimmingCharactersInSet:whitespace];
                BOOL ocr = text.length == 0;
                if (ocr) {
                    NSError *error = nil;
                    text = wb_recognize_page(page, &error);
                    if (text == nil) {
                        return wb_json(nil, [NSString stringWithFormat:@"OCR failed on page %lu. %@",
                                             index + 1, error.localizedDescription ?: @"The page could not be rendered."]);
                    }
                }
                [pages addObject:@{@"page": @(index + 1), @"text": text ?: @"", @"ocr": @(ocr)}];
            }
        }
        return wb_json(pages, nil);
    }
}

static NSString *wb_calendar_item_key(NSString *calendarId, NSString *itemId) {
    if (!calendarId.length || !itemId.length) return nil;
    return [NSString stringWithFormat:@"%lu:%@%lu:%@", (unsigned long)calendarId.length, calendarId,
            (unsigned long)itemId.length, itemId];
}

static NSString *wb_calendar_occurrence_key(NSString *itemKey, NSDate *originalDate, BOOL allDay) {
    if (!itemKey) return nil;
    if (!originalDate) return [itemKey stringByAppendingString:@"/single"];
    if (allDay) {
        NSCalendar *gregorian = [NSCalendar calendarWithIdentifier:NSCalendarIdentifierGregorian];
        NSDateComponents *day = [gregorian components:NSCalendarUnitYear | NSCalendarUnitMonth | NSCalendarUnitDay fromDate:originalDate];
        return [NSString stringWithFormat:@"%@/day/%ld/%ld/%ld", itemKey, (long)day.year, (long)day.month, (long)day.day];
    }
    return [NSString stringWithFormat:@"%@/time/%lld", itemKey, llround(originalDate.timeIntervalSince1970 * 1000.0)];
}

static NSArray *wb_calendar_result(NSArray<EKEvent *> *events) {
    NSMutableArray *result = [NSMutableArray arrayWithCapacity:events.count];
    for (EKEvent *event in [events sortedArrayUsingSelector:@selector(compareStartDateWithEvent:)]) {
        if (event.startDate == nil || event.endDate == nil) {
            continue;
        }
        int64_t startMs = llround(event.startDate.timeIntervalSince1970 * 1000.0);
        int64_t endMs = llround(event.endDate.timeIntervalSince1970 * 1000.0);
        NSString *eventId = event.eventIdentifier ?: event.calendarItemIdentifier;
        NSString *occurrence = [NSString stringWithFormat:@"%@/%lld", eventId, startMs];
        NSMutableDictionary *entry = [@{
            @"id": occurrence, @"title": event.title.length ? event.title : @"(Evento sin título)",
            @"startMs": @(startMs), @"endMs": @(endMs),
            @"calendar": event.calendar.title ?: @"", @"allDay": @(event.allDay)
        } mutableCopy];
        // The server identifier is shared across occurrences. Scope it to the
        // calendar, then use the original date even for a moved occurrence.
        NSString *calendarId = event.calendar.calendarIdentifier;
        NSString *externalId = event.calendarItemExternalIdentifier;
        NSDate *originalDate = event.occurrenceDate;
        BOOL recurring = originalDate != nil || event.hasRecurrenceRules || event.isDetached;
        NSString *itemKey = wb_calendar_item_key(calendarId, externalId.length ? externalId : eventId);
        if (itemKey && recurring && originalDate && externalId.length) entry[@"seriesKey"] = itemKey;
        if (itemKey && (!recurring || originalDate)) entry[@"occurrenceKey"] = wb_calendar_occurrence_key(itemKey, originalDate, event.allDay);
        [result addObject:entry];
    }
    return result;
}

static EKAuthorizationStatus wb_calendar_status(void) {
    return [EKEventStore authorizationStatusForEntityType:EKEntityTypeEvent];
}

static NSString *wb_calendar_access(EKAuthorizationStatus status) {
    if (@available(macOS 14.0, *)) {
        if (status == EKAuthorizationStatusFullAccess) return @"granted";
        if (status == EKAuthorizationStatusWriteOnly) return @"writeOnly";
    } else {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        if (status == EKAuthorizationStatusAuthorized) return @"granted";
#pragma clang diagnostic pop
    }
    if (status == EKAuthorizationStatusNotDetermined) return @"notDetermined";
    if (status == EKAuthorizationStatusDenied) return @"denied";
    return @"restricted";
}

static BOOL wb_calendar_can_request(NSString *access, BOOL requested) {
    return requested && ([access isEqualToString:@"notDetermined"] || [access isEqualToString:@"writeOnly"]);
}

static char *wb_calendar_reply(NSString *access, NSArray *events) {
    return wb_json(@{@"access": access, @"events": events}, nil);
}

static void wb_calendar_read(EKEventStore *store, int64_t fromMs, int64_t toMs, WBCompletion complete, void *context) {
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
        NSDate *from = [NSDate dateWithTimeIntervalSince1970:fromMs / 1000.0];
        NSDate *to = [NSDate dateWithTimeIntervalSince1970:toMs / 1000.0];
        NSPredicate *predicate = [store predicateForEventsWithStartDate:from endDate:to calendars:nil];
        NSArray *result = wb_calendar_result([store eventsMatchingPredicate:predicate]);
        complete(context, wb_calendar_reply(@"granted", result));
    });
}

void wb_native_calendar_events(int64_t fromMs, int64_t toMs, bool requestAccess, WBCompletion complete, void *context) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSString *access = wb_calendar_access(wb_calendar_status());
        BOOL canRead = [access isEqualToString:@"granted"];
        if (!canRead && !wb_calendar_can_request(access, requestAccess)) {
            complete(context, wb_calendar_reply(access, @[]));
            return;
        }

        EKEventStore *store = [EKEventStore new];
        if (canRead) {
            wb_calendar_read(store, fromMs, toMs, complete, context);
            return;
        }
        EKEventStoreRequestAccessCompletionHandler reply = ^(BOOL allowed, NSError *error) {
            if (allowed) {
                wb_calendar_read(store, fromMs, toMs, complete, context);
                return;
            }
            NSString *updated = wb_calendar_access(wb_calendar_status());
            if (error != nil && [updated isEqualToString:@"notDetermined"]) {
                complete(context, wb_json(nil, @"macOS no pudo solicitar acceso a Calendario."));
            } else if ([updated isEqualToString:@"granted"]) {
                wb_calendar_read(store, fromMs, toMs, complete, context);
            } else {
                complete(context, wb_calendar_reply(updated, @[]));
            }
        };

        if (@available(macOS 14.0, *)) {
            [store requestFullAccessToEventsWithCompletion:reply];
        } else {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
            [store requestAccessToEntityType:EKEntityTypeEvent completion:reply];
#pragma clang diagnostic pop
        }
    });
}

void wb_native_open_calendar_settings(WBCompletion complete, void *context) {
    dispatch_async(dispatch_get_main_queue(), ^{
        NSURL *url = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Calendars"];
        BOOL opened = [NSWorkspace.sharedWorkspace openURL:url];
        if (!opened) {
            NSURL *fallback = [NSURL URLWithString:@"x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars"];
            opened = [NSWorkspace.sharedWorkspace openURL:fallback];
        }
        complete(context, wb_json(nil, opened ? nil : @"No se pudieron abrir los ajustes de Calendario."));
    });
}

static NSString *wb_png_preview(CGImageRef image) {
    NSMutableData *data = [NSMutableData data];
    CGImageDestinationRef destination = CGImageDestinationCreateWithData(
        (__bridge CFMutableDataRef)data, CFSTR("public.png"), 1, NULL);
    if (destination == NULL) {
        return nil;
    }
    CGImageDestinationAddImage(destination, image, NULL);
    BOOL encoded = CGImageDestinationFinalize(destination);
    CFRelease(destination);
    if (!encoded) {
        return nil;
    }
    NSString *base64 = [data base64EncodedStringWithOptions:0];
    return [@"data:image/png;base64," stringByAppendingString:base64];
}

API_AVAILABLE(macos(14.0))
static void wb_capture_preview(SCContentFilter *filter, void (^complete)(NSString *, NSString *)) {
    CGRect rect = filter.contentRect;
    double longest = fmax(rect.size.width, rect.size.height);
    if (!isfinite(longest) || longest <= 0) {
        complete(nil, @"The selected screen content has no visible area.");
        return;
    }
    double scale = fmin(filter.pointPixelScale, 1280.0 / longest);
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.width = (size_t)fmax(1.0, round(rect.size.width * scale));
    config.height = (size_t)fmax(1.0, round(rect.size.height * scale));
    config.showsCursor = NO;
    config.ignoreShadowsSingleWindow = YES;
    [SCScreenshotManager captureImageWithFilter:filter configuration:config
                             completionHandler:^(CGImageRef image, NSError *error) {
        if (image == NULL) {
            complete(nil, error.localizedDescription ?: @"Screen capture failed.");
            return;
        }
        NSString *preview = wb_png_preview(image);
        complete(preview, preview == nil ? @"Could not encode the screenshot preview." : nil);
    }];
}

API_AVAILABLE(macos(14.0))
@interface WBScreenshotRequest : NSObject <SCContentSharingPickerObserver>
@property (nonatomic) WBCompletion complete;
@property (nonatomic) void *context;
@property (nonatomic) BOOL selectionFinished;
- (void)finish:(NSString *)preview error:(NSString *)error;
@end

static WBScreenshotRequest *activeRequest API_AVAILABLE(macos(14.0));

@implementation WBScreenshotRequest

- (void)finish:(NSString *)preview error:(NSString *)error {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (activeRequest != self) {
            return;
        }
        [SCContentSharingPicker.sharedPicker removeObserver:self];
        SCContentSharingPicker.sharedPicker.active = NO;
        activeRequest = nil;
        self.complete(self.context, wb_json(preview, error));
    });
}

- (void)contentSharingPicker:(SCContentSharingPicker *)picker didCancelForStream:(SCStream *)stream {
    [self finish:nil error:nil];
}

- (void)contentSharingPickerStartDidFailWithError:(NSError *)error {
    [self finish:nil error:error.localizedDescription];
}

- (void)contentSharingPicker:(SCContentSharingPicker *)picker didUpdateWithFilter:(SCContentFilter *)filter
                  forStream:(SCStream *)stream {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (activeRequest != self || self.selectionFinished) {
            return;
        }
        self.selectionFinished = YES;
        wb_capture_preview(filter, ^(NSString *preview, NSString *error) {
            [self finish:preview error:error];
        });
    });
}

@end

void wb_native_screenshot_preview(bool privacyEnabled, WBCompletion complete, void *context) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (@available(macOS 14.0, *)) {
            if (activeRequest != nil) {
                complete(context, wb_json(nil, @"A screenshot selection is already open."));
                return;
            }
            WBScreenshotRequest *request = [WBScreenshotRequest new];
            request.complete = complete;
            request.context = context;
            activeRequest = request;

            SCContentSharingPicker *picker = SCContentSharingPicker.sharedPicker;
            SCContentSharingPickerConfiguration *config = [SCContentSharingPickerConfiguration new];
            config.allowedPickerModes = SCContentSharingPickerModeSingleWindow | SCContentSharingPickerModeSingleDisplay;
            config.allowsChangingSelectedContent = NO;
            NSString *bundle = NSBundle.mainBundle.bundleIdentifier;
            if (privacyEnabled && bundle != nil) {
                config.excludedBundleIDs = @[bundle];
            }
            picker.defaultConfiguration = config;
            [picker addObserver:request];
            picker.active = YES;
            [picker present];
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 120 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
                [request finish:nil error:@"Screenshot selection timed out."];
            });
        } else {
            complete(context, wb_json(nil, @"The system screenshot picker requires macOS 14 or later."));
        }
    });
}
