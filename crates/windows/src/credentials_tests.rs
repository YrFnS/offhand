//! Keys in Credential Manager, under a place no service has.

use crate::credentials::KeyStore;

/// The place of one test, whose key goes with it.
struct Place(String);

impl Drop for Place {
    fn drop(&mut self) {
        _ = KeyStore::default().remove(&self.0);
    }
}

#[test]
fn a_key_is_kept_replaced_and_removed() {
    let place = Place(format!("offhand-test-{}.invalid", std::process::id()));
    let mut store = KeyStore::default();
    assert_eq!(store.key(&place.0), Ok(None));
    assert_eq!(store.remove(&place.0), Ok(false));
    store.store(&place.0, "sk-made-up-1").unwrap();
    store.store(&place.0, "sk-made-up-2").unwrap();
    assert_eq!(store.key(&place.0), Ok(Some("sk-made-up-2".to_owned())));
    assert!(store.store(&place.0, &"k".repeat(3000)).is_err());
    assert_eq!(store.remove(&place.0), Ok(true));
    assert_eq!(store.key(&place.0), Ok(None));
}
