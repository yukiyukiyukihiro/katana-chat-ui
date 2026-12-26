#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <objc/message.h>
#import <objc/runtime.h>
#import <fcntl.h>
#import <unistd.h>
#import <stdlib.h>
#import <string.h>
#import <errno.h>

extern const char *kExpectedSource;
extern int traceFD;
extern NSString *preparePath;
extern NSTimer *prepareTimer;
extern BOOL modeReady;
extern IMP originalSendEvent;
extern NSString *lastPreparePendingState;
extern BOOL sendEventObserverInstalled;
extern id observedTextClient;
extern IMP originalSetMarkedText;
extern IMP originalInsertText;
extern IMP originalUnmarkText;
extern BOOL textClientObserverInstalled;
extern IMP originalFirstRectForCharacterRange;
extern BOOL observerStateFirstRectQuery;

void observerFatal(NSString *message); void writeAll(const char *bytes, size_t length); void traceRecord(NSDictionary *record);
NSString *requiredAbsolutePath(const char *name); void openTrace(void); BOOL responderIsTextClient(id responder); NSView *textClientForWindow(NSWindow *window);
NSString *copyCallbackText(id value); void addRect(NSMutableDictionary *record, NSString *key, NSRect rect); NSDictionary *rangeJSON(NSRange range);
void recordFirstRectQuery(id self, NSRange inputRange, NSRect firstRect); NSRect observedFirstRectForCharacterRange(id self, SEL selector, NSRange range, NSRange *actualRange);
void recordClientState(NSMutableDictionary *record, NSView *client); void recordTextClientCallback(NSString *kind, NSString *text, NSView *client, NSRange selectedRange, NSRange replacementRange, BOOL hasArgumentRanges);
void observedSetMarkedText(id self, SEL selector, id value, NSRange selectedRange, NSRange replacementRange); void observedInsertText(id self, SEL selector, id value, NSRange replacementRange); void observedUnmarkText(id self, SEL selector); void installTextClientObserver(NSView *client);
void traceModeError(NSString *message); void prepareInputContext(void); void recordProcessedKey(NSEvent *event, NSString *eventType, NSTimeInterval handlerEnd); void observedSendEvent(id self, SEL selector, NSEvent *event); void installSendEventObserver(void);
void prepareTimerFired(NSTimer *timer); void didFinishLaunching(NSNotification *notification); void didTerminate(NSNotification *notification); void nativeObserverConstructor(void);
