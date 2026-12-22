#import <CoreText/CoreText.h>
#include "../../src/whisperbuddy/integrations_macos.m"

static void require(BOOL passed, NSString *message) {
    if (!passed) {
        fprintf(stderr, "%s\n", message.UTF8String);
        exit(1);
    }
}

static void print_time(const char *test, CFAbsoluteTime start) {
    printf("%s PASS %.1f ms\n", test, 1000 * (CFAbsoluteTimeGetCurrent() - start));
}

static void draw_line_at(CGContextRef context, NSString *text, CGFloat y) {
    CTFontRef font = CTFontCreateWithName(CFSTR("Helvetica"), 24, NULL);
    NSDictionary *attributes = @{(__bridge NSString *)kCTFontAttributeName: (__bridge id)font};
    NSAttributedString *attributed = [[NSAttributedString alloc] initWithString:text attributes:attributes];
    CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)attributed);
    CGContextSetTextPosition(context, 45, y);
    CTLineDraw(line, context);
    CFRelease(line);
    CFRelease(font);
}

static void draw_line(CGContextRef context, NSString *text) {
    draw_line_at(context, text, 450);
}

static CGImageRef make_scan(void) {
    CGColorSpaceRef colors = CGColorSpaceCreateDeviceRGB();
    CGContextRef bitmap = CGBitmapContextCreate(NULL, 612, 792, 8, 0, colors,
                                                (CGBitmapInfo)kCGImageAlphaNoneSkipLast);
    CGColorSpaceRelease(colors);
    require(bitmap != NULL, @"Could not create fixture image.");
    CGContextSetRGBFillColor(bitmap, 1, 1, 1, 1);
    CGContextFillRect(bitmap, CGRectMake(0, 0, 612, 792));
    CGContextSetRGBFillColor(bitmap, 0, 0, 0, 1);
    draw_line(bitmap, @"Retención acordada: 30 días.");
    CGImageRef image = CGBitmapContextCreateImage(bitmap);
    CGContextRelease(bitmap);
    require(image != NULL, @"Could not render fixture image.");
    return image;
}

static void write_pdf(NSURL *destination, CGImageRef scan) {
    CGRect bounds = CGRectMake(0, 0, 612, 792);
    CGContextRef pdf = CGPDFContextCreateWithURL((__bridge CFURLRef)destination, &bounds, NULL);
    require(pdf != NULL, @"Could not create fixture PDF.");
    CGPDFContextBeginPage(pdf, NULL);
    if (scan == NULL) {
        draw_line(pdf, @"The verified retention is 30 days.");
    } else {
        CGContextDrawImage(pdf, bounds, scan);
    }
    CGPDFContextEndPage(pdf);
    CGPDFContextClose(pdf);
    CGContextRelease(pdf);
}

static BOOL verify_pdf(NSURL *path, NSString *phrase, BOOL ocr) {
    CFAbsoluteTime start = CFAbsoluteTimeGetCurrent();
    char *json = wb_native_pdf_pages(path.path.UTF8String);
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    wb_native_free(json);
    NSDictionary *result = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    if (result[@"error"] != nil) {
        fprintf(stderr, "PDF extraction FAIL %s\n", [result[@"error"] UTF8String]);
        return NO;
    }
    NSArray<NSDictionary *> *pages = result[@"value"];
    require(pages.count == 1, @"Expected one page.");
    require([pages[0][@"page"] intValue] == 1, @"Expected page citation 1.");
    require([pages[0][@"ocr"] boolValue] == ocr, @"Unexpected OCR status.");
    require([pages[0][@"text"] containsString:phrase],
            [NSString stringWithFormat:@"Expected '%@' in '%@'.", phrase, pages[0][@"text"]]);
    print_time(ocr ? "PDFKit + Vision scanned PDF" : "PDFKit text PDF", start);
    return YES;
}

static void verify_mixed_pages(NSURL *path, CGImageRef scan) {
    CFAbsoluteTime start = CFAbsoluteTimeGetCurrent();
    CGRect bounds = CGRectMake(0, 0, 612, 792);
    CGContextRef pdf = CGPDFContextCreateWithURL((__bridge CFURLRef)path, &bounds, NULL);
    require(pdf != NULL, @"Could not create mixed PDF.");
    NSString *header = @"Informe técnico 2026";
    NSString *footer = @"42";
    for (int i = 0; i < 9; i++) {
        CGPDFContextBeginPage(pdf, NULL);
        if (i >= 2 && i <= 4) CGContextDrawImage(pdf, bounds, scan);
        if (i == 1 || i == 2 || i == 4) draw_line_at(pdf, header, 740);
        if (i == 3 || i == 4) draw_line_at(pdf, footer, 28);
        if (i == 5) draw_line(pdf, @"Only native body text.");
        // The entire scan fits near one edge, away from the native margin.
        if (i == 6) CGContextDrawImage(pdf, CGRectOffset(bounds, 0, 245), scan);
        if (i == 7) CGContextDrawImage(pdf, CGRectOffset(bounds, 0, -365), scan);
        if (i == 6 || i == 8) draw_line_at(pdf, footer, 28);
        if (i == 7) draw_line_at(pdf, header, 740);
        CGPDFContextEndPage(pdf);
    }
    CGPDFContextClose(pdf);
    CGContextRelease(pdf);

    PDFDocument *document = [[PDFDocument alloc] initWithURL:path];
    require(!wb_pdf_has_ink([document pageAtIndex:0].pageRef, @[]), @"Blank page must bypass Vision.");
    for (NSUInteger i = 1; i < document.pageCount; i++) {
        if (i == 5) continue;
        PDFPage *page = [document pageAtIndex:i];
        NSMutableArray *rects = [NSMutableArray array];
        require(wb_pdf_margins(page, page.string, [NSMutableArray array], [NSMutableArray array], rects),
                @"Expected a short selectable heading or footer.");
        require(wb_pdf_has_ink(page.pageRef, rects) == (i != 1 && i != 8),
                @"Probe must ignore native glyphs without hiding scanned lines.");
    }

    char *raw = wb_native_pdf_pages(path.path.UTF8String);
    NSData *data = [NSData dataWithBytes:raw length:strlen(raw)];
    wb_native_free(raw);
    NSDictionary *response = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    NSArray<NSDictionary *> *pages = response[@"value"];
    require(pages.count == 9, response[@"error"] ?: @"Missing physical page.");
    for (NSUInteger i = 0; i < pages.count; i++) {
        require([pages[i][@"page"] unsignedIntegerValue] == i + 1, @"Physical page shifted.");
        require([pages[i][@"ocr"] boolValue] == ((i >= 2 && i <= 4) || i == 6 || i == 7), @"Unexpected mixed OCR status.");
    }
    require([pages[0][@"text"] isEqualToString:@""], @"The blank page should stay blank.");
    require([pages[1][@"text"] isEqualToString:header], @"A short native heading must be preserved.");
    require([pages[5][@"text"] isEqualToString:@"Only native body text."], @"Unexpected native text.");
    NSString *body = @"Retención acordada: 30 días";
    NSArray *expected = @[[NSString stringWithFormat:@"%@\n%@", header, body],
                          [NSString stringWithFormat:@"%@\n%@", body, footer],
                          [NSString stringWithFormat:@"%@\n%@\n%@", header, body, footer]];
    for (NSUInteger i = 0; i < expected.count; i++) {
        // Vision can omit terminal punctuation depending on the OS release.
        NSString *actual = [pages[i + 2][@"text"] stringByReplacingOccurrencesOfString:@"días." withString:@"días"];
        require([actual isEqualToString:expected[i]],
                [NSString stringWithFormat:@"Expected one copy in reading order on p. %lu, got '%@'.", i + 3, actual]);
    }
    require([pages[6][@"text"] containsString:body] && [pages[6][@"text"] hasSuffix:footer],
            @"Short scan above a selectable footer was lost.");
    require([pages[7][@"text"] containsString:body] && [pages[7][@"text"] hasPrefix:header],
            @"Short scan below a selectable heading was lost.");
    require([pages[8][@"text"] isEqualToString:footer], @"Footer alone should be preserved.");
    print_time("Vision mixed PDF, native margins, blank page and physical citations", start);
}

int main(int argc, char **argv) {
    @autoreleasepool {
        require(argc == 2, @"Pass the fixture directory.");
        CFAbsoluteTime localizationStart = CFAbsoluteTimeGetCurrent();
        const char invalidPath[] = {(char)0xFF, '\0'};
        wb_native_set_ui_english(true);
        char *error = wb_native_pdf_pages(invalidPath);
        require([@(error) containsString:@"The PDF path is invalid."], @"Expected the native PDF error in English.");
        wb_native_free(error);
        wb_native_set_ui_english(false);
        error = wb_native_pdf_pages(invalidPath);
        require([@(error) containsString:@"La ruta del PDF no es válida."], @"Expected the native PDF error in Spanish.");
        wb_native_free(error);
        print_time("Native error switches between Spanish and English", localizationStart);

        NSURL *folder = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[1]] isDirectory:YES];
        NSURL *text = [folder URLByAppendingPathComponent:@"whisperbuddy-text-fixture.pdf"];
        NSURL *scanned = [folder URLByAppendingPathComponent:@"whisperbuddy-scan-fixture.pdf"];
        CGImageRef scan = make_scan();
        write_pdf(text, NULL);
        write_pdf(scanned, scan);
        BOOL textOK = verify_pdf(text, @"retention is 30 days", NO);
        BOOL scanOK = verify_pdf(scanned, @"Retención acordada: 30 días", YES);
        verify_mixed_pages([folder URLByAppendingPathComponent:@"whisperbuddy-mixed-fixture.pdf"], scan);

        CFAbsoluteTime start = CFAbsoluteTimeGetCurrent();
        NSString *preview = wb_png_preview(scan);
        require([preview hasPrefix:@"data:image/png;base64,iVBOR"], @"Expected a PNG data URL.");
        print_time("Screenshot PNG encoding (synthetic image)", start);
        start = CFAbsoluteTimeGetCurrent();
        NSData *png = [[NSData alloc] initWithBase64EncodedString:[preview substringFromIndex:[preview rangeOfString:@","].location + 1]
                                                          options:0];
        char *ocrJson = wb_native_screenshot_text(png.bytes, png.length);
        NSData *ocrData = [NSData dataWithBytes:ocrJson length:strlen(ocrJson)];
        wb_native_free(ocrJson);
        NSDictionary *ocr = [NSJSONSerialization JSONObjectWithData:ocrData options:0 error:NULL];
        BOOL screenshotOK = [ocr[@"value"] containsString:@"Retención acordada: 30 días"];
        if (screenshotOK) print_time("Vision screenshot OCR (synthetic image)", start);
        else fprintf(stderr, "Vision screenshot OCR FAIL. The attached PNG must expose its text to local OCR.\n");
        start = CFAbsoluteTimeGetCurrent();
        VNRecognizeTextRequest *cpu = wb_text_request(YES);
        require([[[VNImageRequestHandler alloc] initWithCGImage:scan options:@{}] performRequests:@[cpu] error:nil] &&
                [[cpu.results.firstObject topCandidates:1].firstObject.string containsString:@"Retención acordada: 30 días"],
                @"The CPU must read the text when the fast path fails.");
        if (@available(macOS 14.0, *)) {
            for (VNComputeStage stage in [cpu supportedComputeStageDevicesAndReturnError:nil]) {
                require([[cpu computeDeviceForComputeStage:stage] isKindOfClass:MLCPUComputeDevice.class], @"Every stage must run on the CPU.");
            }
        }
        print_time("Vision OCR on the CPU (synthetic image)", start);
        CGImageRelease(scan);

        start = CFAbsoluteTimeGetCurrent();
        EKEventStore *store = [EKEventStore new];
        EKEvent *event = [EKEvent eventWithEventStore:store];
        event.title = @"Retention design review (fixture)";
        event.startDate = [NSDate dateWithTimeIntervalSince1970:1000];
        event.endDate = [NSDate dateWithTimeIntervalSince1970:2000];
        event.allDay = NO;
        NSArray<NSDictionary *> *results = wb_calendar_result(@[event]);
        require(results.count == 1 && [results[0][@"title"] isEqualToString:event.title],
                @"Expected the fixture title.");
        require([results[0][@"startMs"] intValue] == 1000000 &&
                [results[0][@"endMs"] intValue] == 2000000 &&
                ![results[0][@"allDay"] boolValue], @"Expected fixture times and all-day flag.");
        print_time("EventKit event serialization (unsaved fixture)", start);

        start = CFAbsoluteTimeGetCurrent();
        NSString *series = wb_calendar_item_key(@"calendar-a", @"recurrence-key");
        require(series != nil && ![series isEqualToString:wb_calendar_item_key(@"calendar-b", @"recurrence-key")],
                @"A server item identifier must be scoped to its calendar.");
        require(wb_calendar_item_key(@"calendar-a", nil) == nil,
                @"A recurrence without a server item identifier has no stable series key.");
        NSDate *occurrenceDay = [NSDate dateWithTimeIntervalSince1970:172800];
        NSDate *nextDay = [occurrenceDay dateByAddingTimeInterval:86400];
        NSString *occurrenceKey = wb_calendar_occurrence_key(series, occurrenceDay, NO);
        require([occurrenceKey isEqualToString:wb_calendar_occurrence_key(series, occurrenceDay, NO)] &&
                ![occurrenceKey isEqualToString:wb_calendar_occurrence_key(series, nextDay, NO)],
                @"The original date distinguishes occurrences and remains their identity when moved.");
        require(![wb_calendar_occurrence_key(series, occurrenceDay, YES) isEqualToString:wb_calendar_occurrence_key(series, nextDay, YES)],
                @"All-day occurrences must retain distinct civil days.");
        print_time("EventKit identities (synthetic calendar keys)", start);

        start = CFAbsoluteTimeGetCurrent();
        NSString *notDetermined = wb_calendar_access(EKAuthorizationStatusNotDetermined);
        require([notDetermined isEqualToString:@"notDetermined"] && wb_calendar_can_request(notDetermined, YES),
                @"First use should request permission.");
        require(!wb_calendar_can_request(notDetermined, NO), @"A passive permission check should not prompt.");
        NSString *denied = wb_calendar_access(EKAuthorizationStatusDenied);
        require([denied isEqualToString:@"denied"] && !wb_calendar_can_request(denied, YES),
                @"A denied permission should not trigger another prompt.");
        NSString *restricted = wb_calendar_access(EKAuthorizationStatusRestricted);
        require([restricted isEqualToString:@"restricted"] && !wb_calendar_can_request(restricted, YES),
                @"A restricted permission should not trigger another prompt.");
        if (@available(macOS 14.0, *)) {
            NSString *writeOnly = wb_calendar_access(EKAuthorizationStatusWriteOnly);
            require([writeOnly isEqualToString:@"writeOnly"] && wb_calendar_can_request(writeOnly, YES),
                    @"Write-only access should permit requesting full access.");
            NSString *granted = wb_calendar_access(EKAuthorizationStatusFullAccess);
            require([granted isEqualToString:@"granted"] && !wb_calendar_can_request(granted, YES),
                    @"Full access should read without another prompt.");
        }
        char *json = wb_calendar_reply(denied, @[]);
        NSData *data = [NSData dataWithBytes:json length:strlen(json)];
        wb_native_free(json);
        NSDictionary *envelope = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
        require([envelope[@"value"][@"access"] isEqualToString:@"denied"] &&
                [envelope[@"value"][@"events"] count] == 0 && envelope[@"error"] == nil,
                @"A denied permission should be a structured result with no events.");
        print_time("Calendar permission policy (synthetic statuses)", start);
        require(textOK && scanOK && screenshotOK, @"One or more extraction checks failed.");
    }
    return 0;
}
