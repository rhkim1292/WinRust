//! The right-click menu of a row in the Network place.

use super::*;

/// The menu for row `i`; false = there is no device there.
pub(crate) unsafe fn device_menu(h: HWND, i: isize) -> bool {
    let Some(d) = drive_at(i).and_then(|name| device(&name.to_string_lossy())) else { return false };
    let server = d.host.as_deref().map(server_path);
    let pin = server.as_deref().and_then(ui::pin_action);
    let id = unsafe {
        let m = CreatePopupMenu();
        menu::item(m, 1, "\u{E838}", open_label(), false);
        if server.is_some() {
            menu::item(m, 2, "\u{E8A7}", open_tab_label(), false);
            if let Some(action) = pin { menu::item(m, 3, "\u{E718}", action.label(), false); }
            menu::item(m, 4, "\u{E71B}", copy_path_label(), false);
            if !d.id.is_empty() {
                menu::sep(m);
                menu::item(m, 5, "\u{E774}", t!("Открыть страницу устройства", "Open device page", ja: "デバイスのページを開く", pt: "Abrir página do dispositivo", zh: "打开设备页面", es: "Abrir página del dispositivo", de: "Geräteseite öffnen", fr: "Ouvrir la page du périphérique", tr: "Aygıt sayfasını aç", tw: "開啟裝置頁面", ko: "장치 페이지 열기", uk: "Відкрити сторінку пристрою"), false);
            }
        }
        menu::track(h, m)
    };
    match (id, server) {
        (1, _) => open(h, &d.name),
        (2, Some(p)) => tab_open(p),
        (3, Some(p)) => if let Some(action) = pin { edit_pin(h, &p, action) },
        (4, Some(p)) => if let Err(e) = sh::clip_text(h, &path_text(&[p])) { warn(h, &e.message()) },
        (5, _) => open_page(h, d.id),
        _ => {}
    }
    true
}
