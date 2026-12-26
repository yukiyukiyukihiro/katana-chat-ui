#import "macos-native-observer.h"

BOOL responderIsTextClient(id responder) {
    return responder && [responder isKindOfClass:[NSView class]] &&
           [responder respondsToSelector:@selector(hasMarkedText)] &&
           [responder respondsToSelector:@selector(inputContext)];
}

NSView *textClientForWindow(NSWindow *window) {
    id responder = window.firstResponder;
    if (responderIsTextClient(responder) && ((NSView *)responder).window == window) return responder;
    id current = [NSTextInputContext currentInputContext].client;
    if (responderIsTextClient(current) && ((NSView *)current).window == window) return current;
    return nil;
}

NSString *copyCallbackText(id value) {
    NSString *text = nil;
    if ([value isKindOfClass:[NSString class]]) {
        text = [value copy];
    } else if ([value isKindOfClass:[NSAttributedString class]]) {
        text = [[(NSAttributedString *)value string] copy];
    } else {
        observerFatal(@"text input callback payload is neither NSString nor NSAttributedString");
    }
    if (text.length > 128) observerFatal(@"text input callback payload exceeds 128 UTF-16 units");
    return text;
}

void addRect(NSMutableDictionary *record, NSString *key, NSRect rect) {
    record[key] = @{ @"x": @(rect.origin.x), @"y": @(rect.origin.y),
                     @"width": @(rect.size.width), @"height": @(rect.size.height) };
}

NSDictionary *rangeJSON(NSRange range) {
    return @{@"location": @(range.location), @"length": @(range.length)};
}

void recordFirstRectQuery(id self, NSRange inputRange, NSRect firstRect) {
    if (self != observedTextClient || traceFD < 0) return;
    NSView *client = (NSView *)self;
    NSMutableDictionary *record = [@{
        @"kind": @"native-first-rect-query",
        @"query_uptime": @([NSProcessInfo processInfo].systemUptime),
        @"query_origin": observerStateFirstRectQuery ? @"observer-state" : @"os-client",
        @"input_range": rangeJSON(inputRange),
        @"native_has_marked": @([client respondsToSelector:@selector(hasMarkedText)] && [(id)client hasMarkedText])
    } mutableCopy];
    addRect(record, @"returned_rect", firstRect);
    if ([client respondsToSelector:@selector(markedRange)]) record[@"marked_range"] = rangeJSON([(id<NSTextInputClient>)client markedRange]);
    if (client.window) {
        addRect(record, @"window_content_rect", [client.window contentRectForFrameRect:client.window.frame]);
        addRect(record, @"view_bounds", client.bounds);
    }
    traceRecord(record);
}

NSRect observedFirstRectForCharacterRange(id self, SEL selector, NSRange range, NSRange *actualRange) {
    if (!originalFirstRectForCharacterRange) observerFatal(@"original firstRectForCharacterRange IMP is unavailable");
    NSRect result = ((NSRect (*)(id, SEL, NSRange, NSRange *))originalFirstRectForCharacterRange)(self, selector, range, actualRange);
    recordFirstRectQuery(self, range, result);
    return result;
}

void recordClientState(NSMutableDictionary *record, NSView *client) {
    if (!client || ![client respondsToSelector:@selector(hasMarkedText)]) {
        record[@"native_has_marked"] = [NSNull null];
        return;
    }
    record[@"native_has_marked"] = @([(id)client hasMarkedText]);
    if (![client respondsToSelector:@selector(markedRange)]) return;
    NSRange range = [(id<NSTextInputClient>)client markedRange];
    record[@"marked_range_location"] = @(range.location);
    record[@"marked_range_length"] = @(range.length);
    if (range.location == NSNotFound || ![client respondsToSelector:@selector(firstRectForCharacterRange:actualRange:)]) return;
    NSRange actualRange = NSMakeRange(NSNotFound, 0);
    observerStateFirstRectQuery = YES;
    NSRect firstRect = [(id<NSTextInputClient>)client firstRectForCharacterRange:range actualRange:&actualRange];
    observerStateFirstRectQuery = NO;
    record[@"first_rect_actual_location"] = @(actualRange.location);
    record[@"first_rect_actual_length"] = @(actualRange.length);
    addRect(record, @"first_rect", firstRect);
    if (client.window) {
        addRect(record, @"window_content_rect", [client.window contentRectForFrameRect:client.window.frame]);
        addRect(record, @"view_bounds", client.bounds);
    }
}

void recordTextClientCallback(NSString *kind, NSString *text, NSView *client,
                                     NSRange selectedRange, NSRange replacementRange, BOOL hasArgumentRanges) {
    NSMutableDictionary *record = [@{ @"kind": kind, @"text": text,
                                      @"callback_uptime": @([NSProcessInfo processInfo].systemUptime) } mutableCopy];
    if (hasArgumentRanges) {
        record[@"callback_selected_range"] = rangeJSON(selectedRange);
        record[@"callback_replacement_range"] = rangeJSON(replacementRange);
    }
    recordClientState(record, client);
    traceRecord(record);
}

void observedSetMarkedText(id self, SEL selector, id value, NSRange selectedRange, NSRange replacementRange) {
    if (!originalSetMarkedText) observerFatal(@"original setMarkedText IMP is unavailable");
    if (self != observedTextClient || traceFD < 0) {
        ((void (*)(id, SEL, id, NSRange, NSRange))originalSetMarkedText)(self, selector, value, selectedRange, replacementRange);
        return;
    }
    NSString *text = copyCallbackText(value);
    ((void (*)(id, SEL, id, NSRange, NSRange))originalSetMarkedText)(self, selector, value, selectedRange, replacementRange);
    recordTextClientCallback(@"native-preedit", text, (NSView *)self, selectedRange, replacementRange, YES);
}

void observedInsertText(id self, SEL selector, id value, NSRange replacementRange) {
    if (!originalInsertText) observerFatal(@"original insertText IMP is unavailable");
    if (self != observedTextClient || traceFD < 0) {
        ((void (*)(id, SEL, id, NSRange))originalInsertText)(self, selector, value, replacementRange);
        return;
    }
    NSString *text = copyCallbackText(value);
    ((void (*)(id, SEL, id, NSRange))originalInsertText)(self, selector, value, replacementRange);
    recordTextClientCallback(@"native-insert", text, (NSView *)self, NSMakeRange(NSNotFound, 0), replacementRange, YES);
}

void observedUnmarkText(id self, SEL selector) {
    if (!originalUnmarkText) observerFatal(@"original unmarkText IMP is unavailable");
    ((void (*)(id, SEL))originalUnmarkText)(self, selector);
    if (self == observedTextClient && traceFD >= 0) {
        recordTextClientCallback(@"native-unmark", @"", (NSView *)self,
                                 NSMakeRange(NSNotFound, 0), NSMakeRange(NSNotFound, 0), NO);
    }
}

void installTextClientObserver(NSView *client) {
    if (textClientObserverInstalled) observerFatal(@"text input client observer was installed twice");
    Class clientClass = object_getClass(client);
    Method markedMethod = class_getInstanceMethod(clientClass, @selector(setMarkedText:selectedRange:replacementRange:));
    Method insertMethod = class_getInstanceMethod(clientClass, @selector(insertText:replacementRange:));
    Method unmarkMethod = class_getInstanceMethod(clientClass, @selector(unmarkText));
    if (!markedMethod || !insertMethod || !unmarkMethod) observerFatal(@"NSTextInputClient callback method is unavailable");
    originalSetMarkedText = method_getImplementation(markedMethod);
    originalInsertText = method_getImplementation(insertMethod);
    originalUnmarkText = method_getImplementation(unmarkMethod);
    Method firstRectMethod = class_getInstanceMethod(clientClass, @selector(firstRectForCharacterRange:actualRange:));
    if (!firstRectMethod) observerFatal(@"NSTextInputClient firstRect method is unavailable");
    originalFirstRectForCharacterRange = method_getImplementation(firstRectMethod);
    if (originalSetMarkedText == (IMP)observedSetMarkedText ||
        originalInsertText == (IMP)observedInsertText || originalUnmarkText == (IMP)observedUnmarkText ||
        originalFirstRectForCharacterRange == (IMP)observedFirstRectForCharacterRange) {
        observerFatal(@"NSTextInputClient callback already points to observer");
    }
    observedTextClient = client;
    class_replaceMethod(clientClass, @selector(setMarkedText:selectedRange:replacementRange:),
                        (IMP)observedSetMarkedText, method_getTypeEncoding(markedMethod));
    class_replaceMethod(clientClass, @selector(insertText:replacementRange:),
                        (IMP)observedInsertText, method_getTypeEncoding(insertMethod));
    class_replaceMethod(clientClass, @selector(unmarkText), (IMP)observedUnmarkText,
                        method_getTypeEncoding(unmarkMethod));
    class_replaceMethod(clientClass, @selector(firstRectForCharacterRange:actualRange:),
                        (IMP)observedFirstRectForCharacterRange, method_getTypeEncoding(firstRectMethod));
    textClientObserverInstalled = YES;
}

void traceModeError(NSString *message) {
    traceRecord(@{@"kind": @"mode-error", @"error": message ?: @"unknown error"});
}
