#import <Foundation/Foundation.h>
#import <Security/Security.h>

extern bool wb_verify_credential_broker(pid_t pid);
extern bool wb_verify_credential_broker_file(const char *path);

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc != 3) return 1;
        NSString *operation = [NSString stringWithUTF8String:argv[1]];
        if ([operation isEqualToString:@"create"]) {
            SecKeychainRef fixture = NULL;
            const char password[] = "fixture-only";
            OSStatus status = SecKeychainCreate(argv[2], sizeof(password)-1, password, false, NULL, &fixture);
            if (fixture) CFRelease(fixture);
            if (status != errSecSuccess) fprintf(stderr, "Could not create fixture Keychain: %d\n", status);
            return status != errSecSuccess;
        }
        NSString *const fakeKey = @"fixture-api-key";
        NSData *fixtureKey = [fakeKey dataUsingEncoding:NSUTF8StringEncoding];
        const char legacyService[] = "com.orlandohurtado.whisperbuddy:gemini";
        const char account[] = "gemini";
        BOOL migrate = [operation isEqualToString:@"migrate"];
        if (migrate) {
            // Create and authorize legacy data in the isolated Keychain before
            // copying it through the same pipes as the real Settings migration.
            if (argc != 3 || SecKeychainSetUserInteractionAllowed(false)) return 7;
            SecKeychainRef fixture = NULL;
            OSStatus status = SecKeychainOpen(argv[2], &fixture);
            if (status == errSecSuccess) status = SecKeychainAddGenericPassword(fixture,
                sizeof(legacyService)-1, legacyService, sizeof(account)-1, account,
                (UInt32)fixtureKey.length, fixtureKey.bytes, NULL);
            UInt32 size = 0;
            void *bytes = NULL;
            if (status == errSecSuccess) status = SecKeychainFindGenericPassword(fixture,
                sizeof(legacyService)-1, legacyService, sizeof(account)-1, account, &size, &bytes, NULL);
            if (fixture) CFRelease(fixture);
            if (status != errSecSuccess) return 8;
            fixtureKey = [NSData dataWithBytes:bytes length:size];
            SecKeychainItemFreeContent(NULL, bytes);
        }
        BOOL unauthorized = [operation isEqualToString:@"check-unauthorized"];
        NSURL *helper = [[NSBundle.mainBundle.bundleURL URLByAppendingPathComponent:
            @"Contents/Helpers/WhisperBuddyCredentials.app"] URLByStandardizingPath];
        if (!unauthorized && !wb_verify_credential_broker_file(helper.fileSystemRepresentation)) return 2;
        NSTask *task = [NSTask new];
        task.executableURL = [helper URLByAppendingPathComponent:@"Contents/MacOS/whisperbuddy-credentials"];
        task.arguments = @[unauthorized ? @"read" : migrate ? @"store" : operation];
        NSPipe *input = [NSPipe pipe], *output = [NSPipe pipe];
        task.standardInput = input;
        task.standardOutput = output;
        if (![task launchAndReturnError:nil]) return 3;
        NSData *hello = [output.fileHandleForReading readDataOfLength:4];
        if (unauthorized) {
            [task waitUntilExit];
            return hello.length == 0 && task.terminationStatus != 0 ? 0 : 4;
        }
        if (![hello isEqualToData:[@"WB1\n" dataUsingEncoding:NSUTF8StringEncoding]] || !wb_verify_credential_broker(task.processIdentifier)) {
            [task terminate];
            [task waitUntilExit];
            return 5;
        }
        [input.fileHandleForWriting writeData:[NSData dataWithBytes:"!" length:1]];
        if (migrate) [input.fileHandleForWriting writeData:fixtureKey];
        [input.fileHandleForWriting closeFile];
        NSData *reply = [output.fileHandleForReading readDataToEndOfFile];
        [task waitUntilExit];
        NSString *expected = migrate ? @"O" : [NSString stringWithUTF8String:argv[2]];
        if ([expected isEqualToString:@"V"]) expected = [expected stringByAppendingString:fakeKey];
        if (task.terminationStatus != 0 || ![reply isEqualToData:[expected dataUsingEncoding:NSUTF8StringEncoding]]) {
            fprintf(stderr, "Fixture version %d operation %s did not produce its expected status\n", WB_FIXTURE_VERSION, argv[1]);
            return 6;
        }
        printf("Fixture version %d: %s passed\n", WB_FIXTURE_VERSION, argv[1]);
        return 0;
    }
}
