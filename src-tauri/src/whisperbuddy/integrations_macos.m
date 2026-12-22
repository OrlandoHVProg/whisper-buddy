#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreML/CoreML.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <EventKit/EventKit.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <PDFKit/PDFKit.h>
#import <NaturalLanguage/NaturalLanguage.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <Vision/Vision.h>
#include <math.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// The Rust caller owns the returned JSON buffer and releases it with wb_native_free.
typedef void (*WBCompletion)(void *context, char *json);

static atomic_bool wb_ui_english = false;

void wb_native_set_ui_english(bool english) {
    atomic_store_explicit(&wb_ui_english, english, memory_order_relaxed);
}

static NSString *wb_ui(NSString *spanish, NSString *english) {
    return atomic_load_explicit(&wb_ui_english, memory_order_relaxed) ? english : spanish;
}

static char *wb_json(id value, NSString *error) {
    NSDictionary *envelope = error == nil ? @{@"value": value ?: NSNull.null}
                                         : @{@"error": error};
    NSData *encoded = [NSJSONSerialization dataWithJSONObject:envelope options:0 error:nil];
    NSString *string = [[NSString alloc] initWithData:encoded encoding:NSUTF8StringEncoding];
    NSString *fallback = wb_ui(@"{\"error\":\"No se pudo codificar el resultado de macOS.\"}",
                               @"{\"error\":\"Could not encode the macOS result.\"}");
    return strdup(string.UTF8String ?: fallback.UTF8String);
}

// Linguistic tags are computed on this device. No downloads, persistent
// linguistic model, or text outside the selected question are requested.
char *wb_native_word_classes(const char *query) {
    @autoreleasepool {
        NSString *text = [NSString stringWithUTF8String:query];
        NSMutableArray *words = [NSMutableArray array];
        NLTagger *tagger = [[NLTagger alloc] initWithTagSchemes:@[NLTagSchemeLexicalClass]];
        tagger.string = text;
        [tagger enumerateTagsInRange:NSMakeRange(0, text.length)
                                unit:NLTokenUnitWord
                              scheme:NLTagSchemeLexicalClass
                             options:NLTaggerOmitPunctuation | NLTaggerOmitWhitespace
                          usingBlock:^(NLTag tag, NSRange range, BOOL *stop) {
            (void)stop;
            [words addObject:@[[text substringWithRange:range], tag ?: @""]];
        }];
        return wb_json(words, nil);
    }
}

void wb_native_free(char *value) {
    free(value);
}

static VNRecognizeTextRequest *wb_text_request(BOOL cpu) {
    VNRecognizeTextRequest *request = [VNRecognizeTextRequest new];
    request.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
    request.recognitionLanguages = @[@"en-US", @"es-ES"];
    request.usesLanguageCorrection = YES;
    if (cpu) {
        if (@available(macOS 14.0, *)) {
            NSDictionary *stages = [request supportedComputeStageDevicesAndReturnError:nil];
            for (VNComputeStage stage in stages) {
                for (id<MLComputeDeviceProtocol> device in stages[stage]) {
                    if ([device isKindOfClass:MLCPUComputeDevice.class]) [request setComputeDevice:device forComputeStage:stage];
                }
            }
        }
    }
    return request;
}

static NSString *wb_recognize_image(CGImageRef image, NSError **error) {
    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:image options:@{}];
    VNRecognizeTextRequest *request = wb_text_request(NO);
    BOOL done = [handler performRequests:@[request] error:nil];
    if (!done) {
        // macOS prepares the text model the first time an app version uses it. If another app is doing the
        // same, that preparation fails and so does every later request of this process. The CPU does not need it.
        request = wb_text_request(YES);
        done = [handler performRequests:@[request] error:error];
    }
    if (!done) {
        // Vision can fail without an NSError after the page was rendered successfully.
        if (error != NULL && *error == nil) {
            *error = [NSError errorWithDomain:@"WhisperBuddy.TextRecognition" code:1
                userInfo:@{NSLocalizedDescriptionKey:wb_ui(
                    @"macOS no pudo reconocer el texto de la imagen. Vuelve a intentarlo o usa un PDF con texto seleccionable.",
                    @"macOS could not recognize text in the image. Retry or use a PDF with selectable text.")}];
        }
        return nil;
    }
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
        if (source == NULL) return wb_json(nil, wb_ui(@"No se pudo leer la imagen de la captura.", @"Could not read the screenshot image."));
        NSDictionary *options = @{(__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
                                  (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize: @4096};
        CGImageRef image = CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)options);
        CFRelease(source);
        if (image == NULL) return wb_json(nil, wb_ui(@"No se pudo leer la imagen de la captura.", @"Could not read the screenshot image."));
        NSError *error = nil;
        NSString *text = wb_recognize_image(image, &error);
        CGImageRelease(image);
        return text != nil ? wb_json(text, nil) : wb_json(nil, wb_ui(@"No se pudo reconocer el texto de la captura.", @"Could not recognize text in the screenshot."));
    }
}

// A scanner or publisher can add a selectable heading and page number over a
// raster scan. Only supplement a small text layer confined to the outer fifths.
static BOOL wb_pdf_margins(PDFPage *page, NSString *raw, NSMutableArray<NSString *> *top,
                           NSMutableArray<NSString *> *bottom, NSMutableArray<NSValue *> *bounds) {
    if (raw.length > 240 || page.pageRef == NULL) return NO;
    CGAffineTransform unit = CGPDFPageGetDrawingTransform(page.pageRef, kCGPDFCropBox,
                                                          CGRectMake(0, 0, 1, 1), 0, false);
    for (NSUInteger start = 0; start < raw.length;) {
        NSUInteger next, end;
        [raw getLineStart:NULL end:&next contentsEnd:&end forRange:NSMakeRange(start, 0)];
        NSRange range = NSMakeRange(start, end - start);
        start = next;
        NSString *line = [[raw substringWithRange:range] stringByTrimmingCharactersInSet:
                          NSCharacterSet.whitespaceAndNewlineCharacterSet];
        if (!line.length) continue;
        if (bounds.count == 4) return NO;
        PDFSelection *selection = [page selectionForRange:range];
        if (selection == nil) return NO;
        CGRect rect = [selection boundsForPage:page];
        if (CGRectIsEmpty(rect)) return NO;
        CGRect normalized = CGRectApplyAffineTransform(rect, unit);
        if (CGRectGetMinY(normalized) >= 0.8) [top addObject:line];
        else if (CGRectGetMaxY(normalized) <= 0.2) [bottom addObject:line];
        else return NO;
        [bounds addObject:[NSValue valueWithRect:rect]];
    }
    return bounds.count > 0;
}

// Probe at low resolution before allocating the full page or invoking Vision.
// A short scan can fit entirely within a margin. Mask just the selectable
// lines in page coordinates, using the same transform as the probe render.
static BOOL wb_pdf_has_ink(CGPDFPageRef source, NSArray<NSValue *> *nativeBounds) {
    if (source == NULL) return YES; // Let the renderer report the page error.
    const size_t side = 320;
    CGRect box = CGRectMake(0, 0, side, side);
    CGColorSpaceRef gray = CGColorSpaceCreateDeviceGray();
    CGContextRef probe = CGBitmapContextCreate(NULL, side, side, 8, side, gray, (CGBitmapInfo)kCGImageAlphaNone);
    CGColorSpaceRelease(gray);
    if (!probe) return YES;
    CGContextSetGrayFillColor(probe, 1, 1);
    CGContextFillRect(probe, box);
    CGContextConcatCTM(probe, CGPDFPageGetDrawingTransform(source, kCGPDFCropBox, box, 0, false));
    CGContextDrawPDFPage(probe, source);
    CGContextSetGrayFillColor(probe, 1, 1);
    for (NSValue *value in nativeBounds) {
        CGRect rect = CGContextConvertRectToDeviceSpace(probe, value.rectValue);
        CGRect mask = CGRectInset(CGRectIntegral(rect), -1, -1);
        CGContextFillRect(probe, CGContextConvertRectToUserSpace(probe, mask));
    }
    const uint8_t *pixels = CGBitmapContextGetData(probe);
    size_t dark = 0;
    for (size_t i = 0; i < side * side; i++) {
        if (pixels[i] < 235 && ++dark >= 4) break;
    }
    CGContextRelease(probe);
    return dark >= 4;
}

static NSString *wb_recognize_page(PDFPage *page, NSArray<NSValue *> *nativeBounds, NSError **error) {
    CGPDFPageRef source = page.pageRef;
    if (source == NULL) {
        return nil;
    }
    CGRect bounds = [page boundsForBox:kPDFDisplayBoxCropBox];
    double longest = fmax(bounds.size.width, bounds.size.height);
    if (!isfinite(longest) || longest <= 0) {
        return nil;
    }
    // On dense English and Spanish scans, enlarging the page to 2500 px
    // caused Vision to miss entire lines. Use a single bounded PDF render.
    double scale = fmin(4.0, 1350.0 / longest);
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
    // Hide the native glyphs from Vision rather than trying to deduplicate
    // potentially misread names, identifiers and numbers after recognition.
    CGContextSetRGBFillColor(bitmap, 1, 1, 1, 1);
    for (NSValue *value in nativeBounds) {
        CGContextFillRect(bitmap, CGRectInset(value.rectValue, -1, -1));
    }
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
            return wb_json(nil, wb_ui(@"La ruta del PDF no es válida.", @"The PDF path is invalid."));
        }
        PDFDocument *document = [[PDFDocument alloc] initWithURL:[NSURL fileURLWithPath:file]];
        if (document == nil || document.isLocked || document.pageCount == 0) {
            return wb_json(nil, wb_ui(@"No se pudo leer el PDF. Comprueba que se abre sin contraseña.", @"The PDF could not be read. Check that it opens without a password."));
        }
        if (document.pageCount > 500) {
            return wb_json(nil, wb_ui(@"Elige un PDF de hasta 500 páginas.", @"Choose a PDF of at most 500 pages."));
        }
        NSMutableArray *pages = [NSMutableArray arrayWithCapacity:document.pageCount];
        NSCharacterSet *whitespace = NSCharacterSet.whitespaceAndNewlineCharacterSet;
        for (NSUInteger index = 0; index < document.pageCount; index++) {
            @autoreleasepool {
                PDFPage *page = [document pageAtIndex:index];
                if (page == nil) {
                    return wb_json(nil, [NSString stringWithFormat:wb_ui(@"No se pudo leer la página %lu del PDF.", @"PDF page %lu could not be read."), index + 1]);
                }
                NSString *raw = page.string ?: @"";
                NSString *text = [raw stringByTrimmingCharactersInSet:whitespace];
                NSMutableArray *top = [NSMutableArray array], *bottom = [NSMutableArray array];
                NSMutableArray *bounds = [NSMutableArray array];
                BOOL candidate = !text.length || wb_pdf_margins(page, raw, top, bottom, bounds);
                BOOL ocr = candidate && wb_pdf_has_ink(page.pageRef, bounds);
                if (ocr) {
                    NSError *error = nil;
                    NSString *body = wb_recognize_page(page, bounds, &error);
                    if (body == nil && !text.length) {
                        return wb_json(nil, [NSString stringWithFormat:wb_ui(@"Falló el OCR en la página %lu. %@", @"OCR failed on page %lu. %@"),
                                             index + 1, error.localizedDescription ?: wb_ui(@"No se pudo renderizar la página.", @"The page could not be rendered.")]);
                    }
                    if (body.length) {
                        [top addObject:body];
                        [top addObjectsFromArray:bottom];
                        text = [top componentsJoinedByString:@"\n"];
                    } else {
                        ocr = NO;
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
            @"id": occurrence, @"title": event.title.length ? event.title : wb_ui(@"(Evento sin título)", @"(Untitled event)"),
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
                complete(context, wb_json(nil, wb_ui(@"macOS no pudo solicitar acceso a Calendario.", @"macOS could not request access to Calendar.")));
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
        complete(context, wb_json(nil, opened ? nil : wb_ui(@"No se pudieron abrir los ajustes de Calendario.", @"Could not open Calendar settings.")));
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

static NSString *wb_frame_png_preview(CVPixelBufferRef frame) {
    size_t width = CVPixelBufferGetWidth(frame);
    size_t height = CVPixelBufferGetHeight(frame);
    if (width == 0 || height == 0 || width > 1280 || height > 1280 ||
        CVPixelBufferGetPixelFormatType(frame) != kCVPixelFormatType_32BGRA ||
        CVPixelBufferLockBaseAddress(frame, kCVPixelBufferLock_ReadOnly) != kCVReturnSuccess) {
        return nil;
    }
    CGColorSpaceRef colors = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef context = colors == NULL ? NULL : CGBitmapContextCreate(
        CVPixelBufferGetBaseAddress(frame), width, height, 8, CVPixelBufferGetBytesPerRow(frame),
        colors, kCGBitmapByteOrder32Little | kCGImageAlphaPremultipliedFirst);
    CGImageRef image = context == NULL ? NULL : CGBitmapContextCreateImage(context);
    NSString *preview = image == NULL ? nil : wb_png_preview(image);
    if (image != NULL) CGImageRelease(image);
    if (context != NULL) CGContextRelease(context);
    if (colors != NULL) CGColorSpaceRelease(colors);
    CVPixelBufferUnlockBaseAddress(frame, kCVPixelBufferLock_ReadOnly);
    return preview;
}

API_AVAILABLE(macos(14.0))
@interface WBPreviewCapture : NSObject <SCStreamOutput, SCStreamDelegate>
@property (nonatomic, strong) SCStream *stream;
@property (nonatomic, copy) void (^reply)(NSString *, NSString *);
@property (nonatomic) BOOL closing;
@property (nonatomic) BOOL started;
@property (nonatomic) BOOL hasFrame;
@property (nonatomic, strong) NSString *preview;
- (void)captureDidStart:(NSError *)error;
- (void)finish:(NSString *)preview error:(NSString *)error;
- (void)cancel;
@end

@implementation WBPreviewCapture

- (void)stopStartedStream {
    SCStream *stream = self.stream;
    self.stream = nil;
    [stream stopCaptureWithCompletionHandler:nil];
}

- (void)cancel {
    if (self.closing) return;
    self.closing = YES;
    self.reply = nil;
    self.preview = nil;
    SCStream *stream = self.stream;
    if (stream != nil) {
        [stream removeStreamOutput:self type:SCStreamOutputTypeScreen error:NULL];
        if (self.started) {
            [self stopStartedStream];
        } else {
            // Start and frame callbacks may arrive out of order. Close the output now
            // and let a late successful start stop the stream without a second reply.
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
                self.stream = nil;
            });
        }
    }
}

- (void)finish:(NSString *)preview error:(NSString *)error {
    void (^reply)(NSString *, NSString *) = self.reply;
    [self cancel];
    if (reply != nil) reply(preview, error);
}

- (void)finishFrame {
    NSString *preview = self.preview;
    [self finish:preview error:preview == nil ? wb_ui(@"No se pudo codificar la vista previa de la captura.", @"Could not encode the screenshot preview.") : nil];
}

- (void)captureDidStart:(NSError *)error {
    if (self.stream == nil) return;
    if (error != nil) {
        if (!self.closing) {
            [self.stream removeStreamOutput:self type:SCStreamOutputTypeScreen error:NULL];
        }
        self.stream = nil;
        [self finish:nil error:error.localizedDescription];
        return;
    }
    self.started = YES;
    if (self.closing) {
        [self stopStartedStream];
    } else if (self.hasFrame) {
        [self finishFrame];
    }
}

- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (self.stream == stream) {
            if (!self.closing) {
                [stream removeStreamOutput:self type:SCStreamOutputTypeScreen error:NULL];
            }
            self.stream = nil;
            [self finish:nil error:error.localizedDescription ?: wb_ui(@"La captura de pantalla se detuvo.", @"Screen capture stopped.")];
        }
    });
}

- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample
        ofType:(SCStreamOutputType)type {
    if (self.stream != stream || self.closing || self.hasFrame ||
        type != SCStreamOutputTypeScreen || !CMSampleBufferIsValid(sample)) {
        return;
    }
    NSArray *attachments = (__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(sample, false);
    NSNumber *status = [attachments.firstObject objectForKey:SCStreamFrameInfoStatus];
    CVImageBufferRef frame = CMSampleBufferGetImageBuffer(sample);
    if (status == nil || status.integerValue != SCFrameStatusComplete || frame == NULL) {
        return;
    }
    self.hasFrame = YES;
    self.preview = wb_frame_png_preview(frame);
    if (self.started) [self finishFrame];
}

@end

API_AVAILABLE(macos(14.0))
static WBPreviewCapture *wb_capture_preview(
    SCContentFilter *filter, void (^complete)(NSString *, NSString *)) {
    CGRect rect = filter.contentRect;
    double longest = fmax(rect.size.width, rect.size.height);
    double scale = fmin(filter.pointPixelScale, 1280.0 / longest);
    if (!isfinite(longest) || longest <= 0 || !isfinite(scale) || scale <= 0) {
        complete(nil, wb_ui(@"La selección no tiene un área visible.", @"The selected screen content has no visible area."));
        return nil;
    }
    SCStreamConfiguration *config = [SCStreamConfiguration new];
    config.width = (size_t)fmax(1.0, round(rect.size.width * scale));
    config.height = (size_t)fmax(1.0, round(rect.size.height * scale));
    config.showsCursor = NO;
    config.ignoreShadowsSingleWindow = YES;
    config.pixelFormat = kCVPixelFormatType_32BGRA;
    config.colorSpaceName = kCGColorSpaceSRGB;
    config.capturesAudio = NO;
    if (@available(macOS 15.0, *)) {
        config.captureMicrophone = NO;
    }
    // The picker authorizes this exact filter for a stream without global screen access.
    // On macOS 26, SCScreenshotManager rejects the same per-selection authorization.
    WBPreviewCapture *capture = [WBPreviewCapture new];
    capture.reply = complete;
    capture.stream = [[SCStream alloc] initWithFilter:filter configuration:config delegate:capture];
    NSError *error = nil;
    if (![capture.stream addStreamOutput:capture type:SCStreamOutputTypeScreen
                      sampleHandlerQueue:dispatch_get_main_queue() error:&error]) {
        capture.stream = nil;
        [capture finish:nil error:error.localizedDescription ?: wb_ui(@"Falló la captura de pantalla.", @"Screen capture failed.")];
        return nil;
    }
    __weak WBPreviewCapture *weakCapture = capture;
    [capture.stream startCaptureWithCompletionHandler:^(NSError *failure) {
        dispatch_async(dispatch_get_main_queue(), ^{
            [weakCapture captureDidStart:failure];
        });
    }];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 5 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        [capture finish:nil error:wb_ui(@"La ventana o pantalla seleccionada no devolvió una imagen.", @"The selected window or screen did not return a frame.")];
    });
    return capture;
}

API_AVAILABLE(macos(14.0))
@interface WBScreenshotRequest : NSObject <SCContentSharingPickerObserver>
@property (nonatomic) WBCompletion complete;
@property (nonatomic) void *context;
@property (nonatomic) BOOL selectionFinished;
@property (nonatomic, strong) WBPreviewCapture *capture;
- (void)finish:(NSString *)preview error:(NSString *)error;
@end

static WBScreenshotRequest *activeRequest API_AVAILABLE(macos(14.0));

@implementation WBScreenshotRequest

- (void)finish:(NSString *)preview error:(NSString *)error {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (activeRequest != self) {
            return;
        }
        [self.capture cancel];
        self.capture = nil;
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
        __weak WBScreenshotRequest *weakRequest = self;
        self.capture = wb_capture_preview(filter, ^(NSString *preview, NSString *error) {
            [weakRequest finish:preview error:error];
        });
    });
}

@end

void wb_native_screenshot_preview(bool privacyEnabled, WBCompletion complete, void *context) {
    dispatch_async(dispatch_get_main_queue(), ^{
        if (@available(macOS 14.0, *)) {
            if (activeRequest != nil) {
                complete(context, wb_json(nil, wb_ui(@"Ya hay un selector de captura abierto.", @"A screenshot selection is already open.")));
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
            __weak WBScreenshotRequest *weakRequest = request;
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 120 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
                [weakRequest finish:nil error:wb_ui(@"Se agotó el tiempo para seleccionar la captura.", @"Screenshot selection timed out.")];
            });
        } else {
            complete(context, wb_json(nil, wb_ui(@"El selector de capturas requiere macOS 14 o posterior.", @"The system screenshot picker requires macOS 14 or later.")));
        }
    });
}
