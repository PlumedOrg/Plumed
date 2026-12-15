//! Plumed fork: files an administrator puts in a machine-wide folder to set up
//! Plumed for every user of a computer (hospital deployments). Only files an
//! ordinary user cannot have written are trusted, so that on a shared
//! workstation one user cannot plant settings for the others.

use std::path::{Path, PathBuf};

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

/// Largest administrator file read, so a huge file cannot fill the memory.
pub const MAX_FILE_SIZE: u64 = 10 * 1024 * 1024;

/// Reads `path` if it is a trusted administrator file. `Ok(None)` when it does
/// not exist (nothing configured), `Err` when it exists but is refused.
pub fn read_trusted(path: &Path) -> Result<Option<String>, String> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    }
    check_trusted(path)?;
    if let Some(parent) = path.parent() {
        check_trusted(parent)?;
    }
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    if size > MAX_FILE_SIZE {
        return Err(format!(
            "{} is larger than {MAX_FILE_SIZE} bytes",
            path.display()
        ));
    }
    std::fs::read_to_string(path)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Unix: owned by root, not a symlink, not writable by the group or others.
#[cfg(unix)]
fn check_trusted(path: &Path) -> Result<(), String> {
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

/// Windows: owned by the Administrators group or SYSTEM, which is what an
/// elevated prompt or a deployment tool gives a new file. A user can create
/// folders in `%ProgramData%`, but they are then owned by that user.
/// TODO: never run on Windows (only checked with clippy); the access list is
/// not inspected, so an administrator granting users write access to the
/// file would still have it trusted.
#[cfg(windows)]
fn check_trusted(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        IsWellKnownSid, WinBuiltinAdministratorsSid, WinLocalSystemSid, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID,
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut owner: PSID = std::ptr::null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
    // SAFETY: `wide` is NUL terminated and outlives the call; the out pointers
    // are valid; `descriptor` is freed with LocalFree as documented, after the
    // last use of `owner`, which points into it.
    let trusted = unsafe {
        let status = GetNamedSecurityInfoW(
            wide.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        );
        if status != ERROR_SUCCESS {
            return Err(format!(
                "{}: cannot read its owner (error {status})",
                path.display()
            ));
        }
        let trusted = IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0
            || IsWellKnownSid(owner, WinLocalSystemSid) != 0;
        LocalFree(descriptor);
        trusted
    };
    if trusted {
        Ok(())
    } else {
        Err(format!(
            "{} is not owned by Administrators or SYSTEM",
            path.display()
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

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
        let err = read_trusted(&file).unwrap_err();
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
}
