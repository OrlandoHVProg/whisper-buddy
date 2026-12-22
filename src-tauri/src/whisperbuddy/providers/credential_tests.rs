use super::{CredentialRead, GeminiCredential, GeminiKey};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};
use zeroize::Zeroizing;

fn test_key(value: &str) -> CredentialRead {
    CredentialRead::Ready(Zeroizing::new(value.into()))
}

#[test]
fn local_gemini_import_never_falls_back_after_lock_removal_or_relaunch() {
    let path = std::env::temp_dir().join(format!("wb-gemini-import-{}", uuid::Uuid::new_v4()));
    let vault = path.join("credentials/gemini-v1.json");
    let cache = GeminiCredential::with_local_store(vault.clone());
    let legacy_key = "fictional legacy key for import";
    assert!(matches!(
        cache.read(false, || Ok(test_key(legacy_key))).unwrap(),
        GeminiKey::Ready(_)
    ));
    cache
        .configure_local("test passphrase for vault", None, || {
            panic!("reuse the already authorized key")
        })
        .unwrap();
    assert_eq!(
        cache
            .read(false, || panic!("local key has priority"))
            .unwrap()
            .require()
            .unwrap()
            .as_str(),
        legacy_key
    );
    cache.write(None, |value| cache.persist_key(value)).unwrap();
    assert!(matches!(
        cache
            .read(false, || panic!("removal must not restore the old key"))
            .unwrap(),
        GeminiKey::Missing
    ));
    let reopened = GeminiCredential::with_local_store(vault.clone());
    assert!(matches!(
        reopened
            .read(false, || panic!(
                "locked local storage must not read Keychain"
            ))
            .unwrap(),
        GeminiKey::Locked
    ));
    reopened
        .0
        .local
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .unlock("test passphrase for vault")
        .unwrap();
    assert!(matches!(
        reopened
            .read(false, || panic!(
                "empty local storage remains authoritative"
            ))
            .unwrap(),
        GeminiKey::Missing
    ));
    reopened
        .write(
            Some(Zeroizing::new("fictional replacement key".into())),
            |value| reopened.persist_key(value),
        )
        .unwrap();
    assert_eq!(
        reopened
            .read(false, || panic!("replacement remains local"))
            .unwrap()
            .require()
            .unwrap()
            .as_str(),
        "fictional replacement key"
    );
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn local_gemini_new_key_and_invalid_password_never_read_the_previous_backend() {
    let path = std::env::temp_dir().join(format!("wb-gemini-new-key-{}", uuid::Uuid::new_v4()));
    let cache = GeminiCredential::with_local_store(path.join("credentials/gemini-v1.json"));
    assert!(cache
        .configure_local("too short", None, || panic!(
            "invalid password must not request Keychain"
        ))
        .is_err());
    cache
        .configure_local(
            "correct new test passphrase",
            Some("fictional fresh key"),
            || panic!("new key must not access Keychain"),
        )
        .unwrap();
    assert!(cache
        .configure_local("correct new test passphrase", None, || panic!(
            "an existing vault must not request Keychain"
        ))
        .is_err());
    assert_eq!(
        cache
            .read(false, || panic!("the fresh key is local"))
            .unwrap()
            .require()
            .unwrap()
            .as_str(),
        "fictional fresh key"
    );
    std::fs::write(path.join("credentials/gemini-v1.json"), b"corrupt").unwrap();
    assert!(cache
        .read(false, || panic!("corruption must not restore an older key"))
        .is_err());
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn explicit_local_import_reads_an_uncached_previous_key_only_once() {
    let path = std::env::temp_dir().join(format!(
        "wb-gemini-uncached-import-{}",
        uuid::Uuid::new_v4()
    ));
    let cache = GeminiCredential::with_local_store(path.join("credentials/gemini-v1.json"));
    let reads = AtomicUsize::new(0);
    cache
        .configure_local("test passphrase for migration", None, || {
            reads.fetch_add(1, Ordering::Relaxed);
            Ok(Some("fictional uncached imported key".into()))
        })
        .unwrap();
    assert_eq!(reads.load(Ordering::Relaxed), 1);
    assert_eq!(
        cache
            .read(false, || panic!("the imported key must stay local"))
            .unwrap()
            .require()
            .unwrap()
            .as_str(),
        "fictional uncached imported key"
    );
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn authorized_read_is_shared_with_clones() {
    let credential = GeminiCredential::default();
    let other_request = credential.clone();
    let first = credential
        .read(true, || Ok(test_key("stored test key")))
        .unwrap()
        .require()
        .unwrap();
    let next = other_request
        .read(false, || {
            panic!("A second request must reuse the authorized read")
        })
        .unwrap()
        .require()
        .unwrap();

    assert_eq!(first.as_str(), "stored test key");
    assert!(Arc::ptr_eq(&first, &next));

    let after_relaunch = GeminiCredential::default();
    assert!(matches!(
        after_relaunch
            .read(false, || Ok(CredentialRead::Missing))
            .unwrap(),
        GeminiKey::Missing
    ));
}

#[test]
fn concurrent_first_requests_share_one_read() {
    let credential = GeminiCredential::default();
    let load_count = AtomicUsize::new(0);
    let (entered, read_entered) = mpsc::channel();
    let (resume, continue_read) = mpsc::channel();

    thread::scope(|scope| {
        let cache = &credential;
        let calls = &load_count;
        let first = scope.spawn(move || {
            cache.read(false, || {
                calls.fetch_add(1, Ordering::Relaxed);
                entered.send(()).unwrap();
                continue_read.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(test_key("shared test key"))
            })
        });
        let next = scope.spawn(move || {
            read_entered.recv_timeout(Duration::from_secs(5)).unwrap();
            resume.send(()).unwrap();
            cache.read(false, || {
                calls.fetch_add(1, Ordering::Relaxed);
                Ok(test_key("unexpected second read"))
            })
        });

        let first = first.join().unwrap().unwrap().require().unwrap();
        let next = next.join().unwrap().unwrap().require().unwrap();
        assert_eq!(load_count.load(Ordering::Relaxed), 1);
        assert!(Arc::ptr_eq(&first, &next));
    });
}

#[test]
fn declined_and_missing_reads_can_be_retried() {
    let credential = GeminiCredential::default();

    assert_eq!(
        credential
            .read(true, || Err("test permission declined".into()))
            .err(),
        Some("test permission declined".into())
    );
    assert!(matches!(
        credential
            .read(false, || Ok(CredentialRead::Locked))
            .unwrap(),
        GeminiKey::Locked
    ));
    assert!(matches!(
        credential
            .read(false, || Ok(CredentialRead::Missing))
            .unwrap(),
        GeminiKey::Missing
    ));
    let key = credential
        .read(false, || Ok(test_key("later authorized test key")))
        .unwrap()
        .require()
        .unwrap();
    assert_eq!(key.as_str(), "later authorized test key");
}

#[test]
fn saving_replaces_and_deleting_clears_a_cached_key() {
    let credential = GeminiCredential::default();
    credential
        .read(false, || Ok(test_key("old test key")))
        .unwrap();
    credential
        .write(Some(Zeroizing::new("new test key".into())), |value| {
            assert_eq!(value, Some("new test key"));
            Ok(())
        })
        .unwrap();
    let key = credential
        .read(false, || panic!("The saved key is cached"))
        .unwrap()
        .require()
        .unwrap();
    assert_eq!(key.as_str(), "new test key");

    credential
        .write(None, |value| {
            assert_eq!(value, None);
            Ok(())
        })
        .unwrap();
    assert!(matches!(
        credential
            .read(false, || Ok(CredentialRead::Missing))
            .unwrap(),
        GeminiKey::Missing
    ));
}

#[test]
fn a_key_that_was_replaced_deleted_or_locked_is_not_sent_again() {
    let credential = GeminiCredential::default();
    assert!(!credential.holds("valid test key"));
    credential.read(false, || Ok(test_key("valid test key"))).unwrap();
    assert!(credential.holds("valid test key"));
    {
        // Settings is changing it at this moment.
        let _interaction = credential.0.interaction.write().unwrap();
        assert!(!credential.holds("valid test key"));
    }
    credential.write(Some(Zeroizing::new("another test key".into())), |_| Ok(())).unwrap();
    assert!(!credential.holds("valid test key") && credential.holds("another test key"));
    credential.write(None, |_| Ok(())).unwrap();
    assert!(!credential.holds("another test key"));

    let path = std::env::temp_dir().join(format!("wb-gemini-holds-{}", uuid::Uuid::new_v4()));
    let credential = GeminiCredential::with_local_store(path.join("credentials/gemini-v1.json"));
    credential.configure_local("correct new test passphrase", Some("fictional key"), || panic!("no Keychain")).unwrap();
    assert!(credential.holds("fictional key"));
    credential.0.local.as_ref().unwrap().lock().unwrap().lock();
    assert!(!credential.holds("fictional key"));
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn unsuccessful_changes_keep_the_last_authorized_key() {
    let credential = GeminiCredential::default();
    credential
        .read(false, || Ok(test_key("valid test key")))
        .unwrap();

    for value in [Some(Zeroizing::new("unsaved test key".into())), None] {
        assert_eq!(
            credential.write(value, |_| Err("test write refused".into())),
            Err("test write refused".into())
        );
        let key = credential
            .read(false, || {
                panic!("Failed persistence must preserve the cached key")
            })
            .unwrap()
            .require()
            .unwrap();
        assert_eq!(key.as_str(), "valid test key");
    }
}

#[test]
fn a_read_in_progress_does_not_restore_a_replaced_key() {
    let credential = GeminiCredential::default();
    let (entered, read_entered) = mpsc::channel();
    let (resume, continue_read) = mpsc::channel();

    thread::scope(|scope| {
        let cache = &credential;
        let read = scope.spawn(move || {
            cache.read(false, || {
                entered.send(()).unwrap();
                continue_read.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(test_key("previous test key"))
            })
        });
        let replace = scope.spawn(move || {
            read_entered.recv_timeout(Duration::from_secs(5)).unwrap();
            resume.send(()).unwrap();
            cache.write(Some(Zeroizing::new("replacement test key".into())), |_| {
                Ok(())
            })
        });

        assert_eq!(
            read.join().unwrap().unwrap().require().unwrap().as_str(),
            "previous test key"
        );
        replace.join().unwrap().unwrap();
    });
    let key = credential.read(false, || panic!("The replacement is cached"));
    assert_eq!(
        key.unwrap().require().unwrap().as_str(),
        "replacement test key"
    );
}

#[tokio::test]
async fn cancelling_a_waiter_preserves_an_authorized_read_in_progress() {
    let credential = GeminiCredential::default();
    let other_request = credential.clone();
    let (entered, read_entered) = tokio::sync::oneshot::channel();
    let (resume, continue_read) = mpsc::channel();
    let waiter = tokio::spawn(async move {
        tokio::task::spawn_blocking(move || {
            credential.read(true, || {
                entered.send(()).unwrap();
                continue_read.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(test_key("authorized test key"))
            })
        })
        .await
    });

    tokio::time::timeout(Duration::from_secs(5), read_entered)
        .await
        .unwrap()
        .unwrap();
    waiter.abort();
    assert!(matches!(waiter.await, Err(error) if error.is_cancelled()));
    let quiet = other_request.read(false, || {
        panic!("an explicit authorization is already running")
    });
    assert!(matches!(quiet.unwrap(), GeminiKey::Locked));
    resume.send(()).unwrap();
    let key = tokio::task::spawn_blocking(move || {
        other_request.read(true, || {
            panic!("An authorized read must outlive a cancelled waiter")
        })
    })
    .await
    .unwrap()
    .unwrap()
    .require()
    .unwrap();
    assert_eq!(key.as_str(), "authorized test key");
}
