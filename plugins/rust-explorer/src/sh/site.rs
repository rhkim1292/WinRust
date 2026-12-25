//! The desktop as seen by Windows' own background menu. Explorer's desktop window tells the menu which folder it is open
//! in; without that answer submenus made in the registry (`SubCommands`) stay empty.
use std::ffi::c_void;
use windows::{core::*, Win32::{Foundation::*, System::{Com::{IServiceProvider, IServiceProvider_Impl}, Ole::IObjectWithSite}, UI::Shell::{Common::ITEMIDLIST, *}}};

/// Commands left out of the desktop's full menu: "Open with Visual Studio", which has no project to open there.
pub(super) const HIDDEN_VERBS: &[&str] = &["AnyCode"];

#[implement(IServiceProvider, IFolderView)]
struct DeskSite;

/// Tells the background menu `cm` that it is open on the desktop.
pub(super) fn attach(cm: &impl Interface) {
    if let Ok(s) = cm.cast::<IObjectWithSite>() {
        let site: IUnknown = DeskSite.into();
        unsafe { let _ = s.SetSite(&site); }
    }
}

fn no<T>() -> Result<T> { Err(E_NOTIMPL.into()) }

impl IServiceProvider_Impl for DeskSite_Impl {
    /// Only the folder view (SID_SFolderView has the value of its IID): a site that answers for other services
    /// makes commands with `%V` fail.
    fn QueryService(&self, svc: *const GUID, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if svc.is_null() || riid.is_null() || out.is_null() { return Err(E_POINTER.into()); }
        unsafe {
            *out = std::ptr::null_mut();
            if *svc != IFolderView::IID { return Err(E_NOINTERFACE.into()); }
            let me: IFolderView = self.to_interface();
            me.query(riid, out).ok()
        }
    }
}

impl IFolderView_Impl for DeskSite_Impl {
    fn GetFolder(&self, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        unsafe { SHGetDesktopFolder()?.query(riid, out).ok() }
    }
    /// What the menu's commands work on. Nothing is selected, so it is the Desktop folder itself.
    fn Items(&self, _: &_SVGIO, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        unsafe {
            // not from its path: that gives the desktop's class ID, which %V in a submenu would pass on
            let desktop: IShellItem = SHGetKnownFolderItem(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
            let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&desktop)?;
            items.query(riid, out).ok()
        }
    }
    fn ItemCount(&self, _: &_SVGIO) -> Result<i32> { Ok(0) }
    fn Item(&self, _: i32) -> Result<*mut ITEMIDLIST> { no() }
    fn GetCurrentViewMode(&self) -> Result<u32> { no() }
    fn SetCurrentViewMode(&self, _: u32) -> Result<()> { no() }
    fn GetSelectionMarkedItem(&self) -> Result<i32> { no() }
    fn GetFocusedItem(&self) -> Result<i32> { no() }
    fn GetItemPosition(&self, _: *const ITEMIDLIST) -> Result<POINT> { no() }
    fn GetSpacing(&self, _: *mut POINT) -> Result<()> { no() }
    fn GetDefaultSpacing(&self) -> Result<POINT> { no() }
    fn GetAutoArrange(&self) -> Result<()> { no() }
    fn SelectItem(&self, _: i32, _: u32) -> Result<()> { no() }
    fn SelectAndPositionItems(&self, _: u32, _: *const *const ITEMIDLIST, _: *const POINT, _: u32) -> Result<()> { no() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, fs, path::Path, rc::Rc};
    use windows::Win32::{System::{Com::CoTaskMemFree, Registry::*}, UI::WindowsAndMessaging::*};
    use super::super::{clip::selection_ui, known_dir, menu_util::{CMIC_MASK_NOASYNC, hide_verbs, invoke_shell_verb}};

    #[test]
    fn the_site_answers_with_the_desktop_folder_and_nothing_else() {
        super::super::init();
        unsafe {
            let site: IServiceProvider = DeskSite.into();
            assert!(site.QueryService::<IUnknown>(&IShellBrowser::IID).is_err());
            let view: IFolderView = site.QueryService(&IFolderView::IID).unwrap();
            let items: IShellItemArray = view.Items(SVGIO_SELECTION).unwrap();
            assert_eq!(items.GetCount().unwrap(), 1);
            let name = items.GetItemAt(0).unwrap().GetDisplayName(SIGDN_FILESYSPATH).unwrap();
            let path = name.to_string().unwrap();
            CoTaskMemFree(Some(name.0 as *const c_void));
            assert_eq!(Path::new(&path), known_dir(&FOLDERID_Desktop).unwrap());
        }
    }

    /// Two commands, "keep" and "AnyCode"; remembers the folder it was started in.
    #[implement(IContextMenu)]
    struct Fake(Rc<RefCell<Option<String>>>);
    impl IContextMenu_Impl for Fake_Impl {
        fn QueryContextMenu(&self, _: HMENU, _: u32, _: u32, _: u32, _: u32) -> HRESULT { S_OK }
        fn InvokeCommand(&self, ci: *const CMINVOKECOMMANDINFO) -> Result<()> {
            let ci = unsafe { &*ci.cast::<CMINVOKECOMMANDINFOEX>() };
            let unicode = ci.fMask & super::super::menu_util::CMIC_MASK_UNICODE != 0;
            *self.0.borrow_mut() = (unicode && !ci.lpDirectoryW.is_null()).then(|| unsafe { ci.lpDirectoryW.to_string().unwrap() });
            Err(E_ABORT.into()) // no window follows
        }
        fn GetCommandString(&self, id: usize, _: u32, _: *const u32, out: PSTR, _: u32) -> Result<()> {
            let v: Vec<u16> = ["keep", "AnyCode"][id].encode_utf16().chain([0]).collect();
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out.0.cast(), v.len()); }
            Ok(())
        }
    }

    #[test]
    fn hidden_commands_leave_the_menu_and_the_others_stay() {
        let cm: IContextMenu = Fake(Rc::default()).into();
        unsafe {
            let m = CreatePopupMenu().unwrap();
            AppendMenuW(m, MF_STRING, 1, w!("Keep")).unwrap();
            AppendMenuW(m, MF_STRING, 2, w!("Open with &Visual Studio")).unwrap();
            hide_verbs(&cm, m, HIDDEN_VERBS);
            assert_eq!((GetMenuItemCount(Some(m)), GetMenuItemID(m, 0)), (1, 1));
            DestroyMenu(m).unwrap();
        }
    }

    #[test]
    fn a_command_is_told_its_folder_only_when_there_is_one() {
        let seen = Rc::new(RefCell::new(None));
        let cm: IContextMenu = Fake(seen.clone()).into();
        let dir = std::path::PathBuf::from(r"C:\Рабочий стол");
        unsafe {
            let _ = invoke_shell_verb(&cm, HWND::default(), 1, POINT::default(), CMIC_MASK_NOASYNC, Some(&dir));
            assert_eq!(seen.borrow().as_deref(), dir.to_str());
            let _ = invoke_shell_verb(&cm, HWND::default(), 1, POINT::default(), CMIC_MASK_NOASYNC, None);
            assert_eq!(*seen.borrow(), None);
        }
    }

    /// Windows' real menu over commands of our own, in a private registry file. Alone: HKEY_CLASSES_ROOT is redirected
    /// for the whole test process, and each command starts cmd.exe.
    #[test]
    #[ignore = "redirects HKEY_CLASSES_ROOT of the process: run it alone"]
    fn registry_commands_and_submenus_run_on_the_desktop() {
        super::super::init();
        let dir = std::env::temp_dir().join(format!("rx-desk-verbs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let desktop = known_dir(&FOLDERID_Desktop).unwrap();
        let hs = |s: &str| HSTRING::from(s);
        let mut labels = vec![];
        unsafe {
            let mut hive = HKEY::default();
            RegLoadAppKeyW(&hs(&dir.join("classes.dat").to_string_lossy()), &mut hive, KEY_ALL_ACCESS.0, 0, None).ok().unwrap();
            let set = |key: &str, name: &str, value: &str| {
                let mut k = HKEY::default();
                RegCreateKeyW(hive, &hs(key), &mut k).ok().unwrap();
                let data: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
                RegSetValueExW(k, &hs(name), None, REG_SZ, Some(&data)).ok().unwrap();
                let _ = RegCloseKey(k);
            };
            let echo = |file: &str| format!("cmd.exe /d /c echo %V>\"{}\"", dir.join(file).display());
            set(r"Directory\Background\shell\AnyCode\command", "", &echo("vs.txt"));
            set(r"Directory\Background\shell\rxfolder\command", "", &echo("folder.txt"));
            set(r"DesktopBackground\shell\rxgroup", "MUIVerb", "rxgroup");
            set(r"DesktopBackground\shell\rxgroup", "SubCommands", "");
            set(r"DesktopBackground\shell\rxgroup\shell\01", "MUIVerb", "rxsub");
            set(r"DesktopBackground\shell\rxgroup\shell\01\command", "", &echo("sub.txt"));
            set(r"DesktopBackground\shell\rxgroup\shell\02", "MUIVerb", "rxcwd");
            set(r"DesktopBackground\shell\rxgroup\shell\02\command", "", &format!("cmd.exe /d /c cd>\"{}\"", dir.join("cwd.txt").display()));
            RegOverridePredefKey(HKEY_CLASSES_ROOT, Some(hive)).ok().unwrap();
            let cm: IContextMenu = selection_ui(HWND::default(), &[], true).unwrap();
            let menu = CreatePopupMenu().unwrap();
            cm.QueryContextMenu(menu, 0, 1, 0x7FFF, CMF_NORMAL).ok().unwrap();
            hide_verbs(&cm, menu, HIDDEN_VERBS);
            let mut todo = vec![menu];
            while let Some(m) = todo.pop() {
                for i in 0..GetMenuItemCount(Some(m)).max(0) {
                    let mut b = [0u16; 64];
                    let n = GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION);
                    let label = String::from_utf16_lossy(&b[..n.max(0) as usize]).replace('&', "");
                    let sub = GetSubMenu(m, i);
                    if !sub.is_invalid() {
                        let _ = cm.cast::<IContextMenu2>().unwrap().HandleMenuMsg(0x0117, WPARAM(sub.0 as usize), LPARAM(i as isize));
                        todo.push(sub);
                    } else if label.starts_with("rx") {
                        invoke_shell_verb(&cm, HWND::default(), GetMenuItemID(m, i) as i32, POINT::default(), CMIC_MASK_NOASYNC, Some(&desktop)).unwrap();
                    }
                    labels.push(label);
                }
            }
            RegOverridePredefKey(HKEY_CLASSES_ROOT, None).ok().unwrap();
            let read = |f: &str| fs::read_to_string(dir.join(f)).unwrap_or_default().trim().to_string();
            for _ in 0..50 {
                if ["folder.txt", "sub.txt", "cwd.txt"].iter().all(|f| !read(f).is_empty()) { break; }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let got = ["folder.txt", "sub.txt", "cwd.txt"].map(read);
            let _ = RegCloseKey(hive);
            let _ = fs::remove_dir_all(&dir);
            println!("{labels:?}\n{got:?}");
            assert!(!labels.iter().any(|l| l == "AnyCode"));
            assert_eq!(Path::new(&got[0]), desktop);
            assert_eq!(Path::new(&got[1]), desktop);
        }
    }
}
