//! Bench only, never for main: where each `rho/session/list_detailed` spends
//! its time. With `RHO_BENCH_LIST_TIMING` naming a file, each answered list
//! appends a JSON line to it, times in microseconds. Only the list's own
//! thread counts, so a reconcile in the background stays out.

use std::{
    cell::RefCell,
    collections::BTreeMap,
    io::Write,
    panic::Location,
    path::Path,
    sync::{LockResult, MutexGuard, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Default)]
struct Counts {
    header_reads: u64,
    header_us: u64,
    parses: u64,
    parse_us: u64,
    parse_bytes: u64,
    write_us: u64,
    /// By the line that took the lock.
    waits: BTreeMap<String, u64>,
}

thread_local! {
    static LIST: RefCell<Option<Counts>> = const { RefCell::new(None) };
}

fn count(add: impl FnOnce(&mut Counts)) {
    LIST.with(|list| {
        if let Some(counts) = &mut *list.borrow_mut() {
            add(counts);
        }
    });
}

fn micros(since: Instant) -> u64 {
    since.elapsed().as_micros() as u64
}

pub(crate) struct Timed(Instant, fn(&mut Counts, u64));

impl Drop for Timed {
    fn drop(&mut self) {
        let spent = micros(self.0);
        count(|counts| self.1(counts, spent));
    }
}

pub(crate) fn header_read() -> Timed {
    Timed(Instant::now(), |counts, spent| {
        counts.header_reads += 1;
        counts.header_us += spent;
    })
}

pub(crate) fn parse(transcript: &Path) -> Timed {
    count(|counts| {
        counts.parse_bytes += std::fs::metadata(transcript).map_or(0, |file| file.len());
    });
    Timed(Instant::now(), |counts, spent| {
        counts.parses += 1;
        counts.parse_us += spent;
    })
}

pub(crate) fn write_rows() -> Timed {
    Timed(Instant::now(), |counts, spent| counts.write_us += spent)
}

/// [`std::sync::Mutex`], timing how long a list waits for it.
pub(crate) struct Mutex<T>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }

    #[track_caller]
    pub(crate) fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        let asked = Instant::now();
        let guard = self.0.lock();
        let (waited, caller) = (micros(asked), Location::caller());
        count(|counts| {
            let file = caller.file().rsplit(['/', '\\']).next().unwrap_or_default();
            *counts
                .waits
                .entry(format!("{file}:{}", caller.line()))
                .or_default() += waited;
        });
        guard
    }
}

pub(crate) struct Store {
    queue_us: u64,
    store_us: u64,
    counts: Counts,
}

/// Runs a list's blocking work, `queued` being when it was handed over.
pub(crate) fn store<T>(queued: Instant, work: impl FnOnce() -> T) -> (T, Store) {
    let queue_us = micros(queued);
    let started = Instant::now();
    LIST.with(|list| *list.borrow_mut() = Some(Counts::default()));
    let done = work();
    let counts = LIST
        .with(|list| list.borrow_mut().take())
        .unwrap_or_default();
    let store = Store {
        queue_us,
        store_us: micros(started),
        counts,
    };
    (done, store)
}

pub(crate) fn answered(asked: Instant, store: Store, one_workspace: bool, sessions: usize) {
    static FILE: OnceLock<Option<std::sync::Mutex<std::fs::File>>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        let path = std::env::var_os("RHO_BENCH_LIST_TIMING")?;
        let mut options = std::fs::OpenOptions::new();
        let file = options.create(true).append(true).open(path);
        Some(std::sync::Mutex::new(file.expect("open the timing file")))
    });
    let Some(file) = file else { return };
    let Store {
        queue_us,
        store_us,
        counts,
    } = store;
    let wait_us: u64 = counts.waits.values().sum();
    let named = counts.header_us + counts.parse_us + counts.write_us + wait_us;
    let line = serde_json::json!({
        "at": SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |at| at.as_secs_f64()),
        "one_workspace": one_workspace,
        "sessions": sessions,
        "total_us": micros(asked),
        "queue_us": queue_us,
        "store_us": store_us,
        "header_reads": counts.header_reads,
        "header_us": counts.header_us,
        "parses": counts.parses,
        "parse_us": counts.parse_us,
        "parse_bytes": counts.parse_bytes,
        "wait_us": wait_us,
        "waits": counts.waits,
        "write_us": counts.write_us,
        "other_us": store_us.saturating_sub(named),
    });
    let mut file = file.lock().expect("timing file poisoned");
    let _ = file.write_all(format!("{line}\n").as_bytes());
}
