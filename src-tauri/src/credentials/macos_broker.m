#import <Foundation/Foundation.h>
#import <stdio.h>
#import <string.h>
#import <sys/stat.h>
#import <unistd.h>
#import "macos_broker_signing.h"

#ifndef WB_CERTIFICATE_SHA1
#error The credential helper must be built for its signing identity.
#endif

#ifndef WB_CREDENTIAL_SERVICE
#define WB_CREDENTIAL_SERVICE "com.orlandohurtado.whisperbuddy.credentials:gemini"
#endif

static const char service[] = WB_CREDENTIAL_SERVICE;
static const char account[] = "gemini";
static const size_t maxKeyBytes = 2048;

static int emitStatus(char value) {
    return putchar(value) == EOF || fflush(stdout) == EOF;
}

static BOOL locked(OSStatus status) {
    return status == errSecInteractionNotAllowed || status == errSecAuthFailed || status == errSecUserCanceled;
}

static int readCredential(SecKeychainRef keychain) {
    SecKeychainItemRef item = NULL;
    UInt32 size = 0;
    void *bytes = NULL;
    OSStatus status = SecKeychainFindGenericPassword(keychain, sizeof(service)-1, service,
        sizeof(account)-1, account, &size, &bytes, &item);
    int result;
    if (status == errSecItemNotFound) result = emitStatus('N');
    else if (status == errSecSuccess && size == 0) result = emitStatus('D');
    else if (status == errSecSuccess && size <= maxKeyBytes) {
        result = putchar('V') == EOF || fwrite(bytes, 1, size, stdout) != size || fflush(stdout) == EOF;
    } else result = emitStatus(locked(status) ? 'L' : 'E');
    if (bytes) {
        memset_s(bytes, size, 0, size);
        SecKeychainItemFreeContent(NULL, bytes);
    }
    if (item) CFRelease(item);
    return result;
}

static int writeCredential(SecKeychainRef keychain, BOOL forget) {
    unsigned char key[2049];
    size_t size = forget ? 0 : fread(key, 1, sizeof(key), stdin);
    if (!forget && (size == 0 || size > maxKeyBytes || ferror(stdin))) {
        memset_s(key, sizeof(key), 0, sizeof(key));
        return emitStatus('E');
    }
    SecKeychainItemRef item = NULL;
    OSStatus status = SecKeychainFindGenericPassword(keychain, sizeof(service)-1, service,
        sizeof(account)-1, account, NULL, NULL, &item);
    if (status == errSecItemNotFound) {
        status = SecKeychainAddGenericPassword(keychain, sizeof(service)-1, service,
            sizeof(account)-1, account, (UInt32)size, key, NULL);
    } else if (status == errSecSuccess) {
        status = SecKeychainItemModifyAttributesAndData(item, NULL, (UInt32)size, key);
    }
    if (item) CFRelease(item);
    memset_s(key, sizeof(key), 0, sizeof(key));
    return emitStatus(status == errSecSuccess ? 'O' : locked(status) ? 'L' : 'E');
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc != 2) return 1;
        BOOL read = strcmp(argv[1], "read") == 0;
        BOOL authorize = strcmp(argv[1], "authorize") == 0;
        BOOL store = strcmp(argv[1], "store") == 0;
        BOOL forget = strcmp(argv[1], "forget") == 0;
        if (!read && !authorize && !store && !forget) return 1;
        struct stat input, output;
        if (fstat(STDIN_FILENO, &input) || fstat(STDOUT_FILENO, &output)
            || !S_ISFIFO(input.st_mode) || !S_ISFIFO(output.st_mode)) return 1;
        pid_t parent = getppid();
        CFStringRef requirement = CFSTR("identifier \"com.orlandohurtado.whisperbuddy\" and certificate leaf = H\""
            WB_CERTIFICATE_SHA1 "\"");
        if (wb_check_credential_peer(parent, requirement) != errSecSuccess || getppid() != parent) return 1;
        if (fputs("WB1\n", stdout) == EOF || fflush(stdout) == EOF) return 1;
        // The parent checks this running helper's signature before sending the go-ahead.
        if (getchar() != '!' || getppid() != parent) return 1;
        if (!authorize && SecKeychainSetUserInteractionAllowed(false) != errSecSuccess) return emitStatus('E');
        SecKeychainRef keychain = NULL;
        #ifdef WB_FIXTURE_KEYCHAIN
        if (SecKeychainOpen(WB_FIXTURE_KEYCHAIN, &keychain) != errSecSuccess) return emitStatus('E');
        #endif
        int status = read || authorize ? readCredential(keychain) : writeCredential(keychain, forget);
        if (keychain) CFRelease(keychain);
        return status;
    }
}
