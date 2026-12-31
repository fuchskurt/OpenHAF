//! Single-writer state channels between tasks.

use core::array;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    watch::{self, Watch},
};

/// Maximum number of readers.
const READERS: usize = 2;

/// Storage of a state, shared by both executors.
type Place<T> = Watch<CriticalSectionRawMutex, T, READERS>;

/// State with one writer and several readers.
#[derive(Debug)]
pub struct State<T: Clone>(Place<T>);

impl<T: Clone> State<T> {
    /// Create a state without a value.
    #[must_use = "the place is only made"]
    pub(crate) const fn new() -> Self { Self(Watch::new()) }

    /// Split into the writer and `COUNT` readers, checked at compile time.
    #[must_use = "without its ends nobody can use the state"]
    #[expect(clippy::needless_pass_by_ref_mut, reason = "the writer is given once")]
    pub(crate) fn split<const COUNT: usize>(&'static mut self) -> Option<(Writer<T>, [Reader<T>; COUNT])> {
        const { assert!(COUNT <= READERS, "a place for each reader") }
        let place = &self.0;
        let readers = array::try_from_fn(|_| Some(Reader { changes: place.receiver()?, place }))?;
        Some((Writer(place), readers))
    }
}

/// Write handle, not clonable.
#[derive(Debug)]
pub struct Writer<T: Clone + 'static>(&'static Place<T>);

impl<T: Clone + PartialEq> Writer<T> {
    /// Publish `value` if it differs from the current one.
    #[inline]
    pub fn set(&self, value: T) {
        let next = Some(value);
        self.0.sender().send_if_modified(|current| {
            let is_other = *current != next;
            if is_other {
                current.clone_from(&next);
            }
            is_other
        });
    }
}

/// Read handle for the latest value.
#[derive(Debug)]
pub struct Reader<T: Clone + 'static> {
    /// Change receiver.
    changes: watch::Receiver<'static, CriticalSectionRawMutex, T, READERS>,
    /// Storage of the state.
    place:   &'static Place<T>,
}

impl<T: Clone + Send> Reader<T> {
    /// Wait for the next change.
    pub(crate) async fn changed(&mut self) -> T { self.changes.changed().await }

    /// Get the value if it has changed since the last look.
    #[must_use = "the value counts as seen"]
    pub(crate) fn fresh(&mut self) -> Option<T> { self.changes.try_changed() }

    /// Get the value without marking it as seen, `None` before the first.
    #[expect(clippy::missing_inline_in_public_items, reason = "inlining makes the firmware larger")]
    #[must_use = "the value is only read"]
    pub fn get(&self) -> Option<T> { self.place.try_get() }

    /// Get the value, or the default before the first one.
    #[expect(clippy::missing_inline_in_public_items, reason = "inlining makes the firmware larger")]
    #[must_use = "the value is only read"]
    pub fn latest(&self) -> T
    where
        T: Default,
    {
        self.get().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::{Reader, State, Writer};
    use alloc::boxed::Box;
    use core::{
        pin::pin,
        task::{Context, Poll, Waker},
    };

    /// Poll `future` once.
    fn now<T>(future: impl Future<Output = T>) -> Poll<T> { pin!(future).poll(&mut Context::from_waker(Waker::noop())) }

    /// Run `test` with a writer and two readers.
    fn with_ends(test: fn(&Writer<u8>, [Reader<u8>; 2])) {
        let place: &'static mut State<u8> = Box::leak(Box::new(State::new()));
        let ends = place.split();
        assert!(ends.is_some(), "there is a place for each");
        if let Some((writer, readers)) = ends {
            test(&writer, readers);
        }
    }

    #[test]
    fn readers_see_the_latest_value() {
        with_ends(|writer, [first, second]| {
            assert_eq!((first.get(), first.latest()), (None, 0), "none yet");
            writer.set(5);
            writer.set(7);
            assert_eq!((first.get(), second.latest()), (Some(7), 7), "both of them");
            assert_eq!(first.get(), Some(7), "for as long as it holds");
        });
    }

    #[test]
    fn a_change_is_delivered_once_to_each() {
        with_ends(|writer, [mut first, mut second]| {
            assert_eq!(now(first.changed()), Poll::Pending, "nothing yet");
            writer.set(5);
            assert_eq!(first.get(), Some(5), "a look");
            assert_eq!(now(first.changed()), Poll::Ready(5), "is not a wait");
            assert_eq!(now(first.changed()), Poll::Pending, "which has it once");
            assert_eq!(now(second.changed()), Poll::Ready(5), "the other has it, too");
            writer.set(5);
            assert_eq!(now(first.changed()), Poll::Pending, "the same value is no change");
            writer.set(6);
            assert_eq!((first.fresh(), first.fresh()), (Some(6), None), "a look without a wait");
        });
    }
}
