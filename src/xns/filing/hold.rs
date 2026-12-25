//! Folders held while they are changed.  A folder's attributes file is
//! read, changed and written back whole, and a new file's version and host
//! name come from what is in the folder: two at it at once would lose each
//! other's work.  Workstations, the Executive and the manager all come
//! through here, each with a tree of its own, so what is held is known for
//! the whole process, by the folder's real path.
//!
//! Rule: whatever reads a folder and then changes it by what it read holds
//! it all through.  Whoever holds a folder takes no other after it but ones
//! under it; two that need not be so (a move's) are taken in one call.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};

static HELD: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static FREED: Condvar = Condvar::new();

thread_local! {
    /// What this thread holds: it may take that again.
    static MINE: RefCell<BTreeSet<PathBuf>> = const { RefCell::new(BTreeSet::new()) };
}

/// Folders held by this thread until this is dropped.
#[must_use = "the folders are free again once this is dropped"]
pub struct Held {
    /// Those not held by the thread before.
    taken: BTreeSet<PathBuf>,
    /// The thread that took them gives them back.
    _here: PhantomData<*const ()>,
}

/// Hold `dirs`, once nobody else has any of them.
pub fn hold<P: AsRef<Path>>(dirs: impl IntoIterator<Item = P>) -> Held {
    let mut taken: BTreeSet<PathBuf> = dirs.into_iter().map(|d| d.as_ref().canonicalize().unwrap_or_else(|_| d.as_ref().to_path_buf())).collect();
    MINE.with_borrow(|mine| taken.retain(|d| !mine.contains(d)));
    if !taken.is_empty() {
        let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let mut held = FREED.wait_while(held, |held| taken.iter().any(|d| held.contains(d))).unwrap_or_else(PoisonError::into_inner);
        held.extend(taken.iter().cloned());
        MINE.with_borrow_mut(|mine| mine.extend(taken.iter().cloned()));
    }
    Held { taken, _here: PhantomData }
}

impl Drop for Held {
    fn drop(&mut self) {
        if self.taken.is_empty() {
            return;
        }
        MINE.with_borrow_mut(|mine| mine.retain(|d| !self.taken.contains(d)));
        HELD.lock().unwrap_or_else(PoisonError::into_inner).retain(|d| !self.taken.contains(d));
        FREED.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn a_folder_is_held_by_one_thread_at_a_time_and_again_by_the_same() {
        let dirs = ["one", "two"].map(|d| std::env::temp_dir().join(format!("drongo-hold-{}-{d}", std::process::id())));
        let [one, two] = &dirs;
        let inside = AtomicU32::new(0);
        std::thread::scope(|scope| {
            for n in 0..4 {
                let inside = &inside;
                scope.spawn(move || {
                    for _ in 0..200 {
                        // Both ways round: taken in one call, no deadlock.
                        let _both = hold(if n % 2 == 0 { [one, two] } else { [two, one] });
                        let again = hold([one]);
                        drop(again);
                        assert_eq!(inside.fetch_add(1, Ordering::SeqCst), 0);
                        inside.fetch_sub(1, Ordering::SeqCst);
                    }
                });
            }
        });
        assert!(MINE.with_borrow(BTreeSet::is_empty));
    }
}
