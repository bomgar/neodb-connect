//! Exercises the real platform keychain the way the app does (blocking calls on a
//! `spawn_blocking` thread inside the Tokio runtime). Ignored by default because it
//! needs an unlocked keychain / Secret Service; run with
//! `cargo test -p querymoon-db --test keychain -- --ignored`.

use querymoon_db::secrets::{KeyringSecrets, SecretStore};

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a real, unlocked keychain"]
async fn real_keychain_round_trip() {
    let result = tokio::task::spawn_blocking(|| {
        let secrets = KeyringSecrets::platform()?;
        let account = "querymoon-selftest";
        secrets.set(account, "selftest-secret")?;
        let read = secrets.get(account)?;
        secrets.delete(account)?;
        let after = secrets.get(account)?;
        Ok::<_, String>((read, after))
    })
    .await
    .unwrap();
    let (read, after) = result.expect("keychain round trip");
    assert_eq!(read.as_deref(), Some("selftest-secret"));
    assert_eq!(after, None);
}
