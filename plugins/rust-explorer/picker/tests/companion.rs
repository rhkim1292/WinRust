//! The real companion against real Windows dialogs, on a private, never switched-to desktop.
//! Stop your own companion first (`winrust-picker --stop`): a session runs only one.
use std::{fs,path::{Path,PathBuf},ptr::{null,null_mut},sync::{Arc,atomic::{AtomicBool,Ordering::SeqCst}},thread::{self,JoinHandle},time::{Duration,Instant}};
use windows_sys::{core::w, Win32::{Foundation::*,System::{StationsAndDesktops::*,Threading::*},
    UI::{Accessibility::NotifyWinEvent,Controls::Dialogs::*,WindowsAndMessaging::*}}};

const WAIT: Duration=Duration::from_secs(12);

fn wide(s:&str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

/// The companion on the desktop `name`; returns its process handle.
unsafe fn companion(name:&str) -> HANDLE { unsafe {
    let mut desk=wide(name);
    let si=STARTUPINFOW { cb:size_of::<STARTUPINFOW>() as u32,lpDesktop:desk.as_mut_ptr(), ..Default::default() };
    let mut pi=PROCESS_INFORMATION::default();
    let mut cmd=wide(&format!("\"{}\"",env!("CARGO_BIN_EXE_winrust-picker")));
    assert_ne!(CreateProcessW(null(),cmd.as_mut_ptr(),null(),null(),0,0,null(),null(),&si,&mut pi),0);
    CloseHandle(pi.hThread);
    // it exits at once when another one runs in this session
    assert_eq!(WaitForSingleObject(pi.hProcess,700),WAIT_TIMEOUT,"stop the running companion first");
    pi.hProcess
} }

struct Stop;

impl Drop for Stop {
    fn drop(&mut self) { let _=std::process::Command::new(env!("CARGO_BIN_EXE_winrust-picker")).arg("--stop").status(); }
}

/// An application with a window and a standard dialog of its own.
fn app(desktop:isize, folder:&Path, save:bool) -> JoinHandle<Option<PathBuf>> {
    let dir=wide(folder.to_str().unwrap());
    thread::spawn(move|| unsafe {
        assert_ne!(SetThreadDesktop(desktop as _),0);
        let window=CreateWindowExW(0,w!("STATIC"),w!("Browser"),WS_POPUP|WS_VISIBLE,0,0,1600,1000,null_mut(),null_mut(),null_mut(),null());
        assert!(!window.is_null());
        let filter=wide("All files (*.*)\0*.*\0");
        let mut file=[0u16;1024];
        let mut ofn=OPENFILENAMEW { lStructSize:size_of::<OPENFILENAMEW>() as u32,hwndOwner:window,lpstrFilter:filter.as_ptr(),
            lpstrFile:file.as_mut_ptr(),nMaxFile:1024,lpstrInitialDir:dir.as_ptr(),Flags:OFN_EXPLORER|OFN_NOCHANGEDIR, ..Default::default() };
        let ok=if save { GetSaveFileNameW(&mut ofn) } else { GetOpenFileNameW(&mut ofn) };
        DestroyWindow(window);
        (ok!=0).then(||String::from_utf16_lossy(&file[..file.iter().position(|&c|c==0).unwrap()]).into())
    })
}

unsafe fn native() -> HWND { unsafe { FindWindowW(w!("#32770"),null()) } }

/// What a person would see of `h`.
unsafe fn on_screen(h:HWND) -> bool { unsafe {
    if h.is_null() || IsWindowVisible(h)==0 { return false; }
    let (mut alpha,mut flags)=(255,0);
    GetLayeredWindowAttributes(h,null_mut(),&mut alpha,&mut flags)==0 || flags & LWA_ALPHA==0 || alpha!=0
} }

fn until<T>(what:&str, mut f:impl FnMut()->Option<T>) -> T {
    let start=Instant::now();
    loop {
        if let Some(x)=f() { return x; }
        assert!(start.elapsed()<WAIT,"no {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

unsafe fn picker() -> HWND {
    until("WinRust picker",|| unsafe { let h=FindWindowW(w!("WinRust.OpenPicker"),null()); (!h.is_null() && IsWindowVisible(h)!=0).then_some(h) })
}

/// Whether the picker `h` is above the window of the application.
unsafe fn on_top(h:HWND) -> bool { unsafe {
    let browser=FindWindowW(w!("STATIC"),w!("Browser"));
    let mut below=h;
    while !below.is_null() && below!=browser { below=GetWindow(below,GW_HWNDNEXT); }
    !browser.is_null() && below==browser
} }

/// The Windows dialog is there for the user and back to its own look; then cancel it.
unsafe fn usable(what:&str, app:JoinHandle<Option<PathBuf>>) { unsafe {
    let h=until(what,|| { let h=native(); on_screen(h).then_some(h) });
    until("plain window style",|| (GetWindowLongPtrW(h,GWL_EXSTYLE) as u32 & WS_EX_LAYERED==0).then_some(()));
    thread::sleep(Duration::from_millis(400));
    assert!(on_screen(h),"{what}: gone again");
    PostMessageW(h,WM_COMMAND,IDCANCEL as _,0);
    assert_eq!(app.join().unwrap(),None);
} }

/// For how long any Windows dialog was on screen until `stop`, and how long one was shown but transparent.
fn watch(desktop:isize, stop:Arc<AtomicBool>) -> JoinHandle<(Duration,Duration)> {
    thread::spawn(move|| unsafe {
        assert_ne!(SetThreadDesktop(desktop as _),0);
        let (mut seen,mut masked)=(Duration::ZERO,Duration::ZERO);
        while !stop.load(SeqCst) {
            let t=Instant::now();
            let h=native();
            let (visible,shown)=(!h.is_null() && IsWindowVisible(h)!=0,on_screen(h));
            thread::yield_now();
            if shown { seen+=t.elapsed(); } else if visible { masked+=t.elapsed(); }
        }
        (seen,masked)
    })
}

#[test]
#[ignore="creates an isolated Windows desktop, needs the companion to be stopped"]
fn windows_dialog_is_never_seen_before_the_picker_and_always_comes_back() {
    let root=std::env::temp_dir().join(format!("winrust-companion-{}",std::process::id()));
    fs::create_dir(&root).unwrap();
    let target=root.join("File 02.txt");
    fs::write(&target,b"sample").unwrap();
    unsafe {
        let name=format!("CompanionTest{}",std::process::id());
        let desk=CreateDesktopW(wide(&name).as_ptr(),null(),null(),0,GENERIC_ALL,null());
        assert!(!desk.is_null());
        let saved=GetThreadDesktop(GetCurrentThreadId());
        assert_ne!(SetThreadDesktop(desk),0);
        let desktop=desk as isize;
        let mut process=companion(&name);
        let stop_it=Stop;
        let watched=|f:&mut dyn FnMut()| {
            let stop=Arc::new(AtomicBool::new(false));
            let w=watch(desktop,stop.clone());
            f();
            stop.store(true,SeqCst);
            w.join().unwrap()
        };

        for choose in [true,false,true] {
            let (seen,_)=watched(&mut || {
                let open=app(desktop,&root,false);
                let h=picker();
                let has_focus=|id| { let mut i=GUITHREADINFO { cbSize:size_of::<GUITHREADINFO>() as u32, ..Default::default() };
                    GetGUIThreadInfo(GetWindowThreadProcessId(h,null_mut()),&mut i)!=0 && i.hwndFocus==GetDlgItem(h,id) };
                until("focus in the file name",|| has_focus(1004).then_some(()));
                // the application's window comes to the front, as after the second time Windows shows and hides the dialog
                let browser=FindWindowW(w!("STATIC"),w!("Browser"));
                thread::sleep(Duration::from_millis(300));
                SetWindowPos(h,HWND_BOTTOM,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE);
                assert!(!on_top(h));
                NotifyWinEvent(EVENT_SYSTEM_FOREGROUND,browser,OBJID_WINDOW,0);
                until("picker above the application",|| on_top(h).then_some(()));
                until("focus back in the file name",|| has_focus(1004).then_some(()));
                if choose {
                    until("folder",|| (SendDlgItemMessageW(h,1003,LB_GETCOUNT,0,0)==1).then_some(()));
                    SendDlgItemMessageW(h,1004,WM_SETTEXT,0,wide("File 02.txt").as_ptr() as _);
                }
                PostMessageW(h,WM_COMMAND,if choose { IDOK } else { IDCANCEL } as _,0);
                assert_eq!(open.join().unwrap(),choose.then(||target.clone()));
            });
            println!("choose {choose}: Windows dialog on screen for {:.1} ms",seen.as_secs_f64()*1e3);
            assert_eq!(seen,Duration::ZERO,"the Windows dialog flashed");
        }

        // Windows can show a dialog that was given back once more: the picker must not take it again.
        let runs=std::env::var("PICKER_RUNS").ok().and_then(|s|s.parse().ok()).unwrap_or(8);
        for i in 0..runs {
            let open=app(desktop,&root,false);
            let h=picker();
            thread::sleep(Duration::from_millis(i%3*200));
            PostMessageW(h,WM_COMMAND,1007,0);
            usable("Windows dialog on request",open);
        }

        let (_,masked)=watched(&mut || { let save=app(desktop,&root,true); usable("Save dialog",save); });
        println!("Save dialog held back for {:.1} ms",masked.as_secs_f64()*1e3);

        // The companion dies: behind an open picker, and with a dialog that Windows has not shown yet.
        for early in [false,true] {
            let open=app(desktop,&root,false);
            if early {
                until("masked dialog",|| { let h=native(); (!h.is_null() && !GetPropW(h,w!("WinRust.MaskedOpen")).is_null()).then_some(()) });
            } else { picker(); }
            assert_ne!(TerminateProcess(process,1),0);
            WaitForSingleObject(process,5000);
            CloseHandle(process);
            usable("Windows dialog after a crash",open);
            thread::sleep(Duration::from_millis(200));
            process=companion(&name);
        }

        drop(stop_it);
        assert_eq!(WaitForSingleObject(process,5000),WAIT_OBJECT_0);
        CloseHandle(process);
        SetThreadDesktop(saved);
        CloseDesktop(desk);
    }
    fs::remove_dir_all(root).unwrap();
}
