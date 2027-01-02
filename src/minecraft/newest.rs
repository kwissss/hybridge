use std::sync::{Arc, Mutex};

// The newest value that the core does not know yet. Only the newest one counts, so nothing waits
// for the core. The lock is one of its own, because the systems that set a value hold azalea's
// world, which the handler takes under the lock of its session.
pub(super) struct Newest<T>(Arc<Mutex<Option<T>>>);

// A derive would ask for `T: Default` and `T: Clone`.
impl<T> Default for Newest<T> {
    fn default() -> Self {
        Self(Arc::default())
    }
}

impl<T> Clone for Newest<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Newest<T> {
    pub(super) fn set(&self, value: T) {
        *self
            .0
            .lock()
            .expect("nothing panics while it holds the lock") = Some(value);
    }

    pub(super) fn take(&self) -> Option<T> {
        self.0
            .lock()
            .expect("nothing panics while it holds the lock")
            .take()
    }
}
