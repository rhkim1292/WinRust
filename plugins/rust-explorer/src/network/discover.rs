//! Finding the devices, on a worker: Windows' Network folder names them, and each one is asked whether it shares files. Windows lists
//! many file servers (routers, NAS boxes) only as a "device" whose double click opens a web page, not its shares.

use super::Device;
use crate::sh;
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const SMB_PORT: u16 = 445;
const ANSWER_IN: Duration = Duration::from_millis(1000);

/// Searches once. `post` gets the devices as soon as Windows has named them, again whenever one turns out to share files, and at last
/// (true) when all were asked. `known`: the servers of the last search, shown as such at once. Ends early, without a word, when not `live`.
pub(super) fn run(known: &[String], live: &dyn Fn() -> bool, post: impl Fn(Vec<Device>, bool)) {
    sh::init();
    let devices: Vec<Device> = sh::network_items(live).into_iter().map(|i| {
        let computer = i.address.strip_prefix(r"\\").filter(|a| !a.is_empty() && !a.contains('\\')).map(str::to_string);
        // a computer is opened by its address; its own entry adds nothing to that
        let id = if computer.is_some() { vec![] } else { i.id };
        Device { name: i.name, host: computer, id, icon: i.icon }
    }).collect();
    if !live() { return; }
    let with = |devices: &[Device], servers: &[String]| merge(devices.iter().cloned().map(|mut d| {
        if d.host.is_none() { d.host = host_of(&d.name).filter(|h| servers.iter().any(|s| s.eq_ignore_ascii_case(h))).map(str::to_string); }
        d
    }).collect());
    post(with(&devices, known), false);
    let asked: Vec<String> = devices.iter().filter(|d| d.host.is_none()).filter_map(|d| host_of(&d.name)).map(str::to_string).collect();
    let mut servers = vec![];
    for host in file_servers(asked) { // a slow device doesn't hold up the others
        servers.push(host);
        if !live() { return; }
        post(with(&devices, &[known, &servers].concat()), false);
    }
    if live() { post(with(&devices, &servers), true); }
}

/// Those of `hosts` that share files, each as soon as it answers; all are asked at once.
fn file_servers(mut hosts: Vec<String>) -> Receiver<String> {
    hosts.sort();
    hosts.dedup();
    let (tx, rx) = channel();
    for host in hosts {
        let tx = tx.clone();
        _ = std::thread::Builder::new().spawn(move || if shares_files(&host) { _ = tx.send(host) });
    }
    rx // ends when the last one was asked
}

fn shares_files(host: &str) -> bool {
    (host, SMB_PORT).to_socket_addrs().is_ok_and(|mut a| a.any(|a| is_near(a.ip()) && TcpStream::connect_timeout(&a, ANSWER_IN).is_ok()))
}

/// The computer name in a device's display name: "DISKSTATION (DS220)" or "NAS: admin:" start with it, "Hue Bridge" has none.
/// No dots: a device must not be able to send us to a server on the internet by its name.
fn host_of(name: &str) -> Option<&str> {
    let host = name.split(['(', ':']).next()?.trim();
    let fits = (1..=63).contains(&host.len()) && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    (fits && host.bytes().any(|b| b.is_ascii_alphabetic())).then_some(host)
}

/// An address of a home or office network (or a private VPN such as Tailscale), not of the internet.
fn is_near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => { let [a, b, ..] = v4.octets(); v4.is_private() || v4.is_link_local() || (a == 100 && b & 0xC0 == 64) }
        IpAddr::V6(v6) => matches!(v6.segments()[0] & 0xFE00, 0xFC00) || v6.segments()[0] & 0xFFC0 == 0xFE80,
    }
}

/// Each server and each device once. Windows can list one box several times: as a computer, a media server and a router. A server
/// keeps the first device entry it had, so that the device's own page can still be opened.
fn merge(found: Vec<Device>) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::with_capacity(found.len());
    for mut d in found {
        if let Some(host) = &d.host { d.name = host.clone(); }
        match out.iter_mut().find(|o| o.host.is_some() == d.host.is_some() && o.name.eq_ignore_ascii_case(&d.name)) {
            Some(o) => if o.id.is_empty() { o.id = d.id; },
            None => out.push(d),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, host: Option<&str>, id: &[u8]) -> Device { Device { name: name.into(), host: host.map(str::to_string), id: id.to_vec(), icon: 1 } }

    #[test]
    fn a_computer_name_is_read_from_a_device_name() {
        assert_eq!(host_of("ROUTER-1234"), Some("ROUTER-1234"));
        assert_eq!(host_of("DISKSTATION (DS220)"), Some("DISKSTATION"));
        assert_eq!(host_of("NAS: admin:"), Some("NAS"));
        for none in ["Hue Bridge (192.168.1.20)", "192.168.1.1", "files.example.com", r"a\b", "(x)", "", "12345"] { assert_eq!(host_of(none), None, "{none}"); }
    }

    #[test]
    fn only_addresses_of_the_own_network_are_asked() {
        for near in ["192.168.1.1", "10.0.0.2", "172.16.4.4", "169.254.1.1", "100.100.1.1", "fe80::1", "fd12::1"] { assert!(is_near(near.parse().unwrap()), "{near}"); }
        for far in ["8.8.8.8", "100.1.1.1", "172.32.0.1", "2606:4700::1111"] { assert!(!is_near(far.parse().unwrap()), "{far}"); }
    }

    #[test]
    fn a_box_listed_twice_is_one_row_that_keeps_its_page() {
        let got = merge(vec![device("NAS", Some("NAS"), &[]), device("nas (DS220)", Some("nas"), &[7]), device("Printer", None, &[1]), device("printer", None, &[2])]);
        assert_eq!(got, [device("NAS", Some("NAS"), &[7]), device("Printer", None, &[1])]);
    }

    /// Asks the real network: `cargo test -p rust-explorer --  --ignored --nocapture what_is_on`.
    #[test]
    #[ignore]
    fn what_is_on_this_network() {
        let t = std::time::Instant::now();
        run(&[], &|| true, |d, done| {
            println!("{} ms, done: {done}", t.elapsed().as_millis());
            for d in d { println!("  {:40} server: {:?}, icon {}, id {} bytes", d.name, d.host, d.icon, d.id.len()); }
        });
    }
}
