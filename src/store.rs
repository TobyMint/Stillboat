use crate::{
    metrics::Sheet,
    session::{Book, Session, now},
};
use anyhow::{Context, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

// Background updates touch only today's counters and the current session.
// They replace, never add to, the last full save of the same revision.
#[derive(Serialize, Deserialize)]
struct Checkpoint {
    revision: u64,
    day: NaiveDate,
    today: Option<Sheet>,
    active: Option<Session>,
}

impl Store {
    pub fn local() -> Self {
        let dir = std::env::var_os("STILLBOAT_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA").map(|s| PathBuf::from(s).join("Stillboat"))
            })
            .unwrap_or_else(|| PathBuf::from("StillboatData"));
        Self { dir }
    }
    pub fn load(&self) -> Result<(Book, Option<&'static str>)> {
        fs::create_dir_all(&self.dir).context("无法创建本地数据文件夹")?;
        let read = |name: &str| -> Result<Book> {
            let bytes = fs::read(self.dir.join(name))?;
            Ok(serde_json::from_slice(&bytes)?)
        };
        let mut notice = None;
        let mut book = if !self.dir.join("journal.json").try_exists()?
            && !self.dir.join("previous.json").try_exists()?
        {
            Book::default()
        } else if let Ok(book) = read("journal.json") {
            book
        } else {
            let book = read("previous.json").context("主记录和备份均无法读取，原文件已保留")?;
            notice = Some("已从上一个有效版本恢复记录");
            let main = self.dir.join("journal.json");
            if main.try_exists()? {
                fs::rename(&main, self.dir.join(format!("unreadable-{}.json", now())))?;
            }
            book
        };
        if book.revision != 0 {
            for file in ["live.json", "live-previous.json"] {
                let Ok(data) = fs::read(self.dir.join(file)) else {
                    continue;
                };
                let Ok(snapshot) = serde_json::from_slice::<Checkpoint>(&data) else {
                    continue;
                };
                if snapshot.revision != book.revision
                    || snapshot.active.as_ref().map(|s| s.started)
                        != book.active.as_ref().map(|s| s.started)
                {
                    continue;
                }
                if let Some(today) = snapshot.today {
                    book.inputs.insert(snapshot.day, today);
                }
                book.active = snapshot.active;
                break;
            }
        }
        book.prefs.sanitize();
        if let Some(s) = &mut book.active {
            s.reopen(now());
        }
        Ok((book, notice))
    }
    pub fn write(&self, book: &Book) -> Result<()> {
        let bytes = serde_json::to_vec(book)?;
        self.commit(&bytes, false)
    }
    pub fn checkpoint(&self, book: &Book, day: NaiveDate) -> Result<()> {
        anyhow::ensure!(book.revision > 0, "需要先保存完整记录");
        let next = Checkpoint {
            revision: book.revision,
            day,
            today: book.inputs.get(&day).cloned(),
            active: book.active.clone(),
        };
        self.commit(&serde_json::to_vec(&next)?, true)
    }
    pub fn save_full(&self, book: &mut Book, erase: bool) -> Result<()> {
        let before = book.revision;
        book.revision = before.saturating_add(1);
        let saved = if erase {
            self.rewrite_both(book)
        } else {
            self.write(book)
        };
        if let Err(err) = saved {
            book.revision = before;
            return Err(err);
        }
        // The new revision already supersedes both snapshots. Remove the
        // old copies too, so data the user explicitly cleared is not retained.
        for file in ["live.json", "live-previous.json", "live.tmp"] {
            if let Err(e) = fs::remove_file(self.dir.join(file))
                && e.kind() != std::io::ErrorKind::NotFound
                && erase
            {
                return Err(e.into());
            }
        }
        Ok(())
    }
    // Write a new file first, then exchange names on the same volume. A crash
    // between the two renames leaves either the current or the previous copy.
    fn commit(&self, bytes: &[u8], partial: bool) -> Result<()> {
        let (a, b, c) = if partial {
            ("live.tmp", "live.json", "live-previous.json")
        } else {
            ("journal.tmp", "journal.json", "previous.json")
        };
        let new = self.dir.join(a);
        let current = self.dir.join(b);
        let previous = self.dir.join(c);
        let mut temp = File::create(&new)?;
        temp.write_all(bytes)?;
        temp.sync_all()?;
        drop(temp);
        if current.try_exists()? {
            replace(&current, &previous)?;
        }
        if let Err(e) = replace(&new, &current) {
            if previous.exists() {
                let _ = fs::copy(&previous, &current);
            }
            return Err(e);
        }
        Ok(())
    }
    pub fn rewrite_both(&self, book: &Book) -> Result<()> {
        let bytes = serde_json::to_vec(book)?;
        self.commit(&bytes, false)?;
        self.commit(&bytes, false)
    }
}

fn replace(from: &Path, to: &Path) -> Result<()> {
    let wide = |p: &Path| {
        p.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>()
    };
    let (src, dst) = (wide(from), wide(to));
    // SAFETY: both UTF-16 strings include the terminating NUL and are live throughout the call.
    let ok = unsafe {
        MoveFileExW(
            src.as_ptr(),
            dst.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Phase;
    #[test]
    fn periodic_checkpoint_replaces_totals_and_does_not_rewrite_history() {
        let base = std::env::temp_dir().join(format!(
            "stillboat-periodic-{}-{}",
            std::process::id(),
            now()
        ));
        fs::create_dir(&base).unwrap();
        let store = Store { dir: base.clone() };
        let mut b = Book::default();
        let t = now();
        let today = crate::session::date(t);
        for days in 1..=365 {
            b.inputs
                .entry(today - chrono::Duration::days(days))
                .or_default()
                .total
                .n
                .keys = 1000;
        }
        b.start(t);
        b.inputs.entry(today).or_default().total.n.keys = 12;
        store.save_full(&mut b, false).unwrap();
        let before = fs::read(base.join("journal.json")).unwrap();
        b.inputs.get_mut(&today).unwrap().total.n.keys = 49;
        b.active.as_mut().unwrap().tick(t + 10, 0, 0);
        store.checkpoint(&b, today).unwrap();
        let snapshot = fs::read(base.join("live.json")).unwrap();
        assert!(snapshot.len() * 20 < before.len());
        eprintln!(
            "365-day journal {} bytes; checkpoint {} bytes",
            before.len(),
            snapshot.len()
        );
        assert_eq!(fs::read(base.join("journal.json")).unwrap(), before);
        let recovered = store.load().unwrap().0;
        assert_eq!(recovered.input_day(today).keys, 49);
        assert_eq!(recovered.active.unwrap().work(), 10);
        b.inputs.get_mut(&today).unwrap().total.n.keys = 80;
        store.checkpoint(&b, today).unwrap();
        fs::write(base.join("live.json"), b"{").unwrap();
        assert_eq!(store.load().unwrap().0.input_day(today).keys, 49);
        b.clear_inputs();
        store.save_full(&mut b, true).unwrap();
        assert!(!base.join("live-previous.json").exists());
        fs::write(base.join("live.json"), snapshot).unwrap();
        assert!(store.load().unwrap().0.inputs.is_empty());
        fs::remove_dir_all(base).unwrap();
    }
    #[test]
    fn interrupted_write_recovers_and_reset_overwrites_backup() {
        let base =
            std::env::temp_dir().join(format!("stillboat-test-{}-{}", std::process::id(), now()));
        fs::create_dir(&base).unwrap();
        let store = Store { dir: base.clone() };
        let mut b = store.load().unwrap().0;
        b.draft = "给明天留一句话 🍵".into();
        b.start(1);
        store.write(&b).unwrap();
        b.active.as_mut().unwrap().tick(10, 0, 0);
        store.write(&b).unwrap();
        let resumed = store.load().unwrap().0.active.unwrap();
        assert_eq!(resumed.work(), 9);
        assert_eq!(resumed.phase, Phase::Reopen);
        fs::write(base.join("journal.json"), b"{").unwrap();
        let (restored, notice) = store.load().unwrap();
        assert!(notice.is_some());
        assert_eq!(restored.active.unwrap().title, "给明天留一句话 🍵");
        store.rewrite_both(&Book::default()).unwrap();
        for name in ["previous.json", "journal.json"] {
            assert!(
                !fs::read_to_string(base.join(name))
                    .unwrap()
                    .contains("明天")
            );
        }
        fs::remove_dir_all(&base).unwrap();
    }
}
