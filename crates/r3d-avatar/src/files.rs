//! The avatars' files (`assets/avatars`), by their path there: built into
//! the program, or on the web given by the page, which fetches only the
//! ones it shows (spec 91).

use std::sync::{Mutex, OnceLock, PoisonError};

#[cfg(not(target_arch = "wasm32"))]
mod builtin;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use builtin::get;

#[cfg(target_arch = "wasm32")]
mod given;
#[cfg(target_arch = "wasm32")]
pub(crate) use given::get;
#[cfg(target_arch = "wasm32")]
pub use given::give;

/// Something made from a file, once. A failure is not kept: the file may
/// still be on its way.
#[derive(Debug)]
pub(crate) struct Kept<T> {
    made: OnceLock<T>,
    making: Mutex<()>,
}

impl<T> Kept<T> {
    pub(crate) const fn new() -> Self {
        Self {
            made: OnceLock::new(),
            making: Mutex::new(()),
        }
    }

    /// What was made, or what `make` makes now. Others wait meanwhile
    /// rather than make it too.
    pub(crate) fn get_or<E>(&self, make: impl FnOnce() -> Result<T, E>) -> Result<&T, E> {
        if let Some(made) = self.made.get() {
            return Ok(made);
        }
        let _making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = self.made.get() {
            return Ok(made);
        }
        let made = make()?;
        Ok(self.made.get_or_init(|| made))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_tried_again_and_a_success_kept() {
        let kept = Kept::new();
        assert_eq!(kept.get_or(|| Err::<u8, _>("missing")), Err("missing"));
        assert_eq!(kept.get_or(|| Ok::<_, &str>(1)), Ok(&1));
        assert_eq!(kept.get_or(|| Ok::<_, &str>(2)), Ok(&1));
    }
}
