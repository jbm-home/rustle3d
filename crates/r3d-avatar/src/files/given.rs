//! Given by the page.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

static GIVEN: Mutex<Option<HashMap<String, &'static [u8]>>> = Mutex::new(None);

/// Give the file `name` of `assets/avatars` (`skins/eye.jpg`), kept as long
/// as the page; given again, the first one stays.
pub fn give(name: &str, bytes: Vec<u8>) {
    GIVEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .entry(name.to_owned())
        .or_insert_with(|| Vec::leak(bytes));
}

/// The file `name`, if it was given.
pub(crate) fn get(name: &str) -> Option<&'static [u8]> {
    let given = GIVEN.lock().unwrap_or_else(PoisonError::into_inner);
    given.as_ref()?.get(name).copied()
}
