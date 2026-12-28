//! How many each may have of something at once.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One of those that somebody may have. Once it is dropped another can have it.
pub(super) type Place = Arc<()>;

/// Who has how many places.
#[derive(Debug)]
pub(super) struct Tally<K> {
    most: usize,
    places: Mutex<HashMap<K, Place>>,
}

impl<K: Eq + Hash> Tally<K> {
    /// Nobody can have more than `most`.
    pub fn new(most: usize) -> Self {
        Self {
            most,
            places: Mutex::default(),
        }
    }

    /// One more for them, if they may have it.
    pub fn take(&self, whose: K) -> Option<Place> {
        let mut places = locked(&self.places);
        places.retain(|_, place| Arc::strong_count(place) > 1);
        let place = places.entry(whose).or_default();
        // One of them is the list's own.
        (Arc::strong_count(place) <= self.most).then(|| Arc::clone(place))
    }
}

pub(super) fn locked<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing that holds one can leave it half done.
    it.lock().unwrap_or_else(PoisonError::into_inner)
}
