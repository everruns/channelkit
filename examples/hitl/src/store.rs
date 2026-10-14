use crate::{Result, Snapshot};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_CHECKPOINT_BYTES: u64 = 64 * 1024;

/// Example-owned single-host persistence, separate from the Channelkit library.
pub struct Store {
    directory: PathBuf,
    _ownership: File,
}
impl Store {
    pub fn open(directory: &Path) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let ownership = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join("owner.lock"))?;
        ownership.try_lock()?;
        Ok(Self {
            directory: directory.into(),
            _ownership: ownership,
        })
    }

    pub fn load(&self) -> Result<Option<Snapshot>> {
        let file = match File::open(self.directory.join("actor.json")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_CHECKPOINT_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_CHECKPOINT_BYTES {
            return Err("checkpoint exceeds example limit".into());
        }
        let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
        snapshot.validate()?;
        Ok(Some(snapshot))
    }

    pub fn save(&self, snapshot: &Snapshot) -> Result<()> {
        snapshot.validate()?;
        let bytes = serde_json::to_vec_pretty(snapshot)?;
        if bytes.len() as u64 > MAX_CHECKPOINT_BYTES {
            return Err("checkpoint exceeds example limit".into());
        }
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let temporary = self
            .directory
            .join(format!(".checkpoint-{}-{nonce}", std::process::id()));
        let mut file = File::create_new(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temporary, self.directory.join("actor.json"))?;
        // The directory entry is part of the checkpoint's commit on our Unix demo hosts.
        #[cfg(unix)]
        File::open(&self.directory)?.sync_all()?;
        Ok(())
    }
}
