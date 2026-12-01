#import <Foundation/Foundation.h>
#import <CommonCrypto/CommonDigest.h>
#import "macos_broker_signing.h"

bool wb_require_credential_broker(void) {
    @autoreleasepool {
        id value = [NSBundle.mainBundle objectForInfoDictionaryKey:@"WBRequireCredentialBroker"];
        return [value isKindOfClass:NSNumber.class] && [value boolValue];
    }
}

// Derive the helper requirement from this process's actual code identity.
// A path, a claimed app name and an unsigned file are insufficient.
static NSString *wb_broker_requirement(void) {
        SecCodeRef code = NULL;
        SecStaticCodeRef staticCode = NULL;
        CFDictionaryRef info = NULL;
        if (SecCodeCopySelf(kSecCSDefaultFlags, &code) != errSecSuccess) return nil;
        OSStatus status = SecCodeCopyStaticCode(code, kSecCSDefaultFlags, &staticCode);
        CFRelease(code);
        if (status != errSecSuccess) return nil;
        status = SecCodeCopySigningInformation(staticCode, kSecCSSigningInformation, &info);
        CFRelease(staticCode);
        if (status != errSecSuccess) return nil;
        NSDictionary *signing = CFBridgingRelease(info);
        NSArray *chain = signing[(__bridge NSString *)kSecCodeInfoCertificates];
        if (chain.count == 0) return nil;
        NSData *certificate = CFBridgingRelease(SecCertificateCopyData((__bridge SecCertificateRef)chain[0]));
        if (certificate.length == 0 || certificate.length > UINT32_MAX) return nil;
        unsigned char digest[CC_SHA1_DIGEST_LENGTH];
        // The Security.framework certificate-leaf requirement defines its identifier as SHA-1.
        CC_SHA1(certificate.bytes, (CC_LONG)certificate.length, digest);
        NSMutableString *hash = [NSMutableString stringWithCapacity:CC_SHA1_DIGEST_LENGTH * 2];
        for (size_t i = 0; i < sizeof(digest); ++i) [hash appendFormat:@"%02x", digest[i]];
        return [NSString stringWithFormat:
            @"identifier \"com.orlandohurtado.whisperbuddy.credentials\" and certificate leaf = H\"%@\"", hash];
}

bool wb_verify_credential_broker(pid_t pid) {
    @autoreleasepool {
        NSString *requirement = wb_broker_requirement();
        return requirement && wb_check_credential_peer(pid, (__bridge CFStringRef)requirement) == errSecSuccess;
    }
}

bool wb_verify_credential_broker_file(const char *path) {
    @autoreleasepool {
        NSString *requirementText = wb_broker_requirement();
        if (!requirementText) return false;
        NSString *filename = [[NSFileManager defaultManager] stringWithFileSystemRepresentation:path length:strlen(path)];
        NSURL *url = [NSURL fileURLWithPath:filename];
        SecStaticCodeRef code = NULL;
        SecRequirementRef requirement = NULL;
        OSStatus status = SecStaticCodeCreateWithPath((__bridge CFURLRef)url, kSecCSDefaultFlags, &code);
        if (status == errSecSuccess) status = SecRequirementCreateWithString((__bridge CFStringRef)requirementText, kSecCSDefaultFlags, &requirement);
        if (status == errSecSuccess) status = SecStaticCodeCheckValidity(code, kSecCSStrictValidate, requirement);
        if (requirement) CFRelease(requirement);
        if (code) CFRelease(code);
        return status == errSecSuccess;
    }
}
