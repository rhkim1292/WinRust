//! The desktop as seen by Windows' own background menu. Explorer's desktop window tells the menu which folder it is open
//! in; without that answer submenus made in the registry (`SubCommands`) stay empty.
use std::ffi::c_void;
use windows::{core::*, Win32::{Foundation::*, System::{Com::{IServiceProvider, IServiceProvider_Impl}, Ole::IObjectWithSite}, UI::Shell::{Common::ITEMIDLIST, *}}};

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
    use windows::Win32::System::Com::CoTaskMemFree;
    use super::super::known_dir;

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
}
