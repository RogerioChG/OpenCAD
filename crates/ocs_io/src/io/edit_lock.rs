//! Native drawing edit leases and external-change fingerprints.
//!
//! The sidecar lock survives the editor's atomic temp-file replacement, while
//! the drawing lock interoperates with platform `flock` / `LockFileEx` users.
//! Neither mechanism can force every third-party Unix application to cooperate,
//! so saves also compare [`FileFingerprint`] immediately before replacement.

use std::fs::{File, OpenOptions, TryLockError};
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

const SAMPLE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct FileFingerprint {
    len: u64,
    modified_ns: Option<u128>,
    sample_hash: u64,
}

/// Same length, same sampled content and the same modification time. A
/// modification time cut to whole seconds counts as the same time: sync
/// clients write it back that way after uploading an unchanged file, which
/// otherwise stops the next save as "changed outside Open CAD Studio".
impl PartialEq for FileFingerprint {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len
            && self.sample_hash == other.sample_hash
            && same_modified(self.modified_ns, other.modified_ns)
    }
}

impl Eq for FileFingerprint {}

fn same_modified(a: Option<u128>, b: Option<u128>) -> bool {
    const SECOND_NS: u128 = 1_000_000_000;
    match (a, b) {
        (Some(a), Some(b)) => {
            a == b || ((a % SECOND_NS == 0 || b % SECOND_NS == 0) && a / SECOND_NS == b / SECOND_NS)
        }
        (a, b) => a == b,
    }
}

impl FileFingerprint {
    pub fn capture(path: &Path) -> std::io::Result<Self> {
        Self::capture_from(&mut File::open(path)?)
    }

    /// Fingerprint an already-open drawing handle.
    pub fn capture_from(file: &mut File) -> std::io::Result<Self> {
        let metadata = file.metadata()?;
        let len = metadata.len();
        let modified_ns = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos());

        let mut offsets = vec![0];
        if len > SAMPLE_BYTES as u64 {
            offsets.push((len / 2).saturating_sub((SAMPLE_BYTES / 2) as u64));
            offsets.push(len.saturating_sub(SAMPLE_BYTES as u64));
        }
        offsets.sort_unstable();
        offsets.dedup();

        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        len.hash(&mut hasher);
        for offset in offsets {
            file.seek(SeekFrom::Start(offset))?;
            let mut remaining = (len.saturating_sub(offset)).min(SAMPLE_BYTES as u64) as usize;
            let mut buffer = vec![0_u8; remaining];
            let mut read = 0;
            while remaining > 0 {
                let count = file.read(&mut buffer[read..])?;
                if count == 0 {
                    break;
                }
                read += count;
                remaining -= count;
            }
            offset.hash(&mut hasher);
            buffer[..read].hash(&mut hasher);
        }

        Ok(Self {
            len,
            modified_ns,
            sample_hash: hasher.finish(),
        })
    }
}

/// Restore the descriptor's seek position on normal validator return. The
/// callback may read/seek only: file/lock/metadata mutation cannot be rolled back.
/// A panic or failed restoring seek has no cursor rollback guarantee; ownership
/// of the descriptor and exclusion are still not replaced on an error.
fn validate_drawing_lock_candidate(
    file: Option<&mut File>,
    validate: impl FnOnce(Option<&mut File>) -> Result<(), EditLeaseError>,
) -> Result<(), EditLeaseError> {
    let Some(file) = file else { return validate(None); };
    let position = file.stream_position().map_err(|error| {
        EditLeaseError::Unavailable(format!("Could not observe drawing cursor: {error}"))
    })?;
    let result = validate(Some(&mut *file));
    file.seek(SeekFrom::Start(position)).map_err(|error| {
        EditLeaseError::Unavailable(format!("Could not restore drawing cursor: {error}"))
    })?;
    result
}

/// Resolve a destination for a checked sidecar comparison. A new filename is
/// allowed only below an existing canonical parent; other resolution failures
/// and dangling symlinks are errors, not permission to guess another origin.
fn checked_destination_origin(path: &Path) -> std::io::Result<PathBuf> {
    match std::fs::canonicalize(path) {
        Ok(canonical) => Ok(canonical),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match std::fs::symlink_metadata(path) {
                Ok(_) => return Err(error),
                Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => {}
                Err(other) => return Err(other),
            }
            let name = path.file_name().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "No destination filename")
            })?;
            let parent = path.parent().filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let parent = std::fs::canonicalize(parent)?;
            if !parent.is_dir() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::NotADirectory, "Destination parent is not a directory",
                ));
            }
            Ok(parent.join(name))
        }
        Err(error) => Err(error),
    }
}

/// A protected Save to another destination replaces its final directory entry;
/// it must not follow a final alias for its lease while replacing the alias
/// itself. This consumer policy is separate from canonical lease identity.
/// Parent aliases and hardlinks are not final symlinks. No CAD bytes are read.
pub fn validate_native_replace_entry(path: &Path) -> std::io::Result<()> {
    let checked = || -> std::io::Result<()> {
        path.file_name().ok_or_else(|| std::io::Error::new(
            std::io::ErrorKind::InvalidInput, "No destination filename",
        ))?;
        match std::fs::symlink_metadata(path) {
            Ok(metadata) => {
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::fs::MetadataExt;
                    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
                    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,
                            "Final alias/reparse entry is not a supported Save-As destination; choose a regular file, a new filename or its target explicitly"));
                    }
                }
                if metadata.file_type().is_symlink() {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,
                        "Final alias/reparse entry is not a supported Save-As destination; choose a regular file, a new filename or its target explicitly"));
                }
                if !metadata.is_file() {
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,
                        "Destination entry is not a regular file"));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let canonical_parent = std::fs::canonicalize(parent)?;
        if !std::fs::metadata(canonical_parent)?.is_dir() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotADirectory,
                "Destination parent is not a directory"));
        }
        Ok(())
    };
    checked().map_err(|error| std::io::Error::new(error.kind(), format!(
        "Native Save-As destination preflight: {error}"
    )))
}

#[cfg(unix)]
pub fn path_matches_file(path: &Path, file: &File) -> std::io::Result<bool> {
    use std::os::unix::fs::MetadataExt;

    let path_metadata = std::fs::metadata(path)?;
    let file_metadata = file.metadata()?;
    Ok(path_metadata.dev() == file_metadata.dev() && path_metadata.ino() == file_metadata.ino())
}

#[cfg(target_os = "windows")]
pub fn path_matches_file(path: &Path, file: &File) -> std::io::Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    let path_file = OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .open(path)?;
    Ok(windows_file_identity(&path_file)? == windows_file_identity(file)?)
}

#[cfg(target_os = "windows")]
fn windows_file_identity(file: &File) -> std::io::Result<(u32, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };

    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Ok((info.dwVolumeSerialNumber, index))
}

#[cfg(not(any(unix, target_os = "windows")))]
pub fn path_matches_file(path: &Path, file: &File) -> std::io::Result<bool> {
    let mut path_file = File::open(path)?;
    let mut leased_file = file.try_clone()?;
    Ok(FileFingerprint::capture_from(&mut path_file)?
        == FileFingerprint::capture_from(&mut leased_file)?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditLeaseError {
    Locked(String),
    Unavailable(String),
}

impl std::fmt::Display for EditLeaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Locked(message) | Self::Unavailable(message) => f.write_str(message),
        }
    }
}

/// File and cleanup have the same lifetime: an editor dropping its handle
/// cannot unlink the cooperative lock while a physical IO job still owns it.
#[derive(Debug)]
struct SidecarOwner {
    _file: File,
    lock_path: PathBuf,
}

impl Drop for SidecarOwner {
    fn drop(&mut self) {
        // Keep the locked file alive while removing its name, as before.
        let _ = std::fs::remove_file(&self.lock_path);
    }
}

/// Retains only an already-owned cooperative exclusion, not drawing bytes,
/// a drawing descriptor, a content baseline or permission to retarget a job.
/// Move this value into the closure executed by physical IO, not merely its
/// awaiting future or the host completion. Cleanup occurs at the last owner.
#[must_use = "keep this guard owned until the physical IO operation finishes"]
#[derive(Debug)]
pub struct IoExclusionGuard {
    _sidecar: Arc<SidecarOwner>,
}

#[derive(Debug)]
pub struct EditLease {
    _sidecar: Arc<SidecarOwner>,
    drawing: Option<File>,
    lock_path: PathBuf,
    platform_warning: Option<String>,
}

impl EditLease {
    pub fn acquire(path: &Path) -> Result<Self, EditLeaseError> {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let lock_path = sidecar_path(&canonical);
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true);
        // Its name starts with a dot, which hides it on Linux and macOS;
        // Windows hides it by attribute (#2671).
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.attributes(windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_HIDDEN);
        }
        let mut sidecar = options.open(&lock_path).map_err(|error| {
            EditLeaseError::Unavailable(format!(
                "Could not create edit lock {}: {error}",
                lock_path.display()
            ))
        })?;

        match sidecar.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let owner = std::fs::read_to_string(&lock_path)
                    .ok()
                    .map(|value| value.trim().to_string())
                    .filter(|value| !value.is_empty())
                    .unwrap_or_else(|| "another Open CAD Studio session".to_string());
                return Err(EditLeaseError::Locked(format!(
                    "Drawing edit lock is held by {owner}."
                )));
            }
            Err(TryLockError::Error(error)) => {
                return Err(EditLeaseError::Unavailable(format!(
                    "Could not acquire edit lock {}: {error}",
                    lock_path.display()
                )));
            }
        }

        let _ = sidecar.set_len(0);
        let _ = sidecar.seek(SeekFrom::Start(0));
        let _ = writeln!(
            sidecar,
            "Open CAD Studio pid={} path={}",
            std::process::id(),
            canonical.display()
        );
        let _ = sidecar.flush();

        let (drawing, platform_warning) = match acquire_drawing_lock(&canonical) {
            Ok(lock) => lock,
            Err(error) => {
                let _ = std::fs::remove_file(&lock_path);
                return Err(error);
            }
        };
        Ok(Self {
            _sidecar: Arc::new(SidecarOwner {
                _file: sidecar,
                lock_path: lock_path.clone(),
            }),
            drawing,
            lock_path,
            platform_warning,
        })
    }

    /// Retain this same origin's sidecar across a queued/physical IO job.
    /// No new lock or descriptor is opened. The guard deliberately has no
    /// Clone implementation: one accepted Work moves it into its worker.
    pub fn retain_for_io(&self) -> IoExclusionGuard {
        IoExclusionGuard { _sidecar: Arc::clone(&self._sidecar) }
    }

    /// Validate the owned sidecar against this destination, including a new
    /// filename. This proves neither drawing-FD identity nor persisted bytes:
    /// the existing IO verifier must still compare current with expected.
    /// A removed/replaced sidecar name is not evidence of owned exclusion.
    pub fn validate_io_destination(&self, path: &Path) -> std::io::Result<()> {
        #[cfg(any(unix, target_os = "windows"))]
        {
            let expected = sidecar_path(&checked_destination_origin(path)?);
            let owned = std::fs::canonicalize(&self._sidecar.lock_path)?;
            if owned != expected || !path_matches_file(&owned, &self._sidecar._file)? {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "Edit lease does not own this destination's sidecar",
                ));
            }
            Ok(())
        }
        #[cfg(not(any(unix, target_os = "windows")))]
        {
            let _ = path;
            // The portable drawing helper compares sampled content. That is
            // not a proof that a sidecar name still identifies our locked FD.
            Err(std::io::Error::new(std::io::ErrorKind::Unsupported,
                "Checked sidecar identity is unavailable on this platform"))
        }
    }

    /// Retain only the same destination's already-owned exclusion. No reader
    /// is taken, lock reacquired or content baseline captured by this check.
    pub fn retain_for_io_at(&self, path: &Path) -> std::io::Result<IoExclusionGuard> {
        self.validate_io_destination(path)?;
        Ok(self.retain_for_io())
    }

    pub fn platform_warning(&self) -> Option<&str> {
        self.platform_warning.as_deref()
    }

    /// Fingerprint through the lease's drawing handle.
    pub fn fingerprint(&mut self) -> std::io::Result<Option<FileFingerprint>> {
        self.drawing
            .as_mut()
            .map(FileFingerprint::capture_from)
            .transpose()
    }

    /// Clone the leased drawing handle for a worker.
    pub fn reader(&self) -> std::io::Result<Option<File>> {
        self.drawing.as_ref().map(File::try_clone).transpose()
    }

    /// Hand the drawing handle itself to a save. A network share refuses to
    /// replace a file that still has an open handle (os error 5, #3636), so
    /// the save verifies through it and drops it before the replace;
    /// [`Self::refresh_drawing_lock`] locks the drawing again afterwards.
    pub fn take_reader(&mut self) -> Option<File> {
        self.drawing.take()
    }

    pub fn holds_drawing(&self) -> bool {
        self.drawing.is_some()
    }

    /// Atomic save replaces the path with a new file object. Move the platform
    /// lock to that new object; the sidecar remains locked throughout.
    pub fn refresh_drawing_lock(&mut self, path: &Path) -> Result<(), EditLeaseError> {
        let (drawing, warning) = acquire_drawing_lock(path)?;
        self.drawing = drawing;
        self.platform_warning = warning;
        Ok(())
    }

    /// Whether this exclusion sidecar belongs to the current canonical origin.
    /// This says nothing about the identity or content of the drawing bytes.
    pub fn owns_lock_for_path(&self, path: &Path) -> std::io::Result<bool> {
        Ok(self.lock_path == sidecar_path(&std::fs::canonicalize(path)?))
    }

    /// Validate before retiring this lease's original drawing descriptor.
    /// The validator must only read/seek; it must not modify file data, metadata
    /// or locks. On a returned error, descriptor/sidecar/warning ownership is
    /// unchanged. Seek position is restored on normal callback return when the
    /// restoring seek succeeds; callback panic/seek failure cannot promise it.
    /// None means only the sidecar exclusion is available, with a platform
    /// warning: the caller must still validate independently observed bytes.
    pub fn refresh_drawing_lock_checked(
        &mut self,
        path: &Path,
        validate: impl FnOnce(Option<&mut File>) -> Result<(), EditLeaseError>,
    ) -> Result<(), EditLeaseError> {
        let canonical = std::fs::canonicalize(path).map_err(|error| {
            EditLeaseError::Unavailable(format!("Could not verify edit lease origin: {error}"))
        })?;
        if self.lock_path != sidecar_path(&canonical) {
            return Err(EditLeaseError::Unavailable(
                "Edit lease belongs to another canonical drawing path.".to_string(),
            ));
        }
        if let Some(file) = self.drawing.as_mut() {
            let same = path_matches_file(&canonical, file).map_err(|error| {
                EditLeaseError::Unavailable(format!("Could not verify drawing identity: {error}"))
            })?;
            if same {
                // Do not conflict with a second lock of our own unchanged inode.
                return validate_drawing_lock_candidate(Some(file), validate);
            }
        }
        let (mut drawing, warning) = acquire_drawing_lock(&canonical)?;
        validate_drawing_lock_candidate(drawing.as_mut(), validate)?;
        self.drawing = drawing;
        self.platform_warning = warning;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn lock_path(&self) -> &Path {
        &self.lock_path
    }
}

/// Open the drawing so other applications may still read it but not write it.
///
/// Windows: our handle only reads, and its share mode admits other readers
/// (and the atomic save's replace) while refusing any write open; the shared
/// byte lock below refuses writes through handles opened before ours. An
/// exclusive lock would also refuse reads, so another CAD program could not
/// even open the drawing read-only while it is being edited here.
#[cfg(target_os = "windows")]
fn open_drawing_for_lease(path: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
    OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .open(path)
}

#[cfg(not(target_os = "windows"))]
fn open_drawing_for_lease(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().read(true).write(true).open(path)
}

/// Windows takes the shared lock (writes refused, reads allowed); elsewhere the
/// lock is advisory and never stops a reader, so it stays exclusive.
#[cfg(target_os = "windows")]
fn lock_drawing(drawing: &File) -> Result<(), TryLockError> {
    drawing.try_lock_shared()
}

#[cfg(not(target_os = "windows"))]
fn lock_drawing(drawing: &File) -> Result<(), TryLockError> {
    drawing.try_lock()
}

fn acquire_drawing_lock(path: &Path) -> Result<(Option<File>, Option<String>), EditLeaseError> {
    let drawing = match open_drawing_for_lease(path) {
        Ok(file) => file,
        Err(error) if error_is_lock_conflict(&error) => {
            return Err(EditLeaseError::Locked(format!(
                "Drawing is open for writing in another application: {error}"
            )));
        }
        Err(error) => {
            return Ok((
                None,
                Some(format!("Platform drawing lock unavailable: {error}")),
            ));
        }
    };

    match lock_drawing(&drawing) {
        Ok(()) => Ok((Some(drawing), None)),
        Err(TryLockError::WouldBlock) => Err(EditLeaseError::Locked(
            "Drawing is locked by another application.".to_string(),
        )),
        Err(TryLockError::Error(error)) => Ok((
            None,
            Some(format!("Platform drawing lock unavailable: {error}")),
        )),
    }
}

#[cfg(target_os = "windows")]
fn error_is_lock_conflict(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(32 | 33))
}

#[cfg(not(target_os = "windows"))]
fn error_is_lock_conflict(_error: &std::io::Error) -> bool {
    false
}

fn sidecar_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "drawing".to_string());
    path.parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(".{name}.ocs.lock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ocs_edit_lock_{}_{}_{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn edit_lease_blocks_second_ocs_session() {
        let path = unique_path("lease.dwg");
        std::fs::write(&path, b"dwg").unwrap();
        let first = EditLease::acquire(&path).unwrap();
        assert!(matches!(
            EditLease::acquire(&path),
            Err(EditLeaseError::Locked(_))
        ));
        drop(first);
        assert!(EditLease::acquire(&path).is_ok());
        let _ = std::fs::remove_file(sidecar_path(&path));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_lease_fingerprints_the_drawing_it_has_locked() {
        let path = unique_path("leased.dwg");
        std::fs::write(&path, b"drawing bytes").unwrap();
        let unlocked = FileFingerprint::capture(&path).unwrap();

        let mut lease = EditLease::acquire(&path).unwrap();
        let leased = lease
            .fingerprint()
            .expect("the lease handle is readable")
            .expect("the lease holds a drawing handle");
        assert_eq!(unlocked, leased);

        drop(lease);
        let _ = std::fs::remove_file(sidecar_path(&path));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_lease_lends_a_reader_for_the_drawing_it_has_locked() {
        let path = unique_path("leased_reader.dwg");
        std::fs::write(&path, b"drawing bytes").unwrap();

        let lease = EditLease::acquire(&path).unwrap();
        let mut reader = lease
            .reader()
            .expect("the lease handle is cloneable")
            .expect("the lease holds a drawing handle");
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        assert_eq!(b"drawing bytes".as_slice(), bytes.as_slice());

        drop(reader);
        drop(lease);
        let _ = std::fs::remove_file(sidecar_path(&path));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_replaced_path_no_longer_matches_the_lease() {
        let path = unique_path("identity.dwg");
        let replacement = unique_path("replacement.dwg");
        std::fs::write(&path, b"old").unwrap();
        std::fs::write(&replacement, b"new").unwrap();

        let lease = EditLease::acquire(&path).unwrap();
        let reader = lease
            .reader()
            .unwrap()
            .expect("the lease holds a drawing handle");
        std::fs::remove_file(&path).unwrap();
        std::fs::rename(&replacement, &path).unwrap();
        assert!(!path_matches_file(&path, &reader).unwrap());

        drop(reader);
        drop(lease);
        let _ = std::fs::remove_file(sidecar_path(&path));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn checked_refresh_same_inode_does_not_conflict_with_its_own_lock() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("same.dwg");
        std::fs::write(&path, b"original drawing").unwrap();
        let mut lease = EditLease::acquire(&path).unwrap();
        let mut observer = lease.reader().unwrap().expect("native fixture drawing lock");
        observer.seek(SeekFrom::Start(3)).unwrap();
        let expected = FileFingerprint::capture(&path).unwrap();
        let warning = lease.platform_warning.clone();
        let mut called = false;
        lease.refresh_drawing_lock_checked(&path, |file| {
            called = true;
            let file = file.expect("same descriptor stays locked");
            assert!(path_matches_file(&path, file).unwrap());
            assert_eq!(FileFingerprint::capture_from(file).unwrap(), expected);
            file.seek(SeekFrom::End(0)).unwrap();
            Ok(())
        }).unwrap();
        assert!(called);
        assert_eq!(observer.stream_position().unwrap(), 3);
        assert_eq!(lease.platform_warning, warning);
        assert!(lease.owns_lock_for_path(&path).unwrap());
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))));
    }

    #[test]
    fn checked_refresh_rejection_keeps_previous_descriptor_sidecar_warning_and_cursor() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("rejected.dwg");
        let replacement = scratch.path().join("replacement.dwg");
        std::fs::write(&path, b"original drawing").unwrap();
        let mut lease = EditLease::acquire(&path).unwrap();
        let mut observer = lease.reader().unwrap().expect("original descriptor");
        let expected_old = FileFingerprint::capture_from(&mut observer).unwrap();
        observer.seek(SeekFrom::Start(2)).unwrap();
        // Warning is metadata only; exclusion and both files are real.
        lease.platform_warning = Some("prior warning fixture".to_string());
        let warning = lease.platform_warning.clone();
        let lock_path = lease.lock_path.clone();
        std::fs::write(&replacement, b"replacement drawing").unwrap();
        crate::io::replace_save_file(&replacement, &path, false).unwrap();
        let error = lease.refresh_drawing_lock_checked(&path, |file| {
            let file = file.expect("candidate descriptor");
            assert!(path_matches_file(&path, file).unwrap());
            assert_ne!(FileFingerprint::capture_from(file).unwrap(), expected_old);
            Err(EditLeaseError::Unavailable("validator deliberately refuses new content".into()))
        }).unwrap_err();
        assert!(error.to_string().contains("validator deliberately refuses"));
        assert_eq!(lease.lock_path, lock_path);
        assert_eq!(lease.platform_warning, warning);
        assert_eq!(observer.stream_position().unwrap(), 2);
        let mut retained = lease.reader().unwrap().expect("old descriptor retained");
        assert!(!path_matches_file(&path, &retained).unwrap());
        assert_eq!(FileFingerprint::capture_from(&mut retained).unwrap(), expected_old);
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))),
            "sidecar exclusion must survive validator failure");
        let candidate = acquire_drawing_lock(&path).expect("rejected candidate lock released");
        drop(candidate);
    }

    #[test]
    fn checked_refresh_adopts_only_the_validated_replacement() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("accepted.dwg");
        let replacement = scratch.path().join("replacement.dwg");
        std::fs::write(&path, b"old drawing").unwrap();
        let mut lease = EditLease::acquire(&path).unwrap();
        let old = lease.reader().unwrap().expect("original descriptor");
        let lock_path = lease.lock_path.clone();
        std::fs::write(&replacement, b"observed new drawing").unwrap();
        crate::io::replace_save_file(&replacement, &path, false).unwrap();
        let mut observed = File::open(&path).unwrap();
        let expected = FileFingerprint::capture_from(&mut observed).unwrap();
        let mut validated = false;
        lease.refresh_drawing_lock_checked(&path, |file| {
            let file = file.expect("replacement descriptor");
            assert!(path_matches_file(&path, file).unwrap());
            assert_eq!(FileFingerprint::capture_from(file).unwrap(), expected);
            validated = true;
            Ok(())
        }).unwrap();
        assert!(validated);
        assert!(!path_matches_file(&path, &old).unwrap());
        let mut current = lease.reader().unwrap().expect("validated descriptor committed");
        assert!(path_matches_file(&path, &current).unwrap());
        assert_eq!(FileFingerprint::capture_from(&mut current).unwrap(), expected);
        assert_eq!(lease.lock_path, lock_path);
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))));
    }

    #[test]
    fn checked_refresh_refuses_another_origin_without_mutating_the_lease() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("owned.dwg");
        let other = scratch.path().join("other.dwg");
        std::fs::write(&path, b"owned drawing").unwrap();
        std::fs::write(&other, b"other drawing").unwrap();
        let mut lease = EditLease::acquire(&path).unwrap();
        lease.platform_warning = Some("prior origin warning".to_string());
        let warning = lease.platform_warning.clone();
        let expected = lease.fingerprint().unwrap().unwrap();
        let lock_path = lease.lock_path.clone();
        assert!(lease.owns_lock_for_path(&path).unwrap());
        assert!(!lease.owns_lock_for_path(&other).unwrap());
        let mut called = false;
        assert!(lease.refresh_drawing_lock_checked(&other, |_| {
            called = true;
            Ok(())
        }).is_err());
        assert!(!called, "wrong-origin candidate must not reach validation");
        assert_eq!(lease.lock_path, lock_path);
        assert_eq!(lease.platform_warning, warning);
        assert_eq!(lease.fingerprint().unwrap().unwrap(), expected);
        assert!(path_matches_file(&path, &lease.reader().unwrap().unwrap()).unwrap());
        let independent = EditLease::acquire(&other).expect("other origin was not locked");
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))));
        drop(independent);
    }

    #[test]
    fn io_exclusion_keeps_origin_locked_after_editor_drop() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("editor-gone.dwg");
        std::fs::write(&path, b"original bytes").unwrap();
        let editor = EditLease::acquire(&path).unwrap();
        let sidecar = editor.lock_path().to_path_buf();
        let io = editor.retain_for_io();
        drop(editor); // Also closes the drawing FD: only sidecar can block now.
        assert!(sidecar.exists());
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))));
        assert_eq!(std::fs::read(&path).unwrap().as_slice(), &b"original bytes"[..]);
        drop(io);
        assert!(!sidecar.exists(), "last owner removes the original lock name");
        let next = EditLease::acquire(&path).expect("IO guard released the origin");
        drop(next);
    }

    #[test]
    fn io_exclusions_for_different_origins_are_independent() {
        let scratch = tempfile::tempdir().unwrap();
        let a = scratch.path().join("origin-a.dwg");
        let b = scratch.path().join("origin-b.dwg");
        std::fs::write(&a, b"A").unwrap();
        std::fs::write(&b, b"B").unwrap();
        let editor_a = EditLease::acquire(&a).unwrap();
        let editor_b = EditLease::acquire(&b).expect("A does not exclude another origin B");
        let io_a = editor_a.retain_for_io();
        let io_b = editor_b.retain_for_io();
        drop(editor_a);
        drop(editor_b);
        assert!(matches!(EditLease::acquire(&a), Err(EditLeaseError::Locked(_))));
        assert!(matches!(EditLease::acquire(&b), Err(EditLeaseError::Locked(_))));
        drop(io_a);
        let next_a = EditLease::acquire(&a).expect("A released independently");
        assert!(matches!(EditLease::acquire(&b), Err(EditLeaseError::Locked(_))));
        drop(io_b);
        let next_b = EditLease::acquire(&b).expect("B released only by its own owner");
        assert_eq!(std::fs::read(&a).unwrap().as_slice(), &b"A"[..]);
        assert_eq!(std::fs::read(&b).unwrap().as_slice(), &b"B"[..]);
        drop((next_a, next_b));
    }

    #[test]
    fn io_exclusion_releases_only_after_the_last_resource_owner() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("last-owner.dwg");
        std::fs::write(&path, b"drawing").unwrap();
        let editor = EditLease::acquire(&path).unwrap();
        let sidecar = editor.lock_path().to_path_buf();
        let first_work = editor.retain_for_io();
        let second_work = editor.retain_for_io();
        drop(editor);
        drop(first_work);
        assert!(sidecar.exists());
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))));
        drop(second_work);
        assert!(!sidecar.exists());
        let editor = EditLease::acquire(&path).unwrap();
        let work = editor.retain_for_io();
        drop(work);
        assert!(matches!(EditLease::acquire(&path), Err(EditLeaseError::Locked(_))),
            "returning a job must not drop the editor's exclusion");
        drop(editor);
        assert!(!sidecar.exists());
        let next = EditLease::acquire(&path).unwrap();
        drop(next);
    }

    #[test]
    fn io_exclusion_drops_after_work_error_or_thread_unwind() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("failed-work.dwg");
        std::fs::write(&path, b"drawing").unwrap();
        for unwind in [false, true] {
            let editor = EditLease::acquire(&path).unwrap();
            let sidecar = editor.lock_path().to_path_buf();
            let io = editor.retain_for_io();
            drop(editor);
            let worker_path = path.clone();
            let worker = std::thread::spawn(move || -> Result<(), &'static str> {
                let io = io; // Owned by physical thread, not its JoinHandle.
                assert!(matches!(EditLease::acquire(&worker_path), Err(EditLeaseError::Locked(_))));
                if unwind { panic!("intentional IO-resource fixture unwind"); }
                let result = Err("intentional IO-resource fixture error");
                drop(io);
                result
            });
            let result = worker.join();
            if unwind {
                let payload = result.expect_err("fixture deliberately unwound");
                let message = payload.downcast_ref::<&str>().copied()
                    .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
                assert_eq!(message, Some("intentional IO-resource fixture unwind"),
                    "an earlier assertion failure must not count as the intended unwind");
            } else {
                assert!(matches!(result, Ok(Err("intentional IO-resource fixture error"))));
            }
            assert!(!sidecar.exists());
            let next = EditLease::acquire(&path).expect("finished work released its last resource");
            drop(next);
        }
    }

    #[test]
    fn fingerprint_accepts_modification_time_cut_to_whole_seconds() {
        use std::time::Duration;
        let path = unique_path("fingerprint-seconds.dwg");
        std::fs::write(&path, b"abcd").unwrap();
        let file = OpenOptions::new().write(true).open(&path).unwrap();
        let stamp = UNIX_EPOCH + Duration::new(1_795_727_405, 123_456_789);
        file.set_modified(stamp).unwrap();
        let saved = FileFingerprint::capture(&path).unwrap();
        // What a sync client writes back after uploading the unchanged file.
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1_795_727_405))
            .unwrap();
        assert_eq!(saved, FileFingerprint::capture(&path).unwrap());
        // Another second, or another sub-second time, is a change (500 ns:
        // NTFS keeps file times in 100 ns steps).
        file.set_modified(UNIX_EPOCH + Duration::from_secs(1_795_727_406))
            .unwrap();
        assert_ne!(saved, FileFingerprint::capture(&path).unwrap());
        file.set_modified(UNIX_EPOCH + Duration::new(1_795_727_405, 500))
            .unwrap();
        assert_ne!(saved, FileFingerprint::capture(&path).unwrap());
        drop(file);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn fingerprint_detects_same_size_content_change() {
        let path = unique_path("fingerprint.dwg");
        std::fs::write(&path, b"abcd").unwrap();
        let before = FileFingerprint::capture(&path).unwrap();
        std::fs::write(&path, b"abce").unwrap();
        let after = FileFingerprint::capture(&path).unwrap();
        assert_ne!(before, after);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn checked_io_origin_refuses_another_destination_without_taking_its_reader() {
        let scratch = tempfile::tempdir().unwrap();
        let b = scratch.path().join("b.dwg");
        let d = scratch.path().join("d.dwg");
        std::fs::write(&b, b"adopted B").unwrap();
        std::fs::write(&d, b"destination D").unwrap();
        let mut lease_d = EditLease::acquire(&d).unwrap();
        let expected_d = lease_d.fingerprint().unwrap();
        let warning = lease_d.platform_warning.clone();
        let sidecar = lease_d.lock_path().to_owned();
        let mut observer = lease_d.reader().unwrap().expect("real D descriptor");
        observer.seek(SeekFrom::Start(2)).unwrap();
        assert!(lease_d.validate_io_destination(&b).is_err());
        assert!(lease_d.retain_for_io_at(&b).is_err());
        assert_eq!(observer.stream_position().unwrap(), 2);
        assert!(lease_d.holds_drawing());
        assert!(path_matches_file(&d, &observer).unwrap());
        assert_eq!(lease_d.platform_warning, warning);
        assert_eq!(lease_d.lock_path(), sidecar);
        assert_eq!(lease_d.fingerprint().unwrap(), expected_d);
        assert!(matches!(EditLease::acquire(&d), Err(EditLeaseError::Locked(_))));
        let independent_b = EditLease::acquire(&b).expect("D never excludes B");
        drop(independent_b);
        let work_d = lease_d.retain_for_io_at(&d).unwrap();
        drop(observer);
        drop(lease_d);
        assert!(matches!(EditLease::acquire(&d), Err(EditLeaseError::Locked(_))));
        drop(work_d);
        let released_d = EditLease::acquire(&d).unwrap();
        drop(released_d);
    }

    #[test]
    fn checked_io_origin_accepts_a_new_filename_and_relative_parent_spelling() {
        let scratch = tempfile::tempdir().unwrap();
        let nested = scratch.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        let absolute = scratch.path().join("new.dwg");
        let spelling = nested.join("..").join("new.dwg");
        let editor = EditLease::acquire(&spelling).unwrap();
        assert!(!absolute.exists(), "checking a name must not create a drawing");
        editor.validate_io_destination(&absolute).unwrap();
        let cwd = std::fs::canonicalize(std::env::current_dir().unwrap()).unwrap();
        let destination = checked_destination_origin(&absolute).unwrap();
        let from: Vec<_> = cwd.components().collect();
        let to: Vec<_> = destination.components().collect();
        let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
        assert!(common > 0, "relative fixture requires the same filesystem root");
        let mut relative = PathBuf::new();
        for _ in common..from.len() { relative.push(".."); }
        for part in &to[common..] { relative.push(part.as_os_str()); }
        assert!(!relative.is_absolute());
        let work = editor.retain_for_io_at(&relative).unwrap();
        drop(editor);
        assert!(matches!(EditLease::acquire(&absolute), Err(EditLeaseError::Locked(_))));
        drop(work);
        let next = EditLease::acquire(&absolute).unwrap();
        drop(next);
        assert!(!absolute.exists());
    }

    #[test]
    fn checked_io_origin_reports_resolution_failure_and_preserves_the_owned_origin() {
        let scratch = tempfile::tempdir().unwrap();
        let b = scratch.path().join("b.dwg");
        std::fs::write(&b, b"B").unwrap();
        let editor = EditLease::acquire(&b).unwrap();
        let missing_parent = scratch.path().join("absent").join("new.dwg");
        let error = editor.retain_for_io_at(&missing_parent).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        editor.validate_io_destination(&b).unwrap();
        assert!(matches!(EditLease::acquire(&b), Err(EditLeaseError::Locked(_))));
    }

    #[cfg(unix)]
    #[test]
    fn checked_io_origin_distinguishes_canonical_alias_hardlink_and_dangling_symlink() {
        use std::os::unix::fs::symlink;
        let scratch = tempfile::tempdir().unwrap();
        let b = scratch.path().join("b.dwg");
        let alias = scratch.path().join("alias.dwg");
        let hard = scratch.path().join("hard.dwg");
        let dangling = scratch.path().join("dangling.dwg");
        std::fs::write(&b, b"B").unwrap();
        symlink(&b, &alias).unwrap();
        std::fs::hard_link(&b, &hard).unwrap();
        symlink(scratch.path().join("absent.dwg"), &dangling).unwrap();
        let editor = EditLease::acquire(&b).unwrap();
        editor.validate_io_destination(&alias).unwrap();
        assert!(editor.validate_io_destination(&hard).is_err(),
            "same drawing inode does not imply the same sidecar origin");
        assert!(editor.validate_io_destination(&dangling).is_err());
        assert!(matches!(EditLease::acquire(&b), Err(EditLeaseError::Locked(_))));
    }

    #[test]
    fn native_replace_preflight_accepts_regular_or_new_and_reports_missing_parent() {
        let scratch = tempfile::tempdir().unwrap();
        let regular = scratch.path().join("regular.dwg");
        let new = scratch.path().join("new.dwg");
        let absent_parent = scratch.path().join("absent").join("new.dwg");
        std::fs::write(&regular, b"fixture material").unwrap();
        validate_native_replace_entry(&regular).unwrap();
        validate_native_replace_entry(&new).unwrap();
        assert!(!new.exists(), "preflight must not create the drawing");
        let error = validate_native_replace_entry(&absent_parent).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        assert!(error.to_string().contains("Native Save-As destination preflight"));
        assert!(validate_native_replace_entry(scratch.path()).is_err());
        assert_eq!(std::fs::read(&regular).unwrap(), b"fixture material");
    }

    #[cfg(unix)]
    #[test]
    fn native_replace_preflight_refuses_existing_and_dangling_final_links_without_touching_them() {
        use std::os::unix::fs::{symlink, MetadataExt};
        let scratch = tempfile::tempdir().unwrap();
        let target = scratch.path().join("e.dwg");
        let link = scratch.path().join("d.dwg");
        let dangling = scratch.path().join("dangling.dwg");
        std::fs::write(&target, b"E bytes").unwrap();
        symlink(&target, &link).unwrap();
        symlink(scratch.path().join("absent.dwg"), &dangling).unwrap();
        let inode = std::fs::symlink_metadata(&link).unwrap().ino();
        for path in [&link, &dangling] {
            let read_link = std::fs::read_link(path).unwrap();
            let error = validate_native_replace_entry(path).unwrap_err();
            assert!(error.to_string().contains("Native Save-As destination preflight"));
            assert!(error.to_string().contains("Final alias/reparse"));
            assert_eq!(std::fs::read_link(path).unwrap(), read_link);
        }
        assert_eq!(std::fs::symlink_metadata(&link).unwrap().ino(), inode);
        assert_eq!(std::fs::read(&target).unwrap(), b"E bytes");
        // The canonical resource API has a different, still-valid contract.
        let lease_e = EditLease::acquire(&target).unwrap();
        lease_e.validate_io_destination(&link).unwrap();
        assert!(lease_e.retain_for_io_at(&link).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn native_replace_preflight_allows_parent_alias_and_distinct_hardlink_entry() {
        use std::os::unix::fs::{symlink, MetadataExt};
        let scratch = tempfile::tempdir().unwrap();
        let real = scratch.path().join("real");
        let parent = scratch.path().join("parent-alias");
        std::fs::create_dir(&real).unwrap();
        symlink(&real, &parent).unwrap();
        let target = real.join("e.dwg");
        let hard = real.join("hard.dwg");
        std::fs::write(&target, b"same inode").unwrap();
        std::fs::hard_link(&target, &hard).unwrap();
        assert_eq!(std::fs::metadata(&target).unwrap().ino(), std::fs::metadata(&hard).unwrap().ino());
        validate_native_replace_entry(&parent.join("e.dwg")).unwrap();
        validate_native_replace_entry(&parent.join("new.dwg")).unwrap();
        validate_native_replace_entry(&hard).unwrap();
        assert_eq!(std::fs::read_link(&parent).unwrap(), real);
        assert_eq!(std::fs::read(&target).unwrap(), b"same inode");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn native_replace_preflight_refuses_a_final_windows_reparse_point() {
        let scratch = tempfile::tempdir().unwrap();
        let target = scratch.path().join("e.dwg");
        let link = scratch.path().join("d.dwg");
        std::fs::write(&target, b"E bytes").unwrap();
        std::os::windows::fs::symlink_file(&target, &link)
            .expect("fixture requires Windows permission to create its own symlink");
        let before = std::fs::read_link(&link).unwrap();
        let error = validate_native_replace_entry(&link).unwrap_err();
        assert!(error.to_string().contains("Native Save-As destination preflight"));
        assert!(error.to_string().contains("Final alias/reparse"));
        assert_eq!(std::fs::read_link(&link).unwrap(), before);
        assert_eq!(std::fs::read(&target).unwrap(), b"E bytes");
    }
}
