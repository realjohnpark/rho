//! `<rho home>/daemon/routines.sqlite3`: the routines, and their runs.
//!
//! A request's key and the run it starts are saved in one transaction, so a
//! request asked again starts nothing, and one that was accepted starts
//! after a restart. The file is made with the first routine.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use rho_protocol::{
    RoutineCounts, RoutineDefinition, RoutineId, RoutineLastRun, RoutineProblem, RoutineRun,
    RoutineRunId, RoutineRunState, RoutineSummary, RoutineTerms, SessionId,
};
use rusqlite::{params, types::Type, Connection, OptionalExtension as _, Row, Transaction};

use super::{
    record::digest,
    runs::{Asker, HeldReason, ItemRef, Progress, StartRequest, Started, Urgency},
};
use crate::sqlite_support::{OwnerOnlySqlite, ParentDirectoryPrivacy};

const FILE: &str = "routines.sqlite3";

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE routine (
    id TEXT PRIMARY KEY,
    definition TEXT NOT NULL,
    is_on INTEGER NOT NULL DEFAULT 0,
    agreed TEXT,
    problem TEXT
);
CREATE TABLE run (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE,
    routine TEXT NOT NULL,
    item TEXT,
    content TEXT NOT NULL,
    urgency INTEGER NOT NULL,
    by_hand INTEGER NOT NULL,
    state TEXT NOT NULL,
    asked_at INTEGER NOT NULL,
    started_at INTEGER,
    ended_at INTEGER,
    session TEXT,
    error TEXT,
    saved INTEGER NOT NULL DEFAULT 0,
    stalled INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX run_routine ON run (routine, seq);
CREATE INDEX run_open ON run (state) WHERE state NOT IN ('done', 'failed');
CREATE TABLE start_key (
    routine TEXT NOT NULL,
    key TEXT NOT NULL,
    PRIMARY KEY (routine, key)
) WITHOUT ROWID;
";

const RUN_COLUMNS: &str = "id, routine, item, content, by_hand, state, asked_at, started_at, \
     ended_at, session, error, saved, stalled";

/// The states of a run whose session is, or will be, at work.
const AT_WORK: &str = "('starting', 'running', 'needs_you')";

#[derive(Debug, thiserror::Error)]
pub(crate) enum StoreError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("it is of a newer rho (version {0})")]
    Newer(i64),
    #[error("there is no routine {0}")]
    NoRoutine(RoutineId),
    /// A save that names a revision the routine is no longer at.
    #[error("{0}")]
    Conflict(&'static str),
}

/// A run's state as it is kept. Clients see a waiting one of a stopped
/// routine as held, and a starting one as running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StoredState {
    Waiting,
    /// A session is being opened for it, or has not taken its prompt yet.
    Starting,
    Running,
    NeedsYou,
    Done,
    Failed,
}

impl StoredState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::NeedsYou => "needs_you",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [
            Self::Waiting,
            Self::Starting,
            Self::Running,
            Self::NeedsYou,
            Self::Done,
            Self::Failed,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
    }

    fn ended(self) -> bool {
        match self {
            Self::Done | Self::Failed => true,
            Self::Waiting | Self::Starting | Self::Running | Self::NeedsYou => false,
        }
    }

    fn to_wire(self, stopped: bool) -> RoutineRunState {
        match self {
            Self::Waiting if stopped => RoutineRunState::Held,
            Self::Waiting => RoutineRunState::Waiting,
            Self::Starting | Self::Running => RoutineRunState::Running,
            Self::NeedsYou => RoutineRunState::NeedsYou,
            Self::Done => RoutineRunState::Done,
            Self::Failed => RoutineRunState::Failed,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StoredRoutine {
    pub(crate) id: RoutineId,
    pub(crate) definition: RoutineDefinition,
    pub(crate) on: bool,
    /// What a person agreed to last.
    pub(crate) agreed: Option<RoutineTerms>,
    pub(crate) problem: Option<RoutineProblem>,
}

impl StoredRoutine {
    pub(crate) fn revision(&self) -> String {
        digest(&self.definition)
    }

    /// Whether `terms` are those a person agreed to.
    pub(crate) fn agreed_to(&self, terms: &RoutineTerms) -> bool {
        self.agreed.as_ref() == Some(terms)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoredRun {
    pub(crate) id: RoutineRunId,
    pub(crate) routine: RoutineId,
    pub(crate) item: Option<ItemRef>,
    pub(crate) content: String,
    pub(crate) by_hand: bool,
    pub(crate) state: StoredState,
    pub(crate) asked_at: u64,
    pub(crate) started_at: Option<u64>,
    pub(crate) ended_at: Option<u64>,
    pub(crate) session: Option<SessionId>,
    pub(crate) error: Option<String>,
    pub(crate) progress: Progress,
}

impl StoredRun {
    /// It as clients see it, of a routine that is `stopped` by a problem.
    pub(crate) fn to_wire(&self, stopped: bool) -> RoutineRun {
        let mut run = RoutineRun::new(self.id.clone(), self.state.to_wire(stopped), self.asked_at);
        run.item = self.item.as_ref().map(|item| item.0.clone());
        run.by_hand = self.by_hand;
        run.started_at = self.started_at;
        run.ended_at = self.ended_at;
        run.session.clone_from(&self.session);
        run.error.clone_from(&self.error);
        run
    }
}

pub(crate) struct RoutineStore {
    path: PathBuf,
    /// `None` until the file is there.
    db: Mutex<Option<OwnerOnlySqlite>>,
}

impl RoutineStore {
    /// The store in the daemon's `state_dir`, which this neither reads nor
    /// makes.
    pub(crate) fn new(state_dir: &Path) -> Self {
        Self {
            path: state_dir.join(FILE),
            db: Mutex::new(None),
        }
    }

    /// Whether `state_dir` holds one, as it does once a routine was saved.
    pub(crate) fn is_in(state_dir: &Path) -> bool {
        state_dir.join(FILE).is_file()
    }

    fn open(path: &Path) -> Result<OwnerOnlySqlite, StoreError> {
        OwnerOnlySqlite::open(path, ParentDirectoryPrivacy::EnforcePrivate, migrate)
    }

    /// Runs `work` on the store, or answers `T::default()` while no routine
    /// was ever saved.
    fn on_existing<T: Default>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut db = self.db.lock().unwrap_or_else(PoisonError::into_inner);
        if db.is_none() && self.path.is_file() {
            *db = Some(Self::open(&self.path)?);
        }
        match &*db {
            Some(db) => db.with_immediate_transaction(work),
            None => Ok(T::default()),
        }
    }

    /// Runs `work` on routine `id`.
    fn on_routine<T>(
        &self,
        id: &RoutineId,
        work: impl FnOnce(&Transaction<'_>, StoredRoutine) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        self.on_existing(|db| find(db, id)?.map(|routine| work(db, routine)).transpose())?
            .ok_or_else(|| StoreError::NoRoutine(id.clone()))
    }

    /// Writes `definition` as routine `id`, which must be at `revision`, or
    /// not be when that is `None`. What a person agreed to stays what it
    /// was, so a changed one waits for them.
    pub(crate) fn save(
        &self,
        id: &RoutineId,
        definition: &RoutineDefinition,
        revision: Option<&str>,
    ) -> Result<(), StoreError> {
        {
            let mut db = self.db.lock().unwrap_or_else(PoisonError::into_inner);
            if db.is_none() {
                *db = Some(Self::open(&self.path)?);
            }
        }
        self.on_existing(|db| {
            match (find(db, id)?, revision) {
                (None, None) => {}
                (None, Some(_)) => return Err(StoreError::NoRoutine(id.clone())),
                (Some(_), None) => {
                    return Err(StoreError::Conflict("a routine of this id exists already"))
                }
                (Some(routine), Some(revision)) if routine.revision() == revision => {}
                (Some(_), Some(_)) => {
                    return Err(StoreError::Conflict(
                        "the routine changed meanwhile; read it again",
                    ))
                }
            }
            db.execute(
                "INSERT INTO routine (id, definition) VALUES (?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET definition = excluded.definition",
                params![id.as_str(), json(definition)],
            )?;
            Ok(())
        })
    }

    pub(crate) fn get(&self, id: &RoutineId) -> Result<StoredRoutine, StoreError> {
        self.on_routine(id, |_, routine| Ok(routine))
    }

    /// The routines that are on, or that something stops.
    pub(crate) fn to_check(&self) -> Result<Vec<StoredRoutine>, StoreError> {
        self.on_existing(|db| routines(db, "WHERE is_on OR problem IS NOT NULL"))
    }

    /// Records that a person agreed to `terms`, and turns the routine on if
    /// they `turn_on`. Whatever stopped it is settled.
    pub(crate) fn agree(
        &self,
        id: &RoutineId,
        terms: &RoutineTerms,
        turn_on: bool,
    ) -> Result<(), StoreError> {
        self.on_routine(id, |db, _| {
            db.execute(
                "UPDATE routine SET agreed = ?2, is_on = is_on OR ?3, problem = NULL WHERE id = ?1",
                params![id.as_str(), json(terms), turn_on],
            )?;
            Ok(())
        })
    }

    /// Turns the routine off. A run that waits is dropped; those at work go
    /// on.
    pub(crate) fn pause(&self, id: &RoutineId) -> Result<(), StoreError> {
        self.on_routine(id, |db, _| {
            db.execute(
                "UPDATE routine SET is_on = 0, problem = NULL WHERE id = ?1",
                [id.as_str()],
            )?;
            db.execute(
                "DELETE FROM run WHERE routine = ?1 AND state = 'waiting'",
                [id.as_str()],
            )?;
            Ok(())
        })
    }

    pub(crate) fn remove(&self, id: &RoutineId) -> Result<(), StoreError> {
        self.on_routine(id, |db, _| {
            for table in [
                "DELETE FROM routine WHERE id = ?1",
                "DELETE FROM run WHERE routine = ?1",
                "DELETE FROM start_key WHERE routine = ?1",
            ] {
                db.execute(table, [id.as_str()])?;
            }
            Ok(())
        })
    }

    /// Sets what stops the routine; one of the last's kind keeps when that
    /// began. Returns whether it changed.
    pub(crate) fn set_problem(
        &self,
        id: &RoutineId,
        mut problem: Option<RoutineProblem>,
    ) -> Result<bool, StoreError> {
        self.on_routine(id, |db, routine| {
            if let (Some(old), Some(new)) = (&routine.problem, &mut problem) {
                if old.kind == new.kind {
                    let quiet = new.needs_you_at.saturating_sub(new.since);
                    new.since = old.since;
                    *new = new.clone().after(quiet);
                }
            }
            let same = routine.problem == problem;
            if !same {
                db.execute(
                    "UPDATE routine SET problem = ?2 WHERE id = ?1",
                    params![id.as_str(), problem.as_ref().map(json)],
                )?;
            }
            Ok(!same)
        })
    }

    /// Saves that `request` starts a run, unless its key was used before or
    /// the routine does not take it.
    pub(crate) fn accept(
        &self,
        request: &StartRequest,
        by: Asker,
        now: u64,
    ) -> Result<Started, StoreError> {
        self.on_routine(&request.routine, |db, routine| {
            let id = request.routine.as_str();
            let used: bool = db.query_row(
                "SELECT EXISTS (SELECT 1 FROM start_key WHERE routine = ?1 AND key = ?2)",
                [id, &request.key],
                |row| row.get(0),
            )?;
            if used {
                return Ok(Started::AlreadyStarted);
            }
            if by == Asker::Trigger && !routine.on {
                return Ok(Started::Held(HeldReason::Off));
            }
            db.execute(
                "INSERT INTO start_key (routine, key) VALUES (?1, ?2)",
                [id, &request.key],
            )?;
            // One about nothing that waits already stands for this one too.
            let joined = request.item.is_none()
                && db.execute(
                    "UPDATE run SET
                         content = CASE WHEN ?2 = '' OR content = ?2 THEN content
                                        WHEN content = '' THEN ?2
                                        ELSE content || char(10, 10) || ?2 END,
                         urgency = max(urgency, ?3),
                         by_hand = by_hand OR ?4
                     WHERE routine = ?1 AND item IS NULL AND state = 'waiting'",
                    params![
                        id,
                        request.content,
                        urgency(request.urgency),
                        by == Asker::Person
                    ],
                )? > 0;
            if !joined {
                db.execute(
                    "INSERT INTO run
                         (id, routine, item, content, urgency, by_hand, state, asked_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'waiting', ?7)",
                    params![
                        uuid::Uuid::new_v4().hyphenated().to_string(),
                        id,
                        request.item.as_ref().map(|item| &item.0),
                        request.content,
                        urgency(request.urgency),
                        by == Asker::Person,
                        now
                    ],
                )?;
            }
            Ok(match routine.problem {
                Some(problem) => Started::Held(HeldReason::Problem(problem)),
                None => Started::Accepted,
            })
        })
    }

    /// Takes the next waiting run that may start and marks it starting.
    pub(crate) fn claim_next(&self, now: u64) -> Result<Option<StoredRun>, StoreError> {
        self.on_existing(|db| {
            let next = db
                .query_row(
                    &format!(
                        "SELECT {RUN_COLUMNS} FROM run
                         WHERE state = 'waiting'
                           AND routine IN (SELECT id FROM routine WHERE problem IS NULL)
                           AND (item IS NOT NULL OR NOT EXISTS (
                               SELECT 1 FROM run AS other
                               WHERE other.routine = run.routine AND other.item IS NULL
                                 AND other.state IN {AT_WORK}))
                         ORDER BY urgency DESC, seq LIMIT 1"
                    ),
                    [],
                    read_run,
                )
                .optional()?;
            let Some(mut run) = next else {
                return Ok(None);
            };
            db.execute(
                "UPDATE run SET state = 'starting', started_at = ?2 WHERE id = ?1",
                params![run.id.as_str(), now],
            )?;
            run.state = StoredState::Starting;
            run.started_at = Some(now);
            Ok(Some(run))
        })
    }

    /// Puts a run nothing of which ran back in line, its session forgotten;
    /// or drops it, when its routine was turned off meanwhile.
    pub(crate) fn release(&self, run: &RoutineRunId) -> Result<(), StoreError> {
        self.on_existing(|db| {
            db.execute(
                "DELETE FROM run
                 WHERE id = ?1 AND NOT by_hand
                   AND routine NOT IN (SELECT id FROM routine WHERE is_on)",
                [run.as_str()],
            )?;
            db.execute(
                "UPDATE run SET state = 'waiting', started_at = NULL, session = NULL
                 WHERE id = ?1",
                [run.as_str()],
            )?;
            Ok(())
        })
    }

    pub(crate) fn set_session(
        &self,
        run: &RoutineRunId,
        session: Option<&SessionId>,
    ) -> Result<(), StoreError> {
        self.on_existing(|db| {
            db.execute(
                "UPDATE run SET session = ?2 WHERE id = ?1",
                params![run.as_str(), session.map(SessionId::as_str)],
            )?;
            Ok(())
        })
    }

    pub(crate) fn set_state(
        &self,
        run: &RoutineRunId,
        state: StoredState,
        error: Option<&str>,
        now: u64,
    ) -> Result<(), StoreError> {
        self.on_existing(|db| {
            db.execute(
                "UPDATE run SET state = ?2, error = ?3, ended_at = ?4 WHERE id = ?1",
                params![
                    run.as_str(),
                    state.as_str(),
                    error,
                    state.ended().then_some(now)
                ],
            )?;
            Ok(())
        })
    }

    pub(crate) fn set_progress(
        &self,
        run: &RoutineRunId,
        progress: Progress,
    ) -> Result<(), StoreError> {
        self.on_existing(|db| {
            db.execute(
                "UPDATE run SET saved = ?2, stalled = ?3 WHERE id = ?1",
                params![run.as_str(), progress.saved, progress.stalled],
            )?;
            Ok(())
        })
    }

    /// The runs whose session is, or will be, at work, oldest first.
    pub(crate) fn at_work(&self) -> Result<Vec<StoredRun>, StoreError> {
        self.on_existing(|db| {
            let sql =
                format!("SELECT {RUN_COLUMNS} FROM run WHERE state IN {AT_WORK} ORDER BY seq");
            let mut runs = db.prepare(&sql)?;
            let runs = runs.query_map([], read_run)?;
            Ok(runs.collect::<Result<_, _>>()?)
        })
    }

    /// The routine's newest `limit` runs, newest first.
    pub(crate) fn runs(&self, id: &RoutineId, limit: usize) -> Result<Vec<StoredRun>, StoreError> {
        self.on_existing(|db| {
            let sql = format!(
                "SELECT {RUN_COLUMNS} FROM run WHERE routine = ?1 ORDER BY seq DESC LIMIT ?2"
            );
            let mut runs = db.prepare(&sql)?;
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let runs = runs.query_map(params![id.as_str(), limit], read_run)?;
            Ok(runs.collect::<Result<_, _>>()?)
        })
    }

    /// The newest run of the routine that a person asked for.
    pub(crate) fn newest_asked(&self, id: &RoutineId) -> Result<Option<StoredRun>, StoreError> {
        self.on_existing(|db| {
            Ok(db
                .query_row(
                    &format!(
                        "SELECT {RUN_COLUMNS} FROM run WHERE routine = ?1 AND by_hand
                         ORDER BY seq DESC LIMIT 1"
                    ),
                    [id.as_str()],
                    read_run,
                )
                .optional()?)
        })
    }

    pub(crate) fn summary(&self, id: &RoutineId) -> Result<RoutineSummary, StoreError> {
        self.on_routine(id, summarize)
    }

    /// Every routine, by id.
    pub(crate) fn summaries(&self) -> Result<Vec<RoutineSummary>, StoreError> {
        self.on_existing(|db| {
            routines(db, "")?
                .into_iter()
                .map(|routine| summarize(db, routine))
                .collect()
        })
    }
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    // A run's session is saved before its prompt is sent. A commit a power
    // failure undid would start that run twice.
    connection.pragma_update(None, "synchronous", "FULL")?;
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > SCHEMA_VERSION {
        return Err(StoreError::Newer(version));
    }
    if version < 1 {
        transaction.execute_batch(SCHEMA)?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    transaction.commit()?;
    Ok(())
}

fn urgency(urgency: Urgency) -> i64 {
    match urgency {
        Urgency::Normal => 0,
        Urgency::High => 1,
    }
}

fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).expect("a routine holds only JSON data")
}

fn from_json<T: serde::de::DeserializeOwned>(
    row: &Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<T>> {
    let text: Option<String> = row.get(column)?;
    text.map(|text| serde_json::from_str(&text))
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(column, Type::Text, Box::new(error))
        })
}

fn read_routine(row: &Row<'_>) -> rusqlite::Result<StoredRoutine> {
    Ok(StoredRoutine {
        id: RoutineId::new(row.get::<_, String>(0)?),
        definition: from_json(row, 1)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?,
        on: row.get(2)?,
        agreed: from_json(row, 3)?,
        problem: from_json(row, 4)?,
    })
}

fn find(db: &Transaction<'_>, id: &RoutineId) -> rusqlite::Result<Option<StoredRoutine>> {
    db.query_row(
        "SELECT id, definition, is_on, agreed, problem FROM routine WHERE id = ?1",
        [id.as_str()],
        read_routine,
    )
    .optional()
}

fn routines(db: &Transaction<'_>, which: &str) -> Result<Vec<StoredRoutine>, StoreError> {
    let sql =
        format!("SELECT id, definition, is_on, agreed, problem FROM routine {which} ORDER BY id");
    let mut routines = db.prepare(&sql)?;
    let routines = routines.query_map([], read_routine)?;
    Ok(routines.collect::<Result<_, _>>()?)
}

fn read_run(row: &Row<'_>) -> rusqlite::Result<StoredRun> {
    let state: String = row.get(5)?;
    let state = StoredState::parse(&state).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            5,
            Type::Text,
            format!("unknown run state {state:?}").into(),
        )
    })?;
    Ok(StoredRun {
        id: RoutineRunId::new(row.get::<_, String>(0)?),
        routine: RoutineId::new(row.get::<_, String>(1)?),
        item: row.get::<_, Option<String>>(2)?.map(ItemRef),
        content: row.get(3)?,
        by_hand: row.get(4)?,
        state,
        asked_at: row.get(6)?,
        started_at: row.get(7)?,
        ended_at: row.get(8)?,
        session: row.get::<_, Option<String>>(9)?.map(SessionId::new),
        error: row.get(10)?,
        progress: Progress {
            saved: row.get(11)?,
            stalled: row.get(12)?,
        },
    })
}

fn summarize(db: &Transaction<'_>, routine: StoredRoutine) -> Result<RoutineSummary, StoreError> {
    let id = routine.id.as_str();
    let counts = db.query_row(
        "SELECT count(*) FILTER (WHERE state = 'needs_you'),
                count(*) FILTER (WHERE state IN ('starting', 'running')),
                count(*) FILTER (WHERE state = 'waiting'),
                count(*)
         FROM run WHERE routine = ?1",
        [id],
        |row| {
            Ok(RoutineCounts::new(
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        },
    )?;
    let last = db
        .query_row(
            &format!(
                "SELECT {RUN_COLUMNS} FROM run
                 WHERE routine = ?1 AND state != 'waiting' ORDER BY seq DESC LIMIT 1"
            ),
            [id],
            read_run,
        )
        .optional()?;
    let stopped = routine.problem.is_some();
    let mut summary = RoutineSummary::new(
        routine.id,
        routine.definition.title,
        routine.definition.folder,
    );
    summary.on = routine.on;
    summary.problem = routine.problem;
    summary.counts = counts;
    summary.last_run = last.map(|run| {
        let at = run.ended_at.or(run.started_at).unwrap_or(run.asked_at);
        RoutineLastRun::new(run.state.to_wire(stopped), at)
    });
    Ok(summary)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
