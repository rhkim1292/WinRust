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
    use std::path::Path;
    use windows::Win32::{System::Com::CoTaskMemFree, UI::WindowsAndMessaging::*};
    use super::super::{known_dir, menu_util::hide_verbs};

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

    /// Two commands, "keep" and "AnyCode".
    #[implement(IContextMenu)]
    struct Fake;
    impl IContextMenu_Impl for Fake_Impl {
        fn QueryContextMenu(&self, _: HMENU, _: u32, _: u32, _: u32, _: u32) -> HRESULT { S_OK }
        fn InvokeCommand(&self, _: *const CMINVOKECOMMANDINFO) -> Result<()> { no() }
        fn GetCommandString(&self, id: usize, _: u32, _: *const u32, out: PSTR, _: u32) -> Result<()> {
            let v: Vec<u16> = ["keep", "AnyCode"][id].encode_utf16().chain([0]).collect();
            unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), out.0.cast(), v.len()); }
            Ok(())
        }
    }

    #[test]
    fn hidden_commands_leave_the_menu_and_the_others_stay() {
        let cm: IContextMenu = Fake.into();
        unsafe {
            let m = CreatePopupMenu().unwrap();
            AppendMenuW(m, MF_STRING, 1, w!("Keep")).unwrap();
            AppendMenuW(m, MF_STRING, 2, w!("Open with &Visual Studio")).unwrap();
            hide_verbs(&cm, m, HIDDEN_VERBS);
            assert_eq!((GetMenuItemCount(Some(m)), GetMenuItemID(m, 0)), (1, 1));
            DestroyMenu(m).unwrap();
        }
    }
}
