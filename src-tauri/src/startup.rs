//! "Start with Windows": only the helper starts, with no window, so games
//! opened without Atelier are counted too. Windows' own list of startup
//! programs is the only place this is kept, because the user can also change
//! it there or in Task Manager.

use atelier_core::detect::registry::{self, Root};
use atelier_core::paths;

use crate::helper;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager notes what the user turned off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Also in installer.nsh, which removes it.
const NAME: &str = "Atelier";

pub fn is_on() -> bool {
    registry::text(Root::CurrentUser, RUN, Some(NAME)).is_some()
        && !turned_off(registry::bytes(Root::CurrentUser, APPROVED, NAME).as_deref())
}

/// Task Manager writes an odd first number for "off" and an even one for "on".
fn turned_off(approved: Option<&[u8]>) -> bool {
    approved
        .and_then(<[u8]>::first)
        .is_some_and(|state| state % 2 == 1)
}

pub fn set(on: bool) -> Result<(), String> {
    let done = if on {
        if paths::is_development() || paths::test_dir().is_some() {
            return Err("Only the installed Atelier can start with Windows.".into());
        }
        let program = helper::program()
            .map_err(|error| format!("Atelier’s own folder wasn’t found: {error}"))?;
        // The user is asking for it here, which undoes an earlier "off" in
        // Task Manager.
        registry::remove(Root::CurrentUser, APPROVED, NAME);
        registry::set_text(
            Root::CurrentUser,
            RUN,
            NAME,
            &format!("\"{}\"", program.display()),
        )
    } else {
        registry::remove(Root::CurrentUser, RUN, NAME)
    };
    if done {
        Ok(())
    } else {
        Err("Windows didn’t allow changing what starts with it.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_what_task_manager_says() {
        assert!(!turned_off(None), "never touched there");
        assert!(!turned_off(Some(&[2, 0, 0, 0])));
        assert!(turned_off(Some(&[3, 0, 0, 0, 0x43, 0x01])));
        assert!(!turned_off(Some(&[])));
    }

    #[test]
    fn a_development_copy_never_starts_with_windows() {
        assert!(set(true).is_err());
    }

    #[test]
    fn the_uninstaller_removes_the_same_name() {
        let installer = include_str!("../installer.nsh");
        assert!(installer.contains(&format!("\"{NAME}\"")));
        assert!(installer.contains(RUN));
    }
}
