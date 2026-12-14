//! 设置面板外点击关闭：低级鼠标钩子判断真实按下位置，非失焦、非移动。
//! setup 时在主线程一次性安装；回调里只在设置窗口可见时判断并隐藏。

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;

    use tauri::{AppHandle, Manager};
    use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetWindowRect, SetWindowsHookExW, MSLLHOOKSTRUCT,
        WH_MOUSE_LL, WM_LBUTTONDOWN, WM_NCLBUTTONDOWN, WM_NCRBUTTONDOWN, WM_RBUTTONDOWN,
    };

    thread_local! {
        static APP: RefCell<Option<AppHandle>> = const { RefCell::new(None) };
    }

    /// 判断点击是否落在设置面板外。直接用窗口矩形而非 WindowFromPoint：
    /// 系统可能返回盖在面板上的透明/分层窗口，导致面板内点击被误判成外部点击。
    fn clicked_outside(pt: POINT, app: &AppHandle) -> bool {
        let Some(settings) = app.get_webview_window("settings") else {
            return false;
        };
        if !settings.is_visible().unwrap_or(false) {
            return false;
        }
        let Ok(hwnd) = settings.hwnd() else {
            return false;
        };
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd.0, &mut rect) } == 0 {
            return false;
        }
        !(pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom)
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0
            && matches!(
                wparam as u32,
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN
            )
        {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            APP.with(|cell| {
                if let Some(app) = cell.borrow().as_ref() {
                    if clicked_outside(info.pt, app) {
                        if let Some(w) = app.get_webview_window("settings") {
                            let _ = w.hide();
                        }
                    }
                }
            });
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    /// 主线程（setup）调用一次：保存句柄并安装全局鼠标钩子。失败仅静默降级。
    pub fn init(app: &AppHandle) {
        APP.with(|cell| *cell.borrow_mut() = Some(app.clone()));
        unsafe {
            let instance: HINSTANCE = GetModuleHandleW(std::ptr::null());
            SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), instance, 0);
        }
    }
}

#[cfg(windows)]
pub use imp::init;

#[cfg(not(windows))]
pub fn init(_: &tauri::AppHandle) {}
