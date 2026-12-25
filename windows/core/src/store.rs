use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// A read-only look at another program's SQLite file. If the program holds the file, a copy is read instead.
pub struct Base {
    pub link: Option<Connection>,
    copy: Option<PathBuf>,
}

fn open(path: &Path, flags: OpenFlags) -> Option<Connection> {
    let link = Connection::open_with_flags(path, flags).ok()?;
    link.busy_timeout(std::time::Duration::from_millis(300)).ok()?;
    link.query_row("SELECT count(*) FROM sqlite_master", [], |row| row.get::<_, i64>(0)).ok()?;
    Some(link)
}

impl Base {
    pub fn open(path: &Path) -> Option<Base> {
        if let Some(link) = open(path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
            return Some(Base { link: Some(link), copy: None });
        }
        static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let number = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let desk = std::env::temp_dir().join(format!("kavra-{}-{number}", std::process::id()));
        std::fs::create_dir_all(&desk).ok()?;
        let mut base = Base { link: None, copy: Some(desk.clone()) };
        std::fs::copy(path, desk.join("base")).ok()?;
        let mut wal = path.as_os_str().to_owned();
        wal.push("-wal");
        let _ = std::fs::copy(PathBuf::from(wal), desk.join("base-wal"));
        base.link = Some(open(&desk.join("base"), OpenFlags::SQLITE_OPEN_READ_WRITE)?);
        Some(base)
    }

    pub fn link(&self) -> &Connection {
        self.link.as_ref().expect("an open base always has a link")
    }
}

impl Drop for Base {
    fn drop(&mut self) {
        drop(self.link.take());
        if let Some(copy) = &self.copy {
            let _ = std::fs::remove_dir_all(copy);
        }
    }
}
