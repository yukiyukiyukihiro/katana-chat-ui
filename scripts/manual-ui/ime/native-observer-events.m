#import "macos-native-observer.h"

void recordProcessedKey(NSEvent *event, NSString *eventType, NSTimeInterval handlerEnd) {
    NSWindow *window = event.window;
    id responder = window.firstResponder;
    NSNumber *marked = nil;
    NSNumber *clientMatchesWindow = nil;
    NSView *responderView = [responder isKindOfClass:[NSView class]] ? responder : nil;
    if (window && responderView && responderView.window == window && [responderView respondsToSelector:@selector(hasMarkedText)]) {
        marked = @([(id)responderView hasMarkedText]);
        clientMatchesWindow = @YES;
    } else {
        NSTextInputContext *current = [NSTextInputContext currentInputContext];
        id currentClient = current.client;
        NSView *currentView = [currentClient isKindOfClass:[NSView class]] ? currentClient : nil;
        if (window && currentView && currentView.window == window && [currentView respondsToSelector:@selector(hasMarkedText)]) {
            marked = @([(id)currentView hasMarkedText]);
            clientMatchesWindow = @YES;
        } else {
            clientMatchesWindow = @NO;
        }
    }
    NSMutableDictionary *record = [@{@"kind": @"key-processed",
                                     @"event_type": eventType,
                                     @"key_code": @(event.keyCode),
                                     @"event_timestamp": @(event.timestamp),
                                     @"handler_end_uptime": @(handlerEnd),
                                     @"client_matches_window": clientMatchesWindow} mutableCopy];
    NSView *textClient = textClientForWindow(window);
    if (textClient) {
        NSTextInputContext *context = [textClient inputContext];
        record[@"input_context_source"] = context.selectedKeyboardInputSource ?: @"";
        recordClientState(record, textClient);
    } else {
        record[@"native_has_marked"] = marked ?: [NSNull null];
    }
    traceRecord(record);
}

void observedSendEvent(id self, SEL selector, NSEvent *event) {
    if (!originalSendEvent) observerFatal(@"original NSApplication sendEvent IMP is unavailable");
    // 元の処理が返った後だけ観測し、非同期の事前monitorを完了通知に使わない。
    ((void (*)(id, SEL, NSEvent *))originalSendEvent)(self, selector, event);
    if (modeReady && (event.type == NSEventTypeKeyDown || event.type == NSEventTypeKeyUp)) {
        recordProcessedKey(event, event.type == NSEventTypeKeyDown ? @"keyDown" : @"keyUp",
                           [NSProcessInfo processInfo].systemUptime);
    }
}

void installSendEventObserver(void) {
    if (sendEventObserverInstalled) return;
    Class appClass = [NSApp class];
    SEL selector = @selector(sendEvent:);
    Method method = class_getInstanceMethod(appClass, selector);
    if (!method) observerFatal(@"NSApplication sendEvent method is unavailable");
    originalSendEvent = method_getImplementation(method);
    if (originalSendEvent == (IMP)observedSendEvent) observerFatal(@"NSApplication sendEvent already points to observer");
    class_replaceMethod(appClass, selector, (IMP)observedSendEvent, method_getTypeEncoding(method));
    sendEventObserverInstalled = YES;
}
