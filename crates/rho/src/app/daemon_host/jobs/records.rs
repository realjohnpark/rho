//! The records of the registry's jobs, each shared with the lists read of
//! them, so that taking a list copies no record under the registry's lock.

use std::{collections::BTreeMap, sync::Arc};

use super::{JobId, JobRecord};

/// Every job's record by its id.
//
// `make_mut` copies a record that a list still holds, so ask for the ones to
// change and no others: copying all of them is what holds the lock for long.
#[derive(Default)]
pub(super) struct Records(BTreeMap<JobId, Arc<JobRecord>>);

impl Records {
    pub(super) fn get(&self, id: &JobId) -> Option<&JobRecord> {
        self.0.get(id).map(Arc::as_ref)
    }

    /// Job `id`'s record, to change. Lists already read keep it as it was.
    pub(super) fn get_mut(&mut self, id: &JobId) -> Option<&mut JobRecord> {
        self.0.get_mut(id).map(Arc::make_mut)
    }

    /// The records `wanted` picks, to change, as [`Self::get_mut`] does.
    pub(super) fn matching_mut(
        &mut self,
        wanted: impl Fn(&JobRecord) -> bool,
    ) -> impl Iterator<Item = &mut JobRecord> {
        let wanted = self.0.values_mut().filter(move |record| wanted(record));
        wanted.map(Arc::make_mut)
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &JobRecord> {
        self.0.values().map(Arc::as_ref)
    }

    /// Every record as it is now, to read once the lock is let go.
    pub(super) fn shared(&self) -> Vec<Arc<JobRecord>> {
        self.0.values().cloned().collect()
    }

    pub(super) fn contains_key(&self, id: &JobId) -> bool {
        self.0.contains_key(id)
    }

    pub(super) fn insert(&mut self, record: JobRecord) {
        self.0.insert(record.id.clone(), Arc::new(record));
    }

    pub(super) fn remove(&mut self, id: &JobId) -> Option<JobRecord> {
        self.0.remove(id).map(Arc::unwrap_or_clone)
    }
}

impl FromIterator<JobRecord> for Records {
    fn from_iter<T: IntoIterator<Item = JobRecord>>(records: T) -> Self {
        let mut all = Self::default();
        records.into_iter().for_each(|record| all.insert(record));
        all
    }
}
