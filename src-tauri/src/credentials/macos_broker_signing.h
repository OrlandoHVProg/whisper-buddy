#include <Security/Security.h>

static OSStatus wb_check_credential_peer(pid_t pid, CFStringRef requirementText) {
    if (pid <= 1) return errSecParam;
    SecCodeRef peer = NULL;
    SecRequirementRef requirement = NULL;
    CFNumberRef number = CFNumberCreate(NULL, kCFNumberIntType, &pid);
    const void *keys[] = { kSecGuestAttributePid };
    const void *values[] = { number };
    CFDictionaryRef attributes = CFDictionaryCreate(NULL, keys, values, 1,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    OSStatus status = SecCodeCopyGuestWithAttributes(NULL, attributes, kSecCSDefaultFlags, &peer);
    if (status == errSecSuccess) status = SecRequirementCreateWithString(requirementText, kSecCSDefaultFlags, &requirement);
    if (status == errSecSuccess) status = SecCodeCheckValidity(peer, kSecCSDefaultFlags, requirement);
    if (requirement) CFRelease(requirement);
    if (peer) CFRelease(peer);
    CFRelease(attributes);
    CFRelease(number);
    return status;
}
