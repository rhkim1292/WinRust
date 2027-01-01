//! Windows' own swipes from the screen's edges, off while the bar takes them: the "Allow edge swipe" policy. Without it the shell
//! (Explorer, or ShellAppRuntime in its place) gets a finger at the edge before any window does, and opens Windows' search.
//! What the policy was before is kept under HKLM, where only an administrator writes, and comes back when the bar stops, with
//! `--restore` and when the setting is switched off.

use winrust_common::{proc, reg};

const KEY: &str = r"HKLM\SOFTWARE\Policies\Microsoft\Windows\EdgeUI";
const VALUE: &str = "AllowEdgeSwipe";
const BACKUP_KEY: &str = r"HKLM\SOFTWARE\WinRust\EdgeSwipe";
const BACKUP: &str = "Before";
const ABSENT: u32 = u32::MAX; // the backup of a policy that was not set

const OFF: u32 = 0;

/// What giving back writes, from the backup and the policy's value now: None leaves it alone (somebody else changed it since),
/// Some(None) deletes it, Some(Some(v)) writes v.
fn given_back(backup: u32, now: Option<u32>) -> Option<Option<u32>> {
    (now == Some(OFF)).then(|| Some(backup).filter(|&v| v != ABSENT))
}

/// Windows' edge swipes off. true: they were not, so a shell that runs already has to be told. A bar without administrator
/// rights cannot write here: Windows keeps its swipes, and the strip at the edge gets none.
pub(super) fn take() -> bool {
    let now = reg::get_dword(KEY, VALUE);
    if reg::get_dword(BACKUP_KEY, BACKUP).is_none() && !reg::set_dword(BACKUP_KEY, BACKUP, now.unwrap_or(ABSENT)) {
        return false; // no way back: nothing is changed
    }
    now != Some(OFF) && reg::set_dword(KEY, VALUE, OFF)
}

/// The policy as it was before `take`. true: it changed. The backup stays when a write failed, for the next start or `--restore`.
pub(super) fn give_back() -> bool {
    let Some(backup) = reg::get_dword(BACKUP_KEY, BACKUP) else { return false };
    let now = reg::get_dword(KEY, VALUE);
    let changed = match given_back(backup, now) {
        None => false,
        Some(before) => {
            let ok = match before {
                Some(v) => reg::set_dword(KEY, VALUE, v),
                None => reg::delete_value(KEY, VALUE),
            };
            if !ok {
                return false;
            }
            before != now
        }
    };
    let _ = reg::delete_tree(BACKUP_KEY);
    changed
}

/// The stand-in shell reads the policy when it starts. rs-shell starts it again within half a minute of its end; Explorer as the
/// shell is left alone and reads the policy at the next sign-in.
pub(super) fn restart_stand_in_shell() {
    use windows_sys::Win32::System::{RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId};
    let session = |pid: u32| {
        let mut s = 0;
        (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
    };
    let own = session(unsafe { GetCurrentProcessId() });
    if own.is_none() || proc::pids("rs-shell.exe").is_empty() {
        return; // nobody would start it again
    }
    proc::pids("ShellAppRuntime.exe").into_iter().filter(|&p| session(p) == own).for_each(proc::kill);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_goes_back_to_what_it_was() {
        assert_eq!(given_back(ABSENT, Some(OFF)), Some(None)); // was not set: deleted
        assert_eq!(given_back(1, Some(OFF)), Some(Some(1)));
        assert_eq!(given_back(0, Some(OFF)), Some(Some(0))); // the user's own "off" stays
    }

    #[test]
    fn a_policy_changed_by_somebody_else_is_left_alone() {
        assert_eq!(given_back(ABSENT, Some(1)), None);
        assert_eq!(given_back(1, None), None);
    }
}
