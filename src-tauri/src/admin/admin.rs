//! Plumed fork: files an administrator puts in a machine-wide folder to set up
//! Plumed for every user of a computer (hospital deployments). Only files an
//! ordinary user cannot have written are trusted, so that on a shared
//! workstation one user cannot plant settings for the others.

use std::path::{Path, PathBuf};

#[cfg(windows)]
use super::acl;

/// Machine-wide folder an administrator writes: `%ProgramData%\Plumed` on
/// Windows, `/Library/Application Support/Plumed` on macOS, `/etc/plumed`
/// elsewhere. No override, on purpose: a user could point it elsewhere.
pub fn machine_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("PROGRAMDATA").map(|dir| PathBuf::from(dir).join("Plumed"))
    }
    #[cfg(target_os = "macos")]
    {
        Some(PathBuf::from("/Library/Application Support/Plumed"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Some(PathBuf::from("/etc/plumed"))
    }
}

/// Problems with the administrator's setup (unreadable or ignored file,
/// ignored key, refused folder or icon), each logged and kept for the run so
/// `GET /api/health` and Settings > General list them: an administrator sees
/// them without reading every user's log.
static PROBLEMS: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());

/// Logs `message` at `level` and keeps it (once) in [`problems`].
pub fn report(level: log::Level, message: impl Into<String>) {
    let message = message.into();
    log::log!(level, "{message}");
    let mut problems = PROBLEMS.lock();
    if !problems.contains(&message) {
        problems.push(message);
    }
}

/// The problems reported so far this run, oldest first.
pub fn problems() -> Vec<String> {
    PROBLEMS.lock().clone()
}

/// Largest administrator file read, so a huge file cannot fill the memory.
pub const MAX_FILE_SIZE: u64 = 10 * 1024 * 1024;

/// Why an administrator file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminFileError {
    /// The file or its folder could have been written by an ordinary user:
    /// ignore it, as if it did not exist.
    Untrusted(String),
    /// The administrator wrote it, but it cannot be read (too large, not
    /// UTF-8, I/O error): callers that lock features must fail closed.
    Unreadable(String),
}

impl std::fmt::Display for AdminFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Untrusted(e) | Self::Unreadable(e) => f.write_str(e),
        }
    }
}

/// Reads `path` if it is a trusted administrator file. `Ok(None)` when it does
/// not exist (nothing configured).
pub fn read_trusted(path: &Path) -> Result<Option<String>, AdminFileError> {
    read_with(path, check_trusted)
}

/// `read_trusted` with the trust check passed in, so tests can trust the
/// current user instead of root. The folder is checked before anything else
/// is concluded about the file, so a folder an ordinary user created cannot
/// make an unreadable file count as the administrator's.
fn read_with(
    path: &Path,
    check: impl Fn(&Path) -> Result<(), String>,
) -> Result<Option<String>, AdminFileError> {
    let unreadable =
        |e: std::io::Error| AdminFileError::Unreadable(format!("{}: {e}", path.display()));
    let metadata = match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        other => other,
    };
    if let Some(parent) = path.parent() {
        check(parent).map_err(AdminFileError::Untrusted)?;
    }
    metadata.map_err(unreadable)?;
    check(path).map_err(AdminFileError::Untrusted)?;
    let size = std::fs::metadata(path).map_err(unreadable)?.len();
    if size > MAX_FILE_SIZE {
        return Err(AdminFileError::Unreadable(format!(
            "{} is larger than {MAX_FILE_SIZE} bytes",
            path.display()
        )));
    }
    std::fs::read_to_string(path).map(Some).map_err(unreadable)
}

/// Unix: owned by root, not a symlink, not writable by the group or others.
#[cfg(unix)]
pub(crate) fn check_trusted(path: &Path) -> Result<(), String> {
    check_owned_by(path, 0)
}

#[cfg(unix)]
fn check_owned_by(path: &Path, uid: u32) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{} is a symbolic link", path.display()));
    }
    if meta.uid() != uid {
        return Err(format!("{} is not owned by root", path.display()));
    }
    if meta.mode() & 0o022 != 0 {
        return Err(format!(
            "{} is writable by its group or by other users",
            path.display()
        ));
    }
    Ok(())
}

/// Windows: owned by SYSTEM, the Administrators group or TrustedInstaller
/// (what an elevated prompt or a deployment tool gives a new file), not a
/// symbolic link or junction, and no write, delete or permission change right
/// for anyone else in its access list (`acl.rs`). A user can create folders in
/// `%ProgramData%`, but they are then owned by that user.
/// TODO: never run on Windows (only checked by the Windows CI build).
#[cfg(windows)]
pub(crate) fn check_trusted(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        GetLengthSid, ACL, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID,
    };
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

    let metadata =
        std::fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(format!(
            "{} is a symbolic link or a junction",
            path.display()
        ));
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut owner: PSID = std::ptr::null_mut();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: `wide` is NUL terminated and outlives the call; the out pointers
    // are valid; `owner` and `dacl` point into `descriptor`, so the slices
    // built from them are only used before `descriptor` is freed with
    // LocalFree as documented. Their lengths come from the SID and ACL
    // headers Windows filled in.
    let checked = unsafe {
        let status = GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            &mut dacl,
            std::ptr::null_mut(),
            &mut descriptor,
        );
        if status != ERROR_SUCCESS {
            return Err(format!(
                "{}: cannot read its owner and access list (error {status})",
                path.display()
            ));
        }
        let checked = if owner.is_null() {
            Err("has no owner".to_string())
        } else {
            let owner =
                std::slice::from_raw_parts(owner as *const u8, GetLengthSid(owner) as usize);
            let dacl = (!dacl.is_null())
                .then(|| std::slice::from_raw_parts(dacl as *const u8, (*dacl).AclSize as usize));
            acl::check_owner(owner).and_then(|()| acl::check_dacl(dacl, metadata.is_dir()))
        };
        LocalFree(descriptor);
        checked
    };
    checked.map_err(|e| format!("{} {e}", path.display()))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn each_problem_is_kept_once_in_order() {
        let first = format!("first {}", uuid::Uuid::new_v4());
        let second = format!("second {}", uuid::Uuid::new_v4());
        report(log::Level::Warn, first.clone());
        report(log::Level::Error, second.clone());
        report(log::Level::Warn, first.clone());
        let ours: Vec<String> = problems()
            .into_iter()
            .filter(|p| *p == first || *p == second)
            .collect();
        assert_eq!(ours, vec![first, second]);
    }

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plumed-admin-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    fn euid() -> u32 {
        // SAFETY: geteuid has no preconditions and cannot fail.
        unsafe { libc::geteuid() }
    }

    #[test]
    fn a_missing_file_means_nothing_to_do() {
        let dir = temp_dir();
        assert_eq!(read_trusted(&dir.join("preset.murmure")), Ok(None));
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn a_file_owned_by_a_user_is_refused() {
        if euid() == 0 {
            return;
        }
        let dir = temp_dir();
        let file = dir.join("preset.murmure");
        std::fs::write(&file, "{}").unwrap();
        let err = read_trusted(&file).unwrap_err().to_string();
        assert!(err.contains("not owned by root"), "{err}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn owner_and_permissions_are_checked() {
        let dir = temp_dir();
        let file = dir.join("preset.murmure");
        std::fs::write(&file, "{}").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(check_owned_by(&file, euid()), Ok(()));
        assert_eq!(check_owned_by(&dir, euid()), Ok(()));

        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
        assert!(check_owned_by(&file, euid())
            .unwrap_err()
            .contains("writable"));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o646)).unwrap();
        assert!(check_owned_by(&file, euid())
            .unwrap_err()
            .contains("writable"));

        let link = dir.join("link.murmure");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(check_owned_by(&link, euid())
            .unwrap_err()
            .contains("symbolic link"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn read_as_owner(path: &Path) -> Result<Option<String>, AdminFileError> {
        read_with(path, |p| check_owned_by(p, euid()))
    }

    #[test]
    fn a_trusted_file_is_read() {
        let dir = temp_dir();
        let file = dir.join("policy.json");
        std::fs::write(&file, "{}").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read_as_owner(&file), Ok(Some("{}".to_string())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_trusted_file_that_cannot_be_read_is_unreadable() {
        let dir = temp_dir();
        let big = dir.join("big.json");
        let f = std::fs::File::create(&big).unwrap();
        f.set_len(MAX_FILE_SIZE + 1).unwrap();
        std::fs::set_permissions(&big, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            read_as_owner(&big),
            Err(AdminFileError::Unreadable(_))
        ));

        let binary = dir.join("binary.json");
        std::fs::write(&binary, [0xff, 0xfe, 0x00]).unwrap();
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            read_as_owner(&binary),
            Err(AdminFileError::Unreadable(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_untrusted_file_or_folder_is_untrusted_even_when_unreadable() {
        let dir = temp_dir();
        let file = dir.join("policy.json");
        std::fs::write(&file, [0xff]).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
        assert!(matches!(
            read_as_owner(&file),
            Err(AdminFileError::Untrusted(_))
        ));

        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(matches!(
            read_as_owner(&file),
            Err(AdminFileError::Untrusted(_))
        ));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
