use crate::engine::InputActivity;

#[derive(Default)]
pub struct InputMonitor {
    #[cfg(windows)]
    locked: bool,
}

impl InputMonitor {
    #[cfg(windows)]
    pub fn sample(&mut self) -> Option<InputActivity> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

        // 查询失败时保留上次锁定状态，避免把未知状态误认为解锁。
        if let Some(locked) = session_locked() {
            self.locked = locked;
        }
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // 安全：传入有效、长度已初始化的结构体；两个 API 使用同一计时基准。
        let idle_ms = unsafe {
            if GetLastInputInfo(&mut info) == 0 {
                if !self.locked {
                    return None;
                }
                0
            } else {
                // 处理系统运行约 49.7 天后的 u32 计数回绕。
                GetTickCount().wrapping_sub(info.dwTime)
            }
        };
        Some(InputActivity {
            idle_ms,
            locked: self.locked,
        })
    }

    #[cfg(not(windows))]
    pub fn sample(&mut self) -> Option<InputActivity> {
        None
    }
}

#[cfg(windows)]
fn session_locked() -> Option<bool> {
    use windows_sys::Win32::System::RemoteDesktop::{
        WTSActive, WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
        WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK,
    };

    let mut buffer = std::ptr::null_mut();
    let mut bytes = 0;
    // 安全：API 分配查询缓冲区；检查长度/级别后读取，并在所有成功路径释放。
    unsafe {
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut bytes,
        ) == 0
        {
            return None;
        }
        let locked = if !buffer.is_null() && bytes as usize >= std::mem::size_of::<WTSINFOEXW>() {
            let info = &*buffer.cast::<WTSINFOEXW>();
            (info.Level == 1).then(|| {
                let session = info.Data.WTSInfoExLevel1;
                session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32
                    || session.SessionState != WTSActive
            })
        } else {
            None
        };
        WTSFreeMemory(buffer.cast());
        locked
    }
}
