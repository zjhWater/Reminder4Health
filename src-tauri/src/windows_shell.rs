//! Windows 桌面集成：前台全屏检测（勿扰）与托盘气泡通知通道。
//! 检测结果由 ticker 每秒采样后注入纯状态机，便于单元测试。

/// 前台窗口是否为全屏：窗口矩形等于所在显示器矩形，排除自身与桌面外壳窗口。
#[cfg(windows)]
pub fn fullscreen_active() -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };

    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return false;
        }
        // 自己的挂件置顶时也会成为前台窗口，不算全屏
        let mut pid = 0u32;
        GetWindowThreadProcessId(foreground, &mut pid);
        if pid == GetCurrentProcessId() {
            return false;
        }
        // 桌面/外壳窗口铺满屏幕不代表用户在看全屏应用
        let mut class_buf = [0u16; 64];
        let class_len = GetClassNameW(foreground, class_buf.as_mut_ptr(), 64);
        if class_len > 0 {
            let class = String::from_utf16_lossy(&class_buf[..class_len as usize]).to_lowercase();
            if matches!(class.as_str(), "progman" | "workerw" | "shell_traywnd") {
                return false;
            }
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(foreground, &mut rect) == 0 {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let screen = info.rcMonitor;
        rect.left == screen.left
            && rect.top == screen.top
            && rect.right == screen.right
            && rect.bottom == screen.bottom
    }
}

#[cfg(not(windows))]
pub fn fullscreen_active() -> bool {
    false
}

/// 托盘气泡通道：一个隐藏（NIS_HIDDEN）的专用通知图标，只在勿扰时发气泡。
/// Windows 10/11 会把气泡转成系统通知展示，可能被专注助手拦截。
#[cfg(windows)]
pub struct Balloon {
    hwnd: isize,
}

#[cfg(windows)]
impl Balloon {
    /// 创建隐藏窗口并注册一个隐藏的托盘通知图标；失败返回 None（勿扰时静默降级）。
    pub fn new() -> Option<Self> {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_STATE, NIF_TIP, NIM_ADD, NIS_HIDDEN,
            NOTIFYICONDATAW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, LoadImageW, RegisterClassW, IMAGE_ICON,
            LR_DEFAULTSIZE, WM_APP, WNDCLASSW,
        };

        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "Reminder4HealthBalloon\0".encode_utf16().collect();
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = instance;
            wc.lpszClassName = class_name.as_ptr();
            if RegisterClassW(&wc) == 0 {
                return None;
            }
            let title: Vec<u16> = "Reminder4Health\0".encode_utf16().collect();
            // 安全：窗口永不显示，仅用于承载通知图标回调消息
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                0, // WS_OVERLAPPED
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return None;
            }
            // 优先用应用图标；加载失败不影响气泡
            let icon = LoadImageW(
                instance,
                std::ptr::dangling::<u16>(),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE,
            );
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_TIP | NIF_STATE | if icon.is_null() { 0 } else { NIF_ICON };
            nid.uCallbackMessage = WM_APP + 1;
            nid.hIcon = icon;
            nid.dwState = NIS_HIDDEN;
            nid.dwStateMask = NIS_HIDDEN;
            set_wide(&mut nid.szTip, "Reminder4Health");
            if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
                return None;
            }
            Some(Self { hwnd: hwnd as isize })
        }
    }

    /// 发一条气泡；标题/正文过长会被截断。
    pub fn show(&self, title: &str, body: &str) {
        use windows_sys::Win32::UI::Shell::{
            Shell_NotifyIconW, NIF_INFO, NIM_MODIFY, NIIF_INFO, NIIF_NOSOUND, NOTIFYICONDATAW,
        };

        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd as _;
            nid.uID = 1;
            nid.uFlags = NIF_INFO;
            set_wide(&mut nid.szInfoTitle, title);
            set_wide(&mut nid.szInfo, body);
            nid.dwInfoFlags = NIIF_INFO | NIIF_NOSOUND;
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }
}

#[cfg(windows)]
fn set_wide(buf: &mut [u16], value: &str) {
    let wide: Vec<u16> = value.encode_utf16().collect();
    let n = wide.len().min(buf.len() - 1);
    buf[..n].copy_from_slice(&wide[..n]);
    buf[n] = 0;
}
