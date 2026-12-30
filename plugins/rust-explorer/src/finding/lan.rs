//! The Network page, a place of its own like This PC: its address and what cannot be done there. `network` fills it.

use super::*;

/// The Network page. The row of a computer leads to `\\server`, the list of its shares.
pub(crate) fn is_network(p: &Path) -> bool { p.as_os_str() == NETWORK }

/// The Network page's address as Windows writes it, on a command line, in a shortcut or typed, or the start of any `\\server`.
pub(crate) fn is_network_address(address: &str) -> bool {
    let a = address.trim();
    let a = a.get(..6).filter(|s| s.eq_ignore_ascii_case("shell:")).map_or(a, |_| &a[6..]);
    matches!(a, r"\\" | "//") || a.eq_ignore_ascii_case(NETWORK) || a.eq_ignore_ascii_case("NetworkPlacesFolder")
}

/// This PC, Home and Network: pages of the program, not folders. Nothing can be made, pasted or dropped there.
pub(crate) fn no_folder(p: &Path) -> bool { this_pc(p) || is_network(p) || is_home(p) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_is_known_by_every_address_windows_gives_it() {
        for a in [NETWORK, "::{f02c1a0d-be21-4350-88b0-7367fc96ef3c}", "shell:::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "shell:NetworkPlacesFolder", "SHELL:networkplacesfolder", r"\\", "//"] {
            assert!(is_network_address(a), "{a}");
        }
        for a in ["", "shell:", "Network", THIS_PC, r"\\nas", "shell:MyComputerFolder", "сеть::"] { assert!(!is_network_address(a), "{a}"); }
    }

    #[test]
    fn a_computer_on_the_network_page_opens_as_its_server_and_leads_back() {
        let network = Path::new(NETWORK);
        let row = exact::row_path(network, "NAS");
        assert_eq!(row, exact::row_path(network, r"\\NAS"));
        assert_eq!(unc_server(&row), Some("NAS".into()));
        assert_eq!(up_target(&row), Some(NETWORK.into()));
        assert_eq!(up_target(network), Some(THIS_PC.into()));
        assert!(no_folder(network) && no_folder(Path::new(THIS_PC)) && !no_folder(&row));
        assert!(!can_calc_folder_sizes(network)); // a walk would sign in to every computer listed
        assert!(!can_create(network) && !can_make_shortcuts(&[row], network));
    }
}
