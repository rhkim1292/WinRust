//! "Network" of the left pane: the file servers and devices around this PC, as in Windows' Explorer. They are searched for only
//! while the place is on screen: once when it opens and again on Refresh. Leaving it ends the search; what was found is shown
//! at once the next time, until the new search answers.

use super::*;
use std::cell::Cell;

mod device_menu;
mod discover;
pub(crate) use device_menu::device_menu;

/// The place's address. Joined with a computer's name it is that computer's own: `\\` + `NAS` = `\\NAS`.
pub(crate) const PLACE: &str = r"\\";
/// The same place for the shell.
const SHELL_PLACE: &str = "shell:NetworkPlacesFolder";

/// `host`: it shares files, as `\\host`. `id`: the shell's own entry, which opens the device's page (empty: none).
#[derive(Clone, Debug, PartialEq)]
struct Device { name: String, host: Option<String>, id: Vec<u8>, icon: i32 }

/// What a search found so far; `done` = no more to come.
pub(crate) struct Found { request: u32, devices: Vec<Device>, done: bool }

thread_local! {
    static DEVICES: RefCell<Vec<Device>> = const { RefCell::new(Vec::new()) };
    static SEARCH: Cell<Option<u32>> = const { Cell::new(None) }; // the navigation the running search belongs to
}

pub(crate) fn is_network(p: &Path) -> bool { p.as_os_str() == PLACE }
/// This PC and Network: their rows are no files, so nothing is pasted, made, renamed or dropped there.
pub(crate) fn no_folder(p: &Path) -> bool { this_pc(p) || is_network(p) }
/// The list shows the devices. Painting asks too, so a borrowed ST is no error.
pub(crate) fn here() -> bool { !ui::searching() && ST.with(|c| c.try_borrow().is_ok_and(|st| is_network(&st.dir))) }
/// The place as it can be typed in the address bar.
pub(crate) fn is_address(text: &str) -> bool { matches!(text, PLACE | "//") || text.eq_ignore_ascii_case(SHELL_PLACE) || text.to_lowercase() == label().to_lowercase() }
/// `dir` in a form the shell can parse without asking the network.
pub(crate) fn for_shell(dir: &Path) -> &Path { if is_network(dir) { Path::new(SHELL_PLACE) } else { dir } }

/// A search is under way for the place on screen.
pub(crate) fn searching() -> bool { SEARCH.get().is_some_and(|request| wm::NETWORK_NAV.is_live(request)) }

pub(crate) fn label() -> &'static str { t!("Сеть", "Network", ar: "الشبكة", ja: "ネットワーク", pt: "Rede", zh: "网络", cs: "Síť", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", ko: "네트워크", uk: "Мережа") }

/// What the list says in place of rows, and the status line while searching.
pub(crate) fn state_text() -> &'static str {
    if searching() {
        t!("Поиск устройств в сети…", "Searching for devices…", ja: "デバイスを検索中…", pt: "Procurando dispositivos…", zh: "正在搜索设备…", es: "Buscando dispositivos…", de: "Geräte werden gesucht…", fr: "Recherche de périphériques…", tr: "Aygıtlar aranıyor…", tw: "正在搜尋裝置…", ko: "장치 검색 중…", uk: "Пошук пристроїв у мережі…")
    } else {
        t!("Устройства не найдены", "No devices found", ja: "デバイスが見つかりません", pt: "Nenhum dispositivo encontrado", zh: "未找到设备", es: "No se encontraron dispositivos", de: "Keine Geräte gefunden", fr: "Aucun périphérique trouvé", tr: "Aygıt bulunamadı", tw: "找不到裝置", ko: "장치를 찾을 수 없습니다", uk: "Пристрої не знайдено")
    }
}

/// The Type column of a row in `dir`: here a "folder" is a server.
pub(crate) fn type_in(dir: &Path, name: &str, is_dir: bool) -> String {
    if !is_network(dir) || ui::searching() { return type_text(name, is_dir); }
    if is_dir {
        t!("Файловый сервер", "File server", ja: "ファイル サーバー", pt: "Servidor de arquivos", zh: "文件服务器", es: "Servidor de archivos", de: "Dateiserver", fr: "Serveur de fichiers", tr: "Dosya sunucusu", tw: "檔案伺服器", ko: "파일 서버", uk: "Файловий сервер").into()
    } else {
        t!("Сетевое устройство", "Network device", ja: "ネットワーク デバイス", pt: "Dispositivo de rede", zh: "网络设备", es: "Dispositivo de red", de: "Netzwerkgerät", fr: "Périphérique réseau", tr: "Ağ aygıtı", tw: "網路裝置", ko: "네트워크 장치", uk: "Мережевий пристрій").into()
    }
}

/// The rows for what is known now; asks nobody.
pub(crate) fn rows() -> Vec<Row> { DEVICES.with_borrow(|d| rows_from(d, ui::stock_icon(SIID_SERVER))) }

fn rows_from(devices: &[Device], server: i32) -> Vec<Row> {
    devices.iter().map(|d| {
        let dir = d.host.is_some();
        Row { display_date: None, name: d.name.clone(), dir, size: SIZE_UNKNOWN, time: 0, icon: if dir && server >= 0 { server } else { d.icon.max(0) }, thumb: -1, hdr: false, grp: -1 }
    }).collect()
}

/// Searches for the devices, unless that is under way. Every navigation ends the search.
pub(crate) fn search(h: HWND) {
    if searching() { return; }
    let (request, hw) = (wm::NETWORK_NAV.current(), h as isize);
    let known: Vec<String> = DEVICES.with_borrow(|d| d.iter().filter_map(|d| d.host.clone()).collect());
    let work = move || discover::run(&known, &|| wm::NETWORK_NAV.is_live(request), |devices, done| _ = wm::ROWS.post(hw, Answer::Network(Found { request, devices, done })));
    if std::thread::Builder::new().spawn(work).is_ok() { SEARCH.set(Some(request)); }
    ui::status_dirty_now(h);
}

pub(crate) fn answered(h: HWND, f: Found) {
    if !wm::NETWORK_NAV.is_live(f.request) { return; }
    if f.done { SEARCH.set(None); }
    let changed = DEVICES.replace(f.devices.clone()) != f.devices;
    if !here() { return; }
    if changed { show(h); }
    unsafe { InvalidateRect(ST.with_borrow(|st| st.list), ptr::null(), 0) }; // an empty list says something else now
    ui::status_dirty_now(h);
}

/// Puts the devices on screen; the selected rows stay selected.
fn show(h: HWND) {
    let mut rows = rows();
    sort_rows(&mut rows, SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed), None);
    let picked = ST.with_borrow(|st| {
        let (mut v, mut i) = (vec![], -1isize);
        loop {
            i = put(st.list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
            let Some(r) = usize::try_from(i).ok().and_then(|i| st.rows.get(i)) else { return v };
            v.push(exact::row_path(&st.dir, &r.name));
        }
    });
    load_rows(h, PLACE.into(), None, rows, true);
    unsafe { set_selection(&picked, false) };
}

fn device(name: &str) -> Option<Device> { DEVICES.with_borrow(|d| d.iter().find(|d| d.name == name).cloned()) }
fn server_path(host: &str) -> PathBuf { Path::new(PLACE).join(host) }

/// Enter or a double click on the row `name`: a server shows its shares, asking for a login when it wants one.
/// Opens the device of row `i`.
pub(crate) fn open_row(h: HWND, i: i32) {
    if let Some(name) = drive_at(i as isize) { open(h, &name.to_string_lossy()); }
}

pub(crate) fn open(h: HWND, name: &str) {
    let Some(d) = device(name) else { return };
    match &d.host { Some(host) => open_path(h, server_path(host)), None => open_page(h, d.id) }
}

/// The device's own page, on a worker: the shell may have to ask the device.
fn open_page(h: HWND, id: Vec<u8>) {
    let hw = h as isize;
    std::thread::spawn(move || {
        sh::init();
        sh::open_network_item(hw, &id);
        sh::keep_on_screen(sh::top_windows());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_row_leads_to_its_address() {
        assert_eq!(server_path("NAS").as_os_str(), r"\\NAS");
        assert_eq!(exact::row_path(Path::new(PLACE), "NAS").as_os_str(), r"\\NAS");
        assert_eq!(unc_server(&server_path("NAS")).as_deref(), Some("NAS"));
        assert_eq!(unc_server(Path::new(PLACE)), None);
        assert!(!Path::new(PLACE).is_absolute()); // so no terminal, shortcut or label is offered for it
        assert_eq!(up_target(Path::new(PLACE)), Some(PathBuf::from(THIS_PC)));
    }

    #[test]
    fn the_place_is_known_by_its_addresses_only() {
        for yes in [r"\\", "//", "сеть", "Shell:NetworkPlacesFolder"] { assert!(is_address(yes), "{yes}"); }
        for no in ["", r"\", r"\\nas", "C:\\", "network.txt"] { assert!(!is_address(no), "{no}"); }
        assert!(is_network(Path::new(PLACE)) && !is_network(Path::new(r"\\nas")) && !is_network(Path::new(r"\")));
        assert_eq!(for_shell(Path::new(PLACE)), Path::new(SHELL_PLACE));
        assert_eq!(for_shell(Path::new(r"C:\a")), Path::new(r"C:\a"));
    }

    #[test]
    fn servers_are_folders_and_other_devices_are_not() {
        let d = |name: &str, host: Option<&str>| Device { name: name.into(), host: host.map(str::to_string), id: vec![], icon: 4 };
        let rows = rows_from(&[d("NAS", Some("NAS")), d("Hue Bridge", None)], 9);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.dir, r.icon)).collect::<Vec<_>>(), [("NAS", true, 9), ("Hue Bridge", false, 4)]);
        assert_eq!(type_in(Path::new(PLACE), "NAS", true), "Файловый сервер");
        assert_eq!(type_in(Path::new(PLACE), "Hue Bridge (192.168.1.20)", false), "Сетевое устройство");
        assert_eq!(type_in(Path::new(r"C:\"), "a.txt", false), "Файл TXT");
    }
}
