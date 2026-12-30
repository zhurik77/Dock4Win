//! Per-process, bounded cache of numeric summaries. Always validate directory
//! guards and open each candidate again. A cached result never grants access.
use super::{Latest, Reading, TAIL_BYTES, candidates, linked};
use std::{
    fs::{File, Metadata, OpenOptions},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

// Bound reuse even if a filesystem delays last-write timestamps for a writer
// holding the file open. Normal appends invalidate immediately by length.
const MAX_AGE: u64 = 300;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    volume: u64,
    file: [u8; 16],
    created: i64,
    written: i64,
    changed: i64,
    length: u64,
}

#[cfg(windows)]
fn stamp(file: &File, meta: &Metadata) -> Option<Stamp> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FILE_BASIC_INFO, FILE_ID_INFO, FileBasicInfo, FileIdInfo, GetFileInformationByHandleEx,
        },
    };
    let handle = HANDLE(file.as_raw_handle());
    let mut id = FILE_ID_INFO::default();
    let mut info = FILE_BASIC_INFO::default();
    // SAFETY: The borrowed file owns the live handle. The output types and
    // byte counts match the two information classes; neither pointer escapes.
    unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            (&raw mut id).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
        .ok()?;
        GetFileInformationByHandleEx(
            handle,
            FileBasicInfo,
            (&raw mut info).cast(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
        .ok()?;
    }
    (id.FileId.Identifier != [0; 16] && info.ChangeTime != 0).then_some(Stamp {
        volume: id.VolumeSerialNumber,
        file: id.FileId.Identifier,
        created: info.CreationTime,
        written: info.LastWriteTime,
        changed: info.ChangeTime,
        length: meta.len(),
    })
}

#[cfg(not(windows))]
fn stamp(_: &File, _: &Metadata) -> Option<Stamp> {
    None
}

fn open_log(path: &Path) -> Option<(File, Metadata)> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path).ok()?;
    let meta = file.metadata().ok()?;
    (meta.is_file() && !linked(&meta)).then_some((file, meta))
}

struct Entry {
    key: Option<Stamp>,
    at: u64,
    summary: Latest,
}

impl Entry {
    fn current(&self, key: Stamp, now: u64) -> bool {
        self.key == Some(key)
            && now.checked_sub(self.at).is_some_and(|age| age < MAX_AGE)
            && self.summary.recheck.is_none_or(|deadline| now < deadline)
    }
}

pub(super) struct Cache(Vec<Entry>);

impl Cache {
    pub(super) const fn new() -> Self {
        Self(Vec::new())
    }

    fn sample(&mut self, path: &Path, now: u64, buf: &mut Vec<u8>) -> Option<Entry> {
        let (mut file, meta) = open_log(path)?;
        let key = stamp(&file, &meta);
        if let Some(key) = key
            && let Some(i) = self.0.iter().position(|row| row.current(key, now))
        {
            return Some(self.0.swap_remove(i));
        }
        let start = meta.len().saturating_sub(TAIL_BYTES as u64);
        file.seek(SeekFrom::Start(start)).ok()?;
        buf.clear();
        buf.reserve((meta.len() - start) as usize + 1);
        (&mut file).take(TAIL_BYTES as u64).read_to_end(buf).ok()?;
        #[cfg(test)]
        super::tests::record_read(buf.len());
        // A concurrent write may still yield a valid event. Use that sample
        // once but never remember a partial or changing snapshot.
        let key = key.filter(|before| {
            buf.len() as u64 == meta.len() - start
                && file.metadata().ok().and_then(|m| stamp(&file, &m)) == Some(*before)
        });
        let mut summary = Latest::default();
        summary.ingest_tail(buf, now, start > 0);
        Some(Entry {
            key,
            at: now,
            summary,
        })
    }

    pub(super) fn read_home(&mut self, home: &Path, now: u64) -> Option<Reading> {
        let mut previous = Self(std::mem::take(&mut self.0));
        let mut latest = Latest::default();
        let mut buf = Vec::new();
        let mut guards = Vec::new();
        // Rebuild membership, dropping missing, unreadable and displaced files.
        let files = candidates(home, now, &mut guards)?;
        self.0.reserve(files.len());
        for (_, path) in files {
            if let Some(row) = previous.sample(&path, now, &mut buf) {
                latest.merge(&row.summary);
                if row.key.is_some() {
                    self.0.push(row);
                }
            }
        }
        latest.reading()
    }
}
