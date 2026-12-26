//! Windows' own Network folder: the computers and devices it finds around this PC. Asking for them starts its search, which takes
//! seconds the first time, so everything here is called on a worker.
use std::ffi::c_void;
use windows::Win32::{Foundation::HWND, System::Com::CoTaskMemFree, UI::{Shell::{Common::ITEMIDLIST, *}, WindowsAndMessaging::SW_SHOWNORMAL}};
use super::name_of;

/// One entry. `address`: the shell's full name of it, `\\NAME` for a computer; `id`: its item ID list, to open it with.
pub struct NetItem { pub name: String, pub address: String, pub icon: i32, pub id: Vec<u8> }

/// The entries of the Network folder, until `live` says that nobody waits for them any more.
pub fn network_items(live: &dyn Fn() -> bool) -> Vec<NetItem> {
    let mut out = vec![];
    unsafe {
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_NetworkFolder, KF_FLAG_DEFAULT, None) else { return out };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        while live() {
            let (mut one, mut n) = ([None], 0);
            if items.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break; }
            let [Some(it)] = one else { break };
            out.extend(read(&it));
        }
    }
    out
}

unsafe fn read(it: &IShellItem) -> Option<NetItem> { unsafe {
    let name = name_of(it, SIGDN_NORMALDISPLAY).filter(|n| !n.trim().is_empty())?;
    let address = name_of(it, SIGDN_DESKTOPABSOLUTEPARSING).unwrap_or_default();
    let pidl = SHGetIDListFromObject(it).ok()?;
    let id = std::slice::from_raw_parts(pidl as *const u8, ILGetSize(Some(pidl)) as usize).to_vec();
    let mut fi = SHFILEINFOW::default();
    let ok = SHGetFileInfoW(windows::core::PCWSTR(pidl as *const u16), Default::default(), Some(&mut fi), size_of::<SHFILEINFOW>() as u32, SHGFI_PIDL | SHGFI_SYSICONINDEX | SHGFI_SMALLICON);
    CoTaskMemFree(Some(pidl as *const c_void));
    Some(NetItem { name, address, icon: if ok != 0 { fi.iIcon } else { -1 }, id })
} }

/// Does what a double click in Explorer does with the entry `id`: most devices open their own web page.
pub fn open_network_item(h: isize, id: &[u8]) {
    let mut ei = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC, hwnd: HWND(h as *mut c_void),
        lpIDList: id.as_ptr() as *const ITEMIDLIST as *mut c_void, nShow: SW_SHOWNORMAL.0, ..Default::default()
    };
    let _ = unsafe { ShellExecuteExW(&mut ei) }; // the shell reports a failure itself
}
