//! SQLite is owned by this unpublished host. No SQL dependency enters Channelkit.
use crate::{Error, Result};
use channelkit::{Event, MessageRef, Provider};
use channelkit_hitl::{Checkpoint, Snapshot};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

pub const MAX_RECORD_BYTES: usize = 64 * 1024;
#[derive(Clone, Copy)]
pub struct Limits {
    pub events: usize,
    pub runs: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            events: 1024,
            runs: 128,
        }
    }
}
struct Inner {
    connection: Mutex<Connection>,
    _owner: File,
    limits: Limits,
}
#[derive(Clone)]
pub struct Database(Arc<Inner>);
#[derive(Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub phase: String,
    pub blocked: bool,
    pub error: Option<String>,
    pub snapshot: Snapshot,
}
pub struct Pending {
    pub id: i64,
    pub provider: Provider,
    pub installation: String,
    pub event: Event,
    pub accepted_at: u64,
}
impl Database {
    /// The directory must be private and trusted; one host process owns this database.
    pub fn open(directory: &Path, limits: Limits) -> Result<Self> {
        if limits.events == 0 || limits.runs == 0 || limits.events > 4096 || limits.runs > 128 {
            return Err(Error::Invalid);
        }
        std::fs::create_dir_all(directory)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let owner = options.open(directory.join("owner.lock"))?;
        owner.try_lock().map_err(|_| Error::Owned)?;
        let path = directory.join("host.sqlite");
        let file = options.open(&path)?;
        drop(file);
        let connection = Connection::open(path)?;
        connection.busy_timeout(Duration::ZERO)?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != 1 {
            let tables:i64=connection.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",[],|r|r.get(0))?;
            if version != 0 || tables != 0 {
                return Err(Error::Schema);
            }
            let tx = connection.unchecked_transaction()?;
            tx.execute_batch(include_str!("schema.sql"))?;
            tx.commit()?;
        }
        connection.execute_batch(
            "PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; PRAGMA max_page_count=16384;",
        )?;
        let db = Self(Arc::new(Inner {
            connection: Mutex::new(connection),
            _owner: owner,
            limits,
        }));
        db.connection()?.execute("UPDATE runs SET blocked=1,error='send outcome requires reconciliation' WHERE phase IN ('SendingApproval','SendingReply')",[])?;
        Ok(db)
    }
    fn connection(&self) -> Result<MutexGuard<'_, Connection>> {
        self.0.connection.lock().map_err(|_| Error::StorageLock)
    }
    /// All normalized events in one HTTP delivery commit atomically before acknowledgement.
    pub fn enqueue(
        &self,
        provider: Provider,
        installation: &str,
        events: &[Event],
        now: u64,
    ) -> Result<usize> {
        if events.len() > 64 {
            return Err(Error::Capacity);
        }
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        let mut count: i64 = tx.query_row("SELECT count(*) FROM inbox", [], |r| r.get(0))?;
        let mut inserted = 0;
        for event in events {
            let payload = serde_json::to_string(event)?;
            if payload.len() > MAX_RECORD_BYTES {
                return Err(Error::Capacity);
            }
            let dedup = digest(&(provider, installation, &event.id))?;
            let existing: Option<String> = tx
                .query_row("SELECT payload FROM inbox WHERE dedup=?1", [&dedup], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(existing) = existing {
                if existing != payload {
                    return Err(Error::Conflict);
                }
                continue;
            }
            if count >= self.0.limits.events as i64 {
                return Err(Error::Capacity);
            }
            tx.execute("INSERT INTO inbox(dedup,provider,installation,payload,accepted_at) VALUES(?1,?2,?3,?4,?5)",params![dedup,provider.as_str(),installation,payload,sql_time(now)?])?;
            count += 1;
            inserted += 1;
        }
        tx.commit()?;
        Ok(inserted)
    }
    pub fn pending(&self) -> Result<Vec<Pending>> {
        let connection = self.connection()?;
        let mut query=connection.prepare("SELECT id,provider,installation,payload,accepted_at FROM inbox WHERE status='pending' ORDER BY id LIMIT 32")?;
        let rows = query.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?;
        let mut output = vec![];
        for row in rows {
            let (id, provider, installation, payload, accepted_at) = row?;
            output.push(Pending {
                id,
                provider: provider.parse()?,
                installation,
                accepted_at: u64::try_from(accepted_at).map_err(|_| Error::Invalid)?,
                event: serde_json::from_str(&payload)?,
            });
        }
        Ok(output)
    }
    pub fn counts(&self) -> Result<std::collections::BTreeMap<String, i64>> {
        let connection = self.connection()?;
        let mut query = connection.prepare("SELECT status,count(*) FROM inbox GROUP BY status")?;
        Ok(query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?)
    }
    pub fn finish_event(&self, id: i64, status: &str) -> Result<()> {
        if !matches!(status, "processed" | "ignored" | "blocked" | "failed") {
            return Err(Error::Invalid);
        }
        self.connection()?.execute(
            "UPDATE inbox SET status=?2 WHERE id=?1",
            params![id, status],
        )?;
        Ok(())
    }
    pub fn checkpoint(&self, id: impl Into<String>) -> SqlCheckpoint {
        SqlCheckpoint {
            db: self.clone(),
            id: id.into(),
        }
    }
    pub fn workflow_id(reference: &MessageRef) -> Result<String> {
        digest(reference)
    }
    pub fn approval_run(
        &self,
        provider: Provider,
        installation: &str,
        approval: &str,
    ) -> Result<Option<String>> {
        Ok(self
            .connection()?
            .query_row(
                "SELECT id FROM runs WHERE provider=?1 AND installation=?2 AND approval_id=?3",
                params![provider.as_str(), installation, approval],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn ready(&self, now: u64) -> Result<Vec<String>> {
        let connection = self.connection()?;
        let mut query=connection.prepare("SELECT id FROM runs WHERE blocked=0 AND (phase IN ('Drafting','Ready','Approved','Denied') OR (phase='Waiting' AND expires_at<=?1)) ORDER BY rowid LIMIT 32")?;
        Ok(query
            .query_map([sql_time(now)?], |row| row.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?)
    }
    pub fn block(&self, id: &str) -> Result<()> {
        self.connection()?.execute("UPDATE runs SET blocked=1,error='task stopped; inspect persisted intent and provider outcome' WHERE id=?1",[id])?;
        Ok(())
    }
    pub fn runs(&self) -> Result<Vec<Run>> {
        let connection = self.connection()?;
        let mut query = connection
            .prepare("SELECT id,phase,blocked,error,snapshot FROM runs ORDER BY rowid LIMIT 128")?;
        let rows = query.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        let mut runs = vec![];
        for row in rows {
            let (id, phase, blocked, error, snapshot) = row?;
            let snapshot: Snapshot = serde_json::from_str(&snapshot)?;
            snapshot.validate().map_err(Error::Actor)?;
            runs.push(Run {
                id,
                phase,
                blocked,
                error,
                snapshot,
            });
        }
        Ok(runs)
    }
}
pub struct SqlCheckpoint {
    db: Database,
    id: String,
}
impl Checkpoint for SqlCheckpoint {
    fn load(&self) -> channelkit_hitl::Result<Option<Snapshot>> {
        let value: Option<String> = self
            .db
            .connection()?
            .query_row("SELECT snapshot FROM runs WHERE id=?1", [&self.id], |r| {
                r.get(0)
            })
            .optional()?;
        value
            .map(|text| {
                if text.len() > MAX_RECORD_BYTES {
                    return Err(Error::Capacity.into());
                }
                let value: Snapshot = serde_json::from_str(&text)?;
                value.validate()?;
                Ok(value)
            })
            .transpose()
    }
    fn save(&self, snapshot: &Snapshot) -> channelkit_hitl::Result<()> {
        snapshot.validate()?;
        let bytes = serde_json::to_string(snapshot)?;
        if bytes.len() > MAX_RECORD_BYTES {
            return Err(Error::Capacity.into());
        }
        let mut connection = self.db.connection()?;
        let tx = connection.transaction()?;
        let existing: Option<String> = tx
            .query_row("SELECT snapshot FROM runs WHERE id=?1", [&self.id], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(existing) = existing {
            let previous: Snapshot = serde_json::from_str(&existing)?;
            if previous.input != snapshot.input
                || previous.approval_id != snapshot.approval_id
                || previous.allowed_actor != snapshot.allowed_actor
                || previous.expires_at != snapshot.expires_at
            {
                return Err(Error::Conflict.into());
            }
        } else {
            let count: i64 = tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))?;
            if count >= self.db.0.limits.runs as i64 {
                return Err(Error::Capacity.into());
            }
        }
        let key = &snapshot.source.reference.conversation;
        tx.execute("INSERT INTO runs(id,provider,installation,approval_id,phase,expires_at,snapshot) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET phase=excluded.phase,snapshot=excluded.snapshot",params![self.id,key.provider.as_str(),key.installation,snapshot.approval_id,format!("{:?}",snapshot.phase),sql_time(snapshot.expires_at)?,bytes])?;
        tx.commit()?;
        Ok(())
    }
}
fn digest(value: &impl Serialize) -> Result<String> {
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(value)?)))
}

fn sql_time(value: u64) -> Result<i64> {
    i64::try_from(value).map_err(|_| Error::Invalid)
}
