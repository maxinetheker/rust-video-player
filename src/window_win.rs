use fltk::{prelude::*, window::Window};

#[cfg(target_os = "windows")]
pub fn force_taskbar_button(win: &Window) {
    type Hwnd = *mut std::ffi::c_void;

    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_APPWINDOW: isize = 0x0004_0000;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;

    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    unsafe extern "system" {
        fn GetWindowLongPtrW(h_wnd: Hwnd, n_index: i32) -> isize;
        fn SetWindowLongPtrW(h_wnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
        fn SetWindowPos(
            h_wnd: Hwnd,
            h_wnd_insert_after: Hwnd,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    let hwnd = win.raw_handle() as Hwnd;
    if hwnd.is_null() {
        return;
    }

    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex_style = (ex_style | WS_EX_APPWINDOW) & !WS_EX_TOOLWINDOW;
        if new_ex_style != ex_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex_style);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(target_os = "windows")]
pub fn show_window_native(win: &Window, cmd_show: i32) {
    type Hwnd = *mut std::ffi::c_void;

    unsafe extern "system" {
        fn ShowWindow(h_wnd: Hwnd, n_cmd_show: i32) -> i32;
    }

    let hwnd = win.raw_handle() as Hwnd;
    if hwnd.is_null() {
        return;
    }

    unsafe {
        ShowWindow(hwnd, cmd_show);
    }
}

#[cfg(target_os = "windows")]
pub fn is_maximized_native(win: &Window) -> bool {
    type Hwnd = *mut std::ffi::c_void;

    unsafe extern "system" {
        fn IsZoomed(h_wnd: Hwnd) -> i32;
    }

    let hwnd = win.raw_handle() as Hwnd;
    if hwnd.is_null() {
        return false;
    }

    unsafe { IsZoomed(hwnd) != 0 }
}

#[cfg(not(target_os = "windows"))]
pub fn force_taskbar_button(_win: &Window) {}

#[cfg(not(target_os = "windows"))]
pub fn show_window_native(_win: &Window, _cmd_show: i32) {}

#[cfg(not(target_os = "windows"))]
pub fn is_maximized_native(_win: &Window) -> bool {
    false
}
