//! Windows has a separate process for each stdio connection. Only a tool
//! invocation owns a shared work lock. An exclusive lock both stops admission
//! and tells idle servers to disconnect at their next tick.
use sha2::{Digest, Sha256};
use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

pub struct Activity {
    clients: File,
    work: File,
}

impl Activity {
    pub fn here() -> io::Result<Self> {
        Self::for_exe(&std::env::current_exe()?)
    }

    pub fn for_exe(target: &Path) -> io::Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        // A preview must not signal another copy, even in the same profile.
        let key = target
            .canonicalize()?
            .as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        let dir = dirs::data_local_dir()
            .ok_or_else(|| io::Error::other("Missing local data directory"))?
            .join("olzi")
            .join("MediaUpdates")
            .join("mcp")
            .join(hex::encode(Sha256::digest(key)));
        Self::open(&dir)
    }

    fn open(dir: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = |name| {
            File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(dir.join(name))
        };
        Ok(Self {
            clients: file("clients.lock")?,
            work: file("work.lock")?,
        })
    }

    pub fn connect(self) -> io::Result<Self> {
        self.clients.try_lock_shared().map_err(io::Error::other)?;
        self.check()?;
        Ok(self)
    }

    // Only called while idle. Never release a running invocation's lock here.
    pub fn check(&self) -> io::Result<()> {
        self.begin()?;
        self.finish()
    }
    pub fn begin(&self) -> io::Result<()> {
        self.work.try_lock_shared().map_err(io::Error::other)
    }
    pub fn finish(&self) -> io::Result<()> {
        self.work.unlock()
    }

    pub fn connected(&self) -> io::Result<bool> {
        match self.clients.try_lock() {
            Ok(()) => {
                self.clients.unlock()?;
                Ok(false)
            }
            Err(TryLockError::WouldBlock) => Ok(true),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    // Keep self alive through the handoff. If even one call is running,
    // no server gets a shutdown signal. Process exit releases both locks.
    pub fn drain(self) -> io::Result<Self> {
        self.work.try_lock().map_err(io::Error::other)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match self.clients.try_lock() {
                Ok(()) => return Ok(self),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(40));
                }
                Err(e) => return Err(io::Error::other(e)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_running_call_blocks_the_handoff() {
        let dir = tempfile::tempdir().unwrap();
        let open = || Activity::open(dir.path()).unwrap();
        let a = open().connect().unwrap();
        let b = open().connect().unwrap();
        a.begin().unwrap();
        b.begin().unwrap();
        assert!(open().drain().is_err());
        a.finish().unwrap();
        assert!(open().drain().is_err());
        a.check().unwrap();
        b.finish().unwrap();
        let thread = std::thread::spawn(move || {
            let start = Instant::now();
            while a.check().is_ok() {
                assert!(start.elapsed() < Duration::from_secs(2));
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(b.begin().is_err());
        });
        let held = open().drain().unwrap();
        thread.join().unwrap();
        assert!(open().connect().is_err());
        drop(held);
        assert!(open().connect().is_ok());
    }
}
