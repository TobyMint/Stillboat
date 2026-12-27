use crate::session::{Book, now};
use anyhow::{Context, Result};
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
        book.prefs.sanitize();
        if let Some(s) = &mut book.active {
            s.reopen(now());
        }
        Ok((book, notice))
    }
    pub fn write(&self, book: &Book) -> Result<()> {
        let bytes = serde_json::to_vec(book)?;
        self.commit(&bytes)?;
        Ok(())
    }
    // Write a new file first, then exchange names on the same volume. A crash
    // between the two renames leaves either the current or the previous copy.
    fn commit(&self, bytes: &[u8]) -> Result<()> {
        let new = self.dir.join("journal.tmp");
        let current = self.dir.join("journal.json");
        let previous = self.dir.join("previous.json");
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
        self.commit(&bytes)?;
        self.commit(&bytes)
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
