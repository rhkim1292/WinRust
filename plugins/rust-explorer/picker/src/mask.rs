//! An application fills its dialog for a tenth of a second or more before Windows shows it. The companion makes the dialog
//! transparent in that time, so that it is not seen before the picker covers it. Open, Save and folder dialogs look the
//! same that early: every one the picker leaves alone is cleared as soon as Windows shows it.
use super::*;

const MASK: windows_sys::core::PCWSTR=w!("WinRust.MaskedOpen");
pub const NAME_BOX: i32=0x47c;

thread_local! {
    static MASKED: std::cell::RefCell<Vec<HWND>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The dialog that has just got its file name box, the first sign of a file dialog.
pub unsafe fn dialog_of(control:HWND) -> Option<HWND> {
    if GetDlgCtrlID(control)!=NAME_BOX || !class(control,"ComboBoxEx32") { return None; }
    let h=GetAncestor(control,GA_PARENT);
    class(h,"#32770").then_some(h)
}

pub unsafe fn start(h:HWND, token:HANDLE, pipe:&mut ChildStdin) {
    let mut pid=0;
    GetWindowThreadProcessId(h,&mut pid);
    if IsWindowVisible(h)!=0 || GetWindowLongPtrW(h,GWL_EXSTYLE) as u32 & WS_EX_LAYERED!=0
        || own_fallback(h) || !desktop_app(pid) || !GetPropW(h,MASK).is_null()
        || pipe.write_all(&(h as usize).to_ne_bytes()).is_err() || SetPropW(h,MASK,token)==0 { return; }
    MASKED.with_borrow_mut(|all| { all.retain(|&w| w!=h && IsWindow(w)!=0); all.push(h); });
    let (window,token)=(h as isize,token as isize);
    // A new style waits for the application, which is busy filling its dialog. The listener must not wait with it.
    let _=std::thread::Builder::new().spawn(move || {
        let h=window as HWND;
        let masked=|| GetPropW(h,MASK) as isize==token;
        if !masked() { return; }
        layered(h,true);
        if masked() { SetLayeredWindowAttributes(h,0,0,LWA_ALPHA); }
        // cleared in the meantime
        if !masked() { uncover(h); }
    });
}

unsafe fn layered(h:HWND, on:bool) {
    let style=GetWindowLongPtrW(h,GWL_EXSTYLE);
    let bit=WS_EX_LAYERED as isize;
    SetWindowLongPtrW(h,GWL_EXSTYLE,if on { style|bit } else { style & !bit });
}

unsafe fn uncover(h:HWND) {
    SetLayeredWindowAttributes(h,0,255,LWA_ALPHA);
    layered(h,false);
}

unsafe fn release(h:HWND, token:HANDLE) -> bool {
    if GetPropW(h,MASK)!=token { return false; }
    RemovePropW(h,MASK);
    // opaque at once, without waiting for the application
    SetLayeredWindowAttributes(h,0,255,LWA_ALPHA);
    true
}

/// Make `h` visible again, if it is masked.
pub unsafe fn clear(h:HWND, token:HANDLE) {
    MASKED.with_borrow_mut(|all| all.retain(|&w| w!=h));
    if release(h,token) {
        let window=h as isize;
        let _=std::thread::Builder::new().spawn(move || uncover(window as HWND));
    }
}

/// The picker serves one dialog at a time: others that are on screen by now stay with Windows.
pub unsafe fn clear_shown_except(h:HWND, token:HANDLE) {
    let others=MASKED.with_borrow(|all| all.iter().copied().filter(|&w| w!=h && IsWindowVisible(w)!=0).collect::<Vec<_>>());
    for w in others { clear(w,token); }
}

/// For the recovery process, after the companion is gone.
pub unsafe fn recover(h:HWND, token:HANDLE) {
    if release(h,token) { uncover(h); }
}
