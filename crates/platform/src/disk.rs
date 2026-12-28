//! The disks as a list of names: what is in a folder, and which folders have changed since the last time.
//!
//! Windows writes down every change on an NTFS disk. That journal can be read without being administrator; only the names
//! are missing then, but the numbers of the folders are there, and those few can be looked at again. So nothing has to
//! watch the disks, and nothing has to be read twice.
use smooth_core::find::{Disk, Entry};
use std::collections::HashSet;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS, THREAD_ERROR_MODE};
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::IO::DeviceIoControl;

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn open(path: &str, access: u32) -> Option<Handle> {
    let all = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    // The long form, or deep folders could not be opened.
    let long = HSTRING::from(if path.starts_with(r"\\") { path.to_string() } else { format!(r"\\?\{path}") });
    unsafe { CreateFileW(&long, access, all, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) }.ok().map(Handle)
}
fn seconds(t: i64) -> u32 {
    (t / 10_000_000 - 11_644_473_600).clamp(0, u32::MAX as i64) as u32
}

/// Reads folders, with one piece of memory for all of them.
pub struct Lister(Vec<u64>);
impl Default for Lister {
    fn default() -> Self {
        Self(vec![0; 8192])
    }
}
impl Lister {
    /// What is in a folder; `None` if it is closed to us. Files are not opened, so none that is only in the cloud is fetched.
    pub fn list(&mut self, path: &str) -> Option<Vec<Entry>> {
        // Would have to ask the cloud what is in there.
        const ASKS: u32 = 0x40000;
        const AWAY: u32 = 0x1000 | 0x40000 | 0x400000;
        /// In the tag of what leads to another place.
        const SURROGATE: u32 = 0x2000_0000;
        let h = open(&format!("{path}\\"), FILE_LIST_DIRECTORY.0)?;
        let mut out = vec![];
        let bytes = self.0.len() * 8;
        loop {
            if let Err(e) = unsafe { GetFileInformationByHandleEx(h.0, FileIdBothDirectoryInfo, self.0.as_mut_ptr() as _, bytes as u32) } {
                return (e.code() == ERROR_NO_MORE_FILES.to_hresult() || !out.is_empty()).then_some(out);
            }
            let mut at = 0;
            while at + size_of::<FILE_ID_BOTH_DIR_INFO>() <= bytes {
                // SAFETY: Windows has filled the buffer with a chain of these, and `at` stays inside of it.
                let (i, name) = unsafe {
                    let i = &*((self.0.as_ptr() as *const u8).add(at) as *const FILE_ID_BOTH_DIR_INFO);
                    let from = at + std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
                    (i, std::slice::from_raw_parts(i.FileName.as_ptr(), (i.FileNameLength as usize).min(bytes - from) / 2))
                };
                let a = i.FileAttributes;
                let name = String::from_utf16_lossy(name);
                if name != "." && name != ".." {
                    let folder = a & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                    out.push(Entry {
                        name,
                        folder,
                        time: seconds(i.LastWriteTime),
                        made: seconds(i.CreationTime),
                        size: i.EndOfFile.clamp(0, u32::MAX as i64) as u32,
                        away: a & AWAY != 0,
                        hidden: a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0,
                        link: a & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && i.EaSize & SURROGATE != 0 || folder && a & ASKS != 0,
                        id: i.FileId as u64,
                    });
                }
                if i.NextEntryOffset == 0 {
                    break;
                }
                at += i.NextEntryOffset as usize;
            }
        }
    }
}

/// The disks that are there now, sticks and cards included, but nothing on a network and no DVDs.
pub fn all() -> Vec<String> {
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| format!("{}:", (b'A' + i as u8) as char));
    letters.filter(|l| matches!(unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}\\"))) }, 2 | 3)).collect()
}
/// What a disk is, and where its journal stands. `path` may be any folder on it. `None` if there is nothing in the drive.
pub fn about(path: &str) -> Option<Disk> {
    // An empty card reader is no reason to ask for a card.
    let mut before = THREAD_ERROR_MODE(0);
    let _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut before)) };
    let d = is(path);
    let _ = unsafe { SetThreadErrorMode(before, None) };
    d
}
fn is(path: &str) -> Option<Disk> {
    let h = open(&format!("{path}\\"), FILE_READ_ATTRIBUTES.0)?;
    let mut serial = 0;
    unsafe { GetVolumeInformationByHandleW(h.0, None, Some(&mut serial), None, None, None) }.ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(h.0, &mut i) }.ok()?;
    let j = journal(&h).unwrap_or_default();
    Some(Disk { path: path.into(), serial, id: (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64, journal: j.UsnJournalID, usn: j.NextUsn, ..Default::default() })
}
fn journal(h: &Handle) -> Option<USN_JOURNAL_DATA_V0> {
    let (mut j, mut n) = (USN_JOURNAL_DATA_V0::default(), 0);
    unsafe { DeviceIoControl(h.0, FSCTL_QUERY_USN_JOURNAL, None, 0, Some(&mut j as *mut _ as _), size_of_val(&j) as u32, Some(&mut n), None) }.ok()?;
    Some(j)
}
/// The numbers of the folders in which something has changed since `d`, and where the journal stands now.
/// `None` if it does not reach back that far.
pub fn changed(d: &Disk) -> Option<(HashSet<u64>, i64)> {
    let h = open(&format!("{}\\", d.path), FILE_READ_ATTRIBUTES.0)?;
    let j = journal(&h).filter(|j| j.UsnJournalID == d.journal && j.FirstUsn <= d.usn && d.usn <= j.NextUsn)?;
    const WHAT: u32 = USN_REASON_FILE_CREATE | USN_REASON_FILE_DELETE | USN_REASON_RENAME_NEW_NAME | USN_REASON_RENAME_OLD_NAME | USN_REASON_DATA_EXTEND | USN_REASON_DATA_OVERWRITE | USN_REASON_DATA_TRUNCATION | USN_REASON_BASIC_INFO_CHANGE;
    let mut out = HashSet::new();
    let mut b = vec![0u64; 8192];
    let mut at = d.usn;
    while at < j.NextUsn {
        let ask = READ_USN_JOURNAL_DATA_V0 { StartUsn: at, ReasonMask: WHAT, UsnJournalID: d.journal, ..Default::default() };
        let mut n = 0;
        unsafe { DeviceIoControl(h.0, FSCTL_READ_UNPRIVILEGED_USN_JOURNAL, Some(&ask as *const _ as _), size_of_val(&ask) as u32, Some(b.as_mut_ptr() as _), (b.len() * 8) as u32, Some(&mut n), None) }.ok()?;
        if n < 8 || b[0] as i64 <= at {
            break;
        }
        at = b[0] as i64;
        let mut o = 8;
        while o + size_of::<USN_RECORD_V2>() <= n as usize {
            // SAFETY: a chain of records of which Windows says how long each is, inside of `n` bytes.
            let r = unsafe { &*((b.as_ptr() as *const u8).add(o) as *const USN_RECORD_V2) };
            if r.RecordLength == 0 {
                break;
            }
            if r.MajorVersion == 2 {
                out.insert(r.ParentFileReferenceNumber);
            }
            o += r.RecordLength as usize;
        }
    }
    Some((out, at))
}

/// A file that is read where it lies: Windows brings in what is looked at, and takes it back when it needs the memory.
pub struct Mapped {
    at: MEMORY_MAPPED_VIEW_ADDRESS,
    len: usize,
}
// SAFETY: nothing writes through it.
unsafe impl Send for Mapped {}
unsafe impl Sync for Mapped {}
impl Mapped {
    pub fn open(path: &Path) -> Option<Mapped> {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            // The disks' places are written into it while it is open here, hence the sharing.
            let f = Handle(CreateFileW(PCWSTR(name.as_ptr()), FILE_GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?);
            let mut len = 0;
            GetFileSizeEx(f.0, &mut len).ok()?;
            let m = Handle(CreateFileMappingW(f.0, None, PAGE_READONLY, 0, 0, None).ok()?);
            let at = MapViewOfFile(m.0, FILE_MAP_READ, 0, 0, 0);
            (!at.Value.is_null()).then_some(Mapped { at, len: len as usize })
        }
    }
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: as long as the file is, and a mapped file cannot be made shorter.
        unsafe { std::slice::from_raw_parts(self.at.Value as *const u8, self.len) }
    }
}
impl Drop for Mapped {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_changes_is_written_down_by_windows() {
        let dir = std::env::temp_dir().join(format!("smooth-disk-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        let path = dir.to_string_lossy().into_owned();
        let d = about(&path).unwrap();
        std::fs::write(dir.join("in").join("boat.txt"), "paint").unwrap();
        let mut l = Lister::default();
        let all = l.list(&path).unwrap();
        assert_eq!(all.iter().map(|e| (&e.name[..], e.folder)).collect::<Vec<_>>(), [("in", true)]);
        // A disk without a journal is looked through instead.
        if d.journal != 0 {
            let (seen, at) = changed(&d).unwrap();
            assert!(seen.contains(&all[0].id) && at > d.usn);
            // A change right at the top belongs to the number of the top.
            std::fs::write(dir.join("top.txt"), "x").unwrap();
            assert!(changed(&d).unwrap().0.contains(&d.id));
        }
        let inside = l.list(&format!(r"{path}\in")).unwrap();
        assert!(inside.len() == 1 && inside[0].size == 5 && inside[0].time > 1_700_000_000);
        assert!(l.list(&format!(r"{path}\nowhere")).is_none());
        let m = Mapped::open(&dir.join("in").join("boat.txt")).unwrap();
        assert_eq!(m.bytes(), b"paint");
        drop(m);
        let _ = std::fs::remove_dir_all(dir);
    }
}
