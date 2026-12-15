//! Plumed fork: checks of a Windows file's owner and access list (DACL), on the
//! raw bytes Windows returns, so the logic is tested on every OS. An
//! administrator file is trusted only when no ordinary user could have written
//! it nor can change it.

use std::fmt::Write;

/// Owners an ordinary user cannot give a file: SYSTEM, Administrators and
/// TrustedInstaller.
const TRUSTED_OWNERS: [&str; 3] = [
    "S-1-5-18",
    "S-1-5-32-544",
    "S-1-5-80-956008885-3418522649-1831038044-1851596844-3059025434",
];

/// CREATOR OWNER and OWNER RIGHTS: their entries apply to the owner, which
/// `check_owner` already requires to be trusted.
const OWNER_ALIASES: [&str; 2] = ["S-1-3-0", "S-1-3-4"];

const FILE_WRITE_DATA: u32 = 0x2;
const FILE_APPEND_DATA: u32 = 0x4;
const FILE_DELETE_CHILD: u32 = 0x40;
const DELETE: u32 = 0x1_0000;
const WRITE_DAC: u32 = 0x4_0000;
const WRITE_OWNER: u32 = 0x8_0000;
const GENERIC_ALL: u32 = 0x1000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

/// Rights letting someone change a file's content, replace it or its rights.
const FILE_WRITES: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;

/// Rights letting someone replace a file inside a folder. Creating files is
/// not one: Users may on ProgramData, and a file a user creates is owned by
/// that user, so it is refused anyway.
const FOLDER_WRITES: u32 = FILE_DELETE_CHILD | DELETE | WRITE_DAC | WRITE_OWNER | GENERIC_ALL;

const ACCESS_ALLOWED: u8 = 0;
const ACCESS_ALLOWED_COMPOUND: u8 = 4;
const ACCESS_ALLOWED_OBJECT: u8 = 5;
const ACCESS_ALLOWED_CALLBACK: u8 = 9;
const ACCESS_ALLOWED_CALLBACK_OBJECT: u8 = 11;
const INHERIT_ONLY: u8 = 0x08;

/// `S-1-5-18` form of the SID at the start of `bytes`, and its length.
fn sid_string(bytes: &[u8]) -> Option<(String, usize)> {
    let revision = *bytes.first()?;
    let count = usize::from(*bytes.get(1)?);
    let len = 8 + 4 * count;
    let authority = bytes
        .get(2..8)?
        .iter()
        .fold(0u64, |acc, b| (acc << 8) | u64::from(*b));
    let mut text = format!("S-{revision}-{authority}");
    for chunk in bytes.get(8..len)?.as_chunks::<4>().0 {
        let sub = u32::from_le_bytes(*chunk);
        let _ = write!(text, "-{sub}");
    }
    Some((text, len))
}

/// The owner must be SYSTEM, Administrators or TrustedInstaller.
pub fn check_owner(owner: &[u8]) -> Result<(), String> {
    let (sid, _) = sid_string(owner).ok_or("has an unreadable owner")?;
    if TRUSTED_OWNERS.contains(&sid.as_str()) {
        Ok(())
    } else {
        Err(format!(
            "is owned by {sid}, not by Administrators or SYSTEM"
        ))
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes([
        *bytes.get(at)?,
        *bytes.get(at + 1)?,
    ])))
}

/// No one but a trusted owner may change the file (or replace files in the
/// folder). `None` is a NULL DACL, which grants everything to everyone.
pub fn check_dacl(dacl: Option<&[u8]>, is_dir: bool) -> Result<(), String> {
    const MALFORMED: &str = "has a malformed access list";
    let dacl = dacl.ok_or("has no access list, so everyone may change it")?;
    let size = u16_at(dacl, 2).ok_or(MALFORMED)?;
    let count = u16_at(dacl, 4).ok_or(MALFORMED)?;
    let mut rest = dacl.get(8..size).ok_or(MALFORMED)?;
    let dangerous = if is_dir { FOLDER_WRITES } else { FILE_WRITES };
    for _ in 0..count {
        let kind = *rest.first().ok_or(MALFORMED)?;
        let flags = *rest.get(1).ok_or(MALFORMED)?;
        let ace_size = u16_at(rest, 2).ok_or(MALFORMED)?;
        if ace_size < 4 {
            return Err(MALFORMED.into());
        }
        let ace = rest.get(..ace_size).ok_or(MALFORMED)?;
        rest = &rest[ace_size..];
        if flags & INHERIT_ONLY != 0 {
            continue;
        }
        match kind {
            ACCESS_ALLOWED | ACCESS_ALLOWED_CALLBACK => {
                let mask = ace.get(4..8).ok_or(MALFORMED)?;
                let mask = u32::from_le_bytes([mask[0], mask[1], mask[2], mask[3]]);
                let (sid, _) = sid_string(ace.get(8..).ok_or(MALFORMED)?).ok_or(MALFORMED)?;
                let trusted =
                    TRUSTED_OWNERS.contains(&sid.as_str()) || OWNER_ALIASES.contains(&sid.as_str());
                if mask & dangerous != 0 && !trusted {
                    return Err(format!("lets {sid} change it (access mask {mask:#x})"));
                }
            }
            ACCESS_ALLOWED_COMPOUND | ACCESS_ALLOWED_OBJECT | ACCESS_ALLOWED_CALLBACK_OBJECT => {
                return Err(format!(
                    "has an access entry of type {kind} Plumed cannot check"
                ));
            }
            // Denied, audit and label entries never grant anything.
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sid(authority: u8, subs: &[u32]) -> Vec<u8> {
        let mut bytes = vec![1, subs.len() as u8, 0, 0, 0, 0, 0, authority];
        for sub in subs {
            bytes.extend_from_slice(&sub.to_le_bytes());
        }
        bytes
    }

    fn system() -> Vec<u8> {
        sid(5, &[18])
    }
    fn admins() -> Vec<u8> {
        sid(5, &[32, 544])
    }
    fn users() -> Vec<u8> {
        sid(5, &[32, 545])
    }

    fn ace(kind: u8, flags: u8, mask: u32, sid: &[u8]) -> Vec<u8> {
        let size = (8 + sid.len()) as u16;
        let mut bytes = vec![kind, flags];
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&mask.to_le_bytes());
        bytes.extend_from_slice(sid);
        bytes
    }

    fn acl(aces: &[Vec<u8>]) -> Vec<u8> {
        let body: Vec<u8> = aces.concat();
        let size = (8 + body.len()) as u16;
        let mut bytes = vec![2, 0];
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&(aces.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(&body);
        bytes
    }

    /// SYSTEM and Administrators full control, Users read and execute: what a
    /// file an administrator writes in ProgramData usually gets.
    fn program_data(extra: Vec<u8>) -> Vec<u8> {
        acl(&[
            ace(0, 0, 0x1f01ff, &system()),
            ace(0, 0, 0x1f01ff, &admins()),
            ace(0, 0, 0x1200a9, &users()),
            extra,
        ])
    }

    #[test]
    fn sids_print_like_windows() {
        assert_eq!(sid_string(&system()), Some(("S-1-5-18".into(), 12)));
        assert_eq!(sid_string(&admins()), Some(("S-1-5-32-544".into(), 16)));
        assert_eq!(sid_string(&admins()[..10]), None);
    }

    #[test]
    fn only_trusted_owners_pass() {
        assert_eq!(check_owner(&system()), Ok(()));
        assert_eq!(check_owner(&admins()), Ok(()));
        let installer = sid(
            5,
            &[
                80, 956008885, 3418522649, 1831038044, 1851596844, 3059025434,
            ],
        );
        assert_eq!(check_owner(&installer), Ok(()));
        assert!(check_owner(&users()).unwrap_err().contains("S-1-5-32-545"));
        assert_eq!(
            check_owner(&[1, 2, 0]),
            Err("has an unreadable owner".into())
        );
    }

    #[test]
    fn a_usual_program_data_file_passes() {
        let dacl = acl(&[
            ace(0, 0, 0x1f01ff, &system()),
            ace(0, 0, 0x1f01ff, &admins()),
            ace(0, 0, 0x1200a9, &users()),
        ]);
        assert_eq!(check_dacl(Some(&dacl), false), Ok(()));
        assert_eq!(check_dacl(Some(&dacl), true), Ok(()));
    }

    #[test]
    fn a_user_who_can_change_a_file_is_refused() {
        for mask in [FILE_WRITE_DATA, DELETE, WRITE_DAC, GENERIC_ALL] {
            let dacl = program_data(ace(0, 0, mask, &users()));
            let error = check_dacl(Some(&dacl), false).unwrap_err();
            assert!(error.contains("S-1-5-32-545"), "{error}");
        }
        let authenticated = sid(5, &[11]);
        let dacl = program_data(ace(0, 0, 0x1301bf, &authenticated));
        assert!(check_dacl(Some(&dacl), false).is_err());
    }

    #[test]
    fn users_may_create_files_in_the_folder_but_not_replace_them() {
        let create = program_data(ace(0, 0, FILE_WRITE_DATA | FILE_APPEND_DATA, &users()));
        assert_eq!(check_dacl(Some(&create), true), Ok(()));
        let replace = program_data(ace(0, 0, FILE_DELETE_CHILD, &users()));
        assert!(check_dacl(Some(&replace), true).is_err());
    }

    #[test]
    fn entries_that_grant_nothing_here_are_skipped() {
        let inherit_only = program_data(ace(0, INHERIT_ONLY, 0x1f01ff, &users()));
        assert_eq!(check_dacl(Some(&inherit_only), false), Ok(()));
        let denied = program_data(ace(1, 0, 0x1f01ff, &users()));
        assert_eq!(check_dacl(Some(&denied), false), Ok(()));
        let creator_owner = program_data(ace(0, 0, 0x1f01ff, &sid(3, &[0])));
        assert_eq!(check_dacl(Some(&creator_owner), false), Ok(()));
    }

    #[test]
    fn unusual_access_lists_are_refused() {
        assert!(check_dacl(None, false).unwrap_err().contains("everyone"));
        let mut wrong_count = program_data(ace(1, 0, 0, &users()));
        wrong_count[4] = 9;
        assert_eq!(
            check_dacl(Some(&wrong_count), false),
            Err("has a malformed access list".into())
        );
        let object = program_data(ace(5, 0, 0x1200a9, &users()));
        assert!(check_dacl(Some(&object), false)
            .unwrap_err()
            .contains("type 5"));
        assert!(check_dacl(Some(&[2, 0]), false).is_err());
    }
}
