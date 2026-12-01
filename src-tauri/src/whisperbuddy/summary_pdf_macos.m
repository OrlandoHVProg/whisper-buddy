#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <CoreText/CoreText.h>
#include <stdint.h>

static CGSize const pageSize = {595.28, 841.89};
static CGFloat const margin = 54;
static NSString *const headingAttribute = @"WhisperBuddyHeading";

static NSColor *summaryInk(void) {
    return [NSColor colorWithSRGBRed:0.13 green:0.12 blue:0.16 alpha:1];
}

static NSColor *summaryAccent(void) {
    return [NSColor colorWithSRGBRed:0.36 green:0.25 blue:0.49 alpha:1];
}

static NSFont *summaryFont(CGFloat size, BOOL strong, BOOL emphasis, BOOL code) {
    if (code) return [NSFont monospacedSystemFontOfSize:size weight:NSFontWeightRegular];
    NSFont *font = [NSFont systemFontOfSize:size weight:strong ? NSFontWeightSemibold : NSFontWeightRegular];
    return emphasis ? [[NSFontManager sharedFontManager] convertFont:font toHaveTrait:NSItalicFontMask] : font;
}

API_AVAILABLE(macos(12.0))
static NSPresentationIntent *summaryIntent(NSPresentationIntent *intent, NSPresentationIntentKind kind) {
    for (; intent != nil; intent = intent.parentIntent) {
        if (intent.intentKind == kind) return intent;
    }
    return nil;
}

API_AVAILABLE(macos(12.0))
static NSAttributedString *summaryBody(NSString *markdown) {
    NSRegularExpression *comments = [NSRegularExpression regularExpressionWithPattern:@"<!--.*?-->"
        options:NSRegularExpressionDotMatchesLineSeparators error:nil];
    NSString *visible = [comments stringByReplacingMatchesInString:markdown options:0
        range:NSMakeRange(0, markdown.length) withTemplate:@""];
    NSAttributedStringMarkdownParsingOptions *options = [NSAttributedStringMarkdownParsingOptions new];
    options.interpretedSyntax = NSAttributedStringMarkdownInterpretedSyntaxFull;
    options.failurePolicy = NSAttributedStringMarkdownParsingFailureReturnPartiallyParsedIfPossible;
    NSAttributedString *parsed = [[NSAttributedString alloc] initWithMarkdownString:visible
        options:options baseURL:nil error:nil];
    NSMutableAttributedString *body = [[NSMutableAttributedString alloc] initWithString:@""];
    if (parsed == nil) return body;
    __block NSInteger previousListItem = NSNotFound;
    __block NSInteger previousTableRow = NSNotFound;
    [parsed enumerateAttribute:NSPresentationIntentAttributeName inRange:NSMakeRange(0, parsed.length)
        options:0 usingBlock:^(id value, NSRange range, __unused BOOL *stop) {
        NSPresentationIntent *intent = value;
        NSPresentationIntent *item = summaryIntent(intent, NSPresentationIntentKindListItem);
        NSPresentationIntent *row = summaryIntent(intent, NSPresentationIntentKindTableRow);
        if (row == nil) row = summaryIntent(intent, NSPresentationIntentKindTableHeaderRow);
        BOOL sameTableRow = row != nil && row.identity == previousTableRow;
        BOOL title = intent.intentKind == NSPresentationIntentKindHeader && intent.headerLevel == 1;
        BOOL heading = intent.intentKind == NSPresentationIntentKindHeader;
        BOOL code = intent.intentKind == NSPresentationIntentKindCodeBlock;
        BOOL quote = summaryIntent(intent, NSPresentationIntentKindBlockQuote) != nil;
        CGFloat size = title ? 25 : heading ? 15 : code ? 10.5 : 11.5;
        NSMutableParagraphStyle *style = [NSMutableParagraphStyle new];
        style.lineSpacing = title ? 2 : 3.5;
        style.paragraphSpacingBefore = heading && !title ? 7 : 0;
        style.paragraphSpacing = title ? 16 : (item != nil || row != nil) ? 5 : 9;
        style.lineBreakMode = NSLineBreakByWordWrapping;
        NSMutableAttributedString *paragraph = [[NSMutableAttributedString alloc] initWithString:@""];
        NSDictionary *base = @{NSFontAttributeName: summaryFont(size, heading, quote, code),
            NSForegroundColorAttributeName: heading ? summaryAccent() : summaryInk()};
        [parsed enumerateAttributesInRange:range options:0 usingBlock:^(NSDictionary<NSAttributedStringKey,id> *attributes, NSRange span, __unused BOOL *stopSpan) {
            NSInlinePresentationIntent inlineStyle = [attributes[NSInlinePresentationIntentAttributeName] unsignedIntegerValue];
            if ((inlineStyle & (NSInlinePresentationIntentInlineHTML | NSInlinePresentationIntentBlockHTML)) != 0) return;
            BOOL strong = heading || (inlineStyle & NSInlinePresentationIntentStronglyEmphasized) != 0;
            BOOL emphasized = quote || (inlineStyle & NSInlinePresentationIntentEmphasized) != 0;
            BOOL monospace = code || (inlineStyle & NSInlinePresentationIntentCode) != 0;
            BOOL reference = attributes[NSLinkAttributeName] != nil;
            NSDictionary *appearance = @{NSFontAttributeName: summaryFont(size, strong, emphasized, monospace),
                NSForegroundColorAttributeName: heading || reference ? summaryAccent() : summaryInk()};
            [paragraph appendAttributedString:[[NSAttributedString alloc] initWithString:[parsed.string substringWithRange:span] attributes:appearance]];
        }];
        if (paragraph.length == 0) return;
        if (item != nil) {
            CGFloat indent = 16 * MAX(item.indentationLevel - 1, 0);
            style.headIndent = indent + 17;
            style.firstLineHeadIndent = style.headIndent;
            if (item.identity != previousListItem) {
                BOOL ordered = item.parentIntent.intentKind == NSPresentationIntentKindOrderedList;
                NSString *marker = ordered ? [NSString stringWithFormat:@"%ld.\t", (long)item.ordinal] : @"•\t";
                style.firstLineHeadIndent = indent;
                style.tabStops = @[[[NSTextTab alloc] initWithTextAlignment:NSTextAlignmentLeft location:style.headIndent options:@{}]];
                [paragraph insertAttributedString:[[NSAttributedString alloc] initWithString:marker attributes:base] atIndex:0];
            }
        } else if (quote || code) {
            style.firstLineHeadIndent = 13;
            style.headIndent = 13;
        }
        previousListItem = item == nil ? NSNotFound : item.identity;
        previousTableRow = row == nil ? NSNotFound : row.identity;
        if (sameTableRow && body.length > 0) {
            [body replaceCharactersInRange:NSMakeRange(body.length-1, 1) withString:@"  |  "];
        }
        [paragraph appendAttributedString:[[NSAttributedString alloc] initWithString:@"\n" attributes:base]];
        [paragraph addAttribute:NSParagraphStyleAttributeName value:style range:NSMakeRange(0, paragraph.length)];
        if (heading) [paragraph addAttribute:headingAttribute value:@YES range:NSMakeRange(0, paragraph.length)];
        [body appendAttributedString:paragraph];
    }];
    return body;
}

static void pdfLabel(CGContextRef context, NSString *text, CGPoint origin, BOOL alignRight) {
    NSDictionary *style = @{NSFontAttributeName: [NSFont systemFontOfSize:9 weight:NSFontWeightMedium],
        NSForegroundColorAttributeName: summaryAccent()};
    NSAttributedString *label = [[NSAttributedString alloc] initWithString:text attributes:style];
    CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)label);
    if (alignRight) origin.x -= CTLineGetTypographicBounds(line, NULL, NULL, NULL);
    CGContextSetTextPosition(context, origin.x, origin.y);
    CTLineDraw(line, context);
    CFRelease(line);
}

static CFIndex pageEnd(CTFramesetterRef framesetter, NSAttributedString *body, CGRect column, CFRange printed) {
    CFIndex end = printed.location + printed.length;
    if (end >= (CFIndex)body.length) return end;
    NSRange last = [body.string paragraphRangeForRange:NSMakeRange(end - 1, 0)];
    if (end < (CFIndex)NSMaxRange(last) && printed.location < (CFIndex)last.location) {
        CGSize constraint = CGSizeMake(column.size.width, CGFLOAT_MAX);
        CFRange paragraph = CFRangeMake((CFIndex)last.location, (CFIndex)last.length);
        CGSize size = CTFramesetterSuggestFrameSizeWithConstraints(framesetter, paragraph, NULL, constraint, NULL);
        if (size.height < column.size.height / 3) end = (CFIndex)last.location;
    }
    NSRange previous = [body.string paragraphRangeForRange:NSMakeRange(end - 1, 0)];
    if (printed.location < (CFIndex)previous.location && [body attribute:headingAttribute atIndex:previous.location effectiveRange:NULL] != nil) {
        end = (CFIndex)previous.location;
    }
    return end;
}

static NSData *summaryPDF(NSAttributedString *body, NSString *title) {
    NSMutableData *bytes = [NSMutableData data];
    CGDataConsumerRef consumer = CGDataConsumerCreateWithCFData((__bridge CFMutableDataRef)bytes);
    if (consumer == NULL) return nil;
    CGRect page = CGRectMake(0, 0, pageSize.width, pageSize.height);
    NSDictionary *metadata = @{(__bridge NSString *)kCGPDFContextCreator: @"WhisperBuddy",
        (__bridge NSString *)kCGPDFContextTitle: title};
    CGContextRef context = CGPDFContextCreate(consumer, &page, (__bridge CFDictionaryRef)metadata);
    CGDataConsumerRelease(consumer);
    if (context == NULL) return nil;

    CGRect column = CGRectMake(margin, 66, pageSize.width - 2 * margin, pageSize.height - 132);
    CGPathRef columnPath = CGPathCreateWithRect(column, NULL);
    CTFramesetterRef framesetter = CTFramesetterCreateWithAttributedString((__bridge CFAttributedStringRef)body);
    CFIndex start = 0;
    NSUInteger number = 1;
    while (start < (CFIndex)body.length) {
        CTFrameRef frame = CTFramesetterCreateFrame(framesetter, CFRangeMake(start, 0), columnPath, NULL);
        CFRange printed = CTFrameGetVisibleStringRange(frame);
        if (printed.length == 0) {
            CFRelease(frame);
            break;
        }
        CFIndex end = pageEnd(framesetter, body, column, printed);
        if (end < printed.location + printed.length) {
            CFRelease(frame);
            frame = CTFramesetterCreateFrame(framesetter, CFRangeMake(start, end - start), columnPath, NULL);
        }
        CGPDFContextBeginPage(context, NULL);
        CGContextSetTextMatrix(context, CGAffineTransformIdentity);
        pdfLabel(context, @"WhisperBuddy", CGPointMake(margin, pageSize.height - 42), NO);
        CGContextSetStrokeColorWithColor(context, [summaryAccent() colorWithAlphaComponent:0.25].CGColor);
        CGContextSetLineWidth(context, 0.5);
        CGContextMoveToPoint(context, margin, 53);
        CGContextAddLineToPoint(context, pageSize.width-margin, 53);
        CGContextStrokePath(context);
        pdfLabel(context, [NSString stringWithFormat:@"%lu", (unsigned long)number], CGPointMake(pageSize.width-margin, 35), YES);
        CTFrameDraw(frame, context);
        CGPDFContextEndPage(context);
        CFRelease(frame);
        start = end;
        number++;
    }
    CFRelease(framesetter);
    CGPathRelease(columnPath);
    CGPDFContextClose(context);
    CGContextRelease(context);
    return start == (CFIndex)body.length && number > 1 ? bytes : nil;
}

int wb_native_render_summary_pdf(const char *markdown, const char *title,
    void (*receive)(void *, const uint8_t *, size_t), void *context) {
    @autoreleasepool {
        if (@available(macOS 12.0, *)) {
            NSString *source = [NSString stringWithUTF8String:markdown];
            NSString *documentTitle = [NSString stringWithUTF8String:title];
            if (source == nil || documentTitle == nil) return 1;
            NSAttributedString *body = summaryBody(source);
            if ([body.string stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet].length == 0) return 2;
            NSData *pdf = summaryPDF(body, documentTitle);
            if (pdf.length == 0) return 1;
            receive(context, pdf.bytes, pdf.length);
            return 0;
        }
        return 1;
    }
}
