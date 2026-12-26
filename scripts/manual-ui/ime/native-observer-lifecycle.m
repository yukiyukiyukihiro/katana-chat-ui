#import "macos-native-observer.h"

void prepareInputContext(void) {
    NSWindow *window = NSApp.keyWindow;
    NSView *responder = textClientForWindow(window);
    if (!window || !responder) {
        traceRecord(@{@"kind": @"mode-error", @"error": @"key window has no active NSTextInputClient",
                      @"first_responder_class": window.firstResponder ? NSStringFromClass([window.firstResponder class]) : @"<nil>"});
        observerFatal(@"input context prepare failed: first responder is not NSTextInputClient");
    }
    NSTextInputContext *context = [(NSView *)responder inputContext];
    if (!context) {
        traceModeError(@"own input context is unavailable");
        observerFatal(@"input context prepare failed: context unavailable");
    }
    BOOL markedBeforePrepare = [(id)responder hasMarkedText];
    if (markedBeforePrepare) {
        traceModeError(@"first responder already has marked text before input source prepare");
        observerFatal(@"input context prepare refused while marked text is active");
    }
    installSendEventObserver();
    // 入力方式は専用runnerの本物の入力メニューで選択し、ここでは観測だけ行う。
    NSTextInputContext *current = [NSTextInputContext currentInputContext];
    BOOL selected = [context.selectedKeyboardInputSource isEqualToString:[NSString stringWithUTF8String:kExpectedSource]];
    BOOL currentClient = current && current.client == (id)responder;
    BOOL marked = [(id)responder hasMarkedText];
    BOOL clientMatchesWindow = currentClient && responder.window == window;
    BOOL active = NSApp.isActive;
    BOOL key = window.isKeyWindow;
    BOOL visible = window.isVisible;
    if (!selected || !currentClient || !clientMatchesWindow || marked || !active || !key || !visible) {
        traceRecord(@{@"kind": @"mode-error", @"error": @"input context prepare did not reach the required state",
                      @"selected_input_source": context.selectedKeyboardInputSource ?: @"",
                      @"selected_matches": @(selected), @"current_client_matches": @(currentClient),
                      @"client_matches_window": @(clientMatchesWindow), @"actual_has_marked": @(marked),
                      @"app_active": @(active), @"window_key": @(key), @"window_visible": @(visible),
                      @"responder_class": NSStringFromClass([responder class]),
                      @"allowed_locales": context.allowedInputSourceLocales ?: (id)[NSNull null]});
        observerFatal(@"input context prepare did not reach the required state");
    }
    installTextClientObserver(responder);
    NSMutableDictionary *ready = [@{@"kind": @"mode-ready",
                  @"selected_input_source": context.selectedKeyboardInputSource ?: @"",
                  @"selected_matches": @(selected),
                  @"current_client_matches": @(currentClient),
                  @"client_matches_window": @(clientMatchesWindow),
                  @"app_active": @(active), @"window_key": @(key), @"window_visible": @(visible),
                  @"actual_has_marked": @(marked)} mutableCopy];
    addRect(ready, @"window_content_rect", [window contentRectForFrameRect:window.frame]);
    traceRecord(ready);
    modeReady = YES;
}

void prepareTimerFired(NSTimer *timer) {
    (void)timer;
    if (modeReady) return;
    NSString *path = preparePath;
    if (![[NSFileManager defaultManager] fileExistsAtPath:path]) return;
    NSWindow *window = NSApp.keyWindow;
    if (!NSApp.isActive || !window.isKeyWindow || !window.isVisible || !textClientForWindow(window)) {
        NSString *state = [NSString stringWithFormat:@"%d/%d/%d/%@", NSApp.isActive, window.isKeyWindow,
                           window.isVisible, window.firstResponder ? NSStringFromClass([window.firstResponder class]) : @"<nil>"];
        if (![state isEqualToString:lastPreparePendingState]) {
            traceRecord(@{@"kind": @"mode-pending", @"state": state});
            lastPreparePendingState = state;
        }
        return;
    }
    [prepareTimer invalidate];
    prepareTimer = nil;
    prepareInputContext();
}

void didFinishLaunching(NSNotification *notification) {
    (void)notification;
    if (prepareTimer || modeReady) return;
    prepareTimer = [NSTimer timerWithTimeInterval:0.05 repeats:YES block:^(NSTimer *timer) {
        prepareTimerFired(timer);
    }];
    [[NSRunLoop mainRunLoop] addTimer:prepareTimer forMode:NSRunLoopCommonModes];
}

void didTerminate(NSNotification *notification) {
    (void)notification;
    if (!modeReady) {
        traceModeError(@"prepare request did not arrive before application termination");
        observerFatal(@"observer terminated without mode-ready");
    }
    if (traceFD >= 0) close(traceFD);
    traceFD = -1;
}

__attribute__((constructor))
void nativeObserverConstructor(void) {
    const char *actions = getenv("GITHUB_ACTIONS");
    const char *runnerOS = getenv("RUNNER_OS");
    const char *expectedBinary = getenv("KCU_NATIVE_IME_EXPECTED_BINARY");
    const char *program = getprogname();
    if (!actions || strcmp(actions, "true") != 0 || !runnerOS || strcmp(runnerOS, "macOS") != 0 ||
        !expectedBinary || !program || strcmp(program, expectedBinary) != 0) {
        return;
    }
    @autoreleasepool {
    // NSAppの生成は各backendに任せ、検証側が先に共有instanceを作らない。
        openTrace();
        preparePath = requiredAbsolutePath("KCU_NATIVE_IME_PREPARE_PATH");
        [[NSNotificationCenter defaultCenter] addObserverForName:NSApplicationDidFinishLaunchingNotification
                                                           object:nil
                                                            queue:[NSOperationQueue mainQueue]
                                                       usingBlock:^(NSNotification *note) {
            didFinishLaunching(note);
        }];
        [[NSNotificationCenter defaultCenter] addObserverForName:NSApplicationWillTerminateNotification
                                                           object:nil
                                                            queue:[NSOperationQueue mainQueue]
                                                       usingBlock:^(NSNotification *note) {
            didTerminate(note);
        }];
    }
}
