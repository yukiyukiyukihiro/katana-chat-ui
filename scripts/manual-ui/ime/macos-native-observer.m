#import "macos-native-observer.h"

#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#import <objc/message.h>
#import <objc/runtime.h>
#import <fcntl.h>
#import <unistd.h>
#import <stdlib.h>
#import <string.h>
#import <errno.h>

const char *kExpectedSource = "com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese";
int traceFD = -1;
NSString *preparePath;
NSTimer *prepareTimer;
BOOL modeReady = NO;
IMP originalSendEvent = NULL;
void installSendEventObserver(void);
NSString *lastPreparePendingState;
BOOL sendEventObserverInstalled = NO;
id observedTextClient = nil;
IMP originalSetMarkedText = NULL;
IMP originalInsertText = NULL;
IMP originalUnmarkText = NULL;
BOOL textClientObserverInstalled = NO;
IMP originalFirstRectForCharacterRange = NULL;
BOOL observerStateFirstRectQuery = NO;

void installTextClientObserver(NSView *client);

void observerFatal(NSString *message) {
    fprintf(stderr, "macOS native observer: %s\n", message.UTF8String ?: "unknown error");
    fflush(stderr);
    _exit(1);
}

void writeAll(const char *bytes, size_t length) {
    while (length > 0) {
        ssize_t written = write(traceFD, bytes, length);
        if (written > 0) {
            bytes += written;
            length -= (size_t)written;
            continue;
        }
        if (written < 0 && errno == EINTR) continue;
        observerFatal([NSString stringWithFormat:@"trace write failed: errno=%d", errno]);
    }
}

void traceRecord(NSDictionary *record) {
    if (traceFD < 0) observerFatal(@"trace is not open");
    NSError *error = nil;
    NSData *data = [NSJSONSerialization dataWithJSONObject:record options:0 error:&error];
    if (!data) observerFatal([NSString stringWithFormat:@"trace JSON serialization failed: %@", error]);
    writeAll(data.bytes, data.length);
    uint8_t newline = '\n';
    writeAll((const char *)&newline, 1);
    if (fsync(traceFD) != 0) observerFatal([NSString stringWithFormat:@"trace fsync failed: errno=%d", errno]);
}

NSString *requiredAbsolutePath(const char *name) {
    const char *value = getenv(name);
    if (!value || value[0] != '/') {
        observerFatal([NSString stringWithFormat:@"%s must be an absolute path", name]);
    }
    return [NSString stringWithUTF8String:value];
}

void openTrace(void) {
    NSString *path = requiredAbsolutePath("KCU_NATIVE_IME_TRACE_PATH");
    traceFD = open(path.fileSystemRepresentation, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    if (traceFD < 0) observerFatal([NSString stringWithFormat:@"cannot create trace with O_EXCL: %@", path]);
    traceRecord(@{@"kind": @"observer-loaded"});
}
