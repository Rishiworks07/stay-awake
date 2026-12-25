use std::mem::size_of;

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

use crate::platform::PlatformMouse;
use crate::types::{AppError, MouseSupportStatus};

pub struct WindowsMouseManager;

impl WindowsMouseManager {
    fn cursor_and_virtual_bounds() -> Result<(i32, i32, i32, i32, i32, i32), AppError> {
        let mut pt = POINT { x: 0, y: 0 };
        let ok = unsafe { GetCursorPos(&mut pt) };
        if ok == 0 {
            return Err(AppError::MouseError(
                "Windows GetCursorPos failed (the desktop may be locked or disconnected).".into(),
            ));
        }

        let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let vw = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        let vh = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) };

        if vw <= 0 || vh <= 0 {
            return Err(AppError::MouseError(
                "Unable to determine Windows virtual display bounds.".into(),
            ));
        }

        Ok((pt.x, pt.y, vx, vy, vw, vh))
    }

    fn normalize_virtual(x: i32, y: i32, vx: i32, vy: i32, vw: i32, vh: i32) -> (i32, i32) {
        let max_x = (vw - 1).max(1) as i64;
        let max_y = (vh - 1).max(1) as i64;
        let clamped_x = x.clamp(vx, vx + vw - 1);
        let clamped_y = y.clamp(vy, vy + vh - 1);
        // Round to nearest absolute virtual-desktop coordinate in [0, 65535].
        let nx = (((clamped_x - vx) as i64 * 65535) + (max_x / 2)) / max_x;
        let ny = (((clamped_y - vy) as i64 * 65535) + (max_y / 2)) / max_y;
        (nx.clamp(0, 65535) as i32, ny.clamp(0, 65535) as i32)
    }
}

impl PlatformMouse for WindowsMouseManager {
    fn backend_name(&self) -> &str {
        "Windows SendInput"
    }

    fn support_status(&self) -> (MouseSupportStatus, String) {
        (
            MouseSupportStatus::Ready,
            "Win32 SendInput pointer movement is available (no clicks or key events).".into(),
        )
    }

    fn is_supported(&self) -> bool {
        true
    }

    fn is_ready(&self) -> bool {
        true
    }

    fn prepare(&self, _restore_token: Option<String>) -> Result<Option<String>, AppError> {
        let _ = Self::cursor_and_virtual_bounds()?;
        Ok(None)
    }

    fn move_relative(&self, dx: i32, dy: i32) -> Result<(), AppError> {
        if dx == 0 && dy == 0 {
            return Ok(());
        }

        let (x, y, vx, vy, vw, vh) = Self::cursor_and_virtual_bounds()?;
        let (norm_x, norm_y) = Self::normalize_virtual(x + dx, y + dy, vx, vy, vw, vh);

        // Strictly motion-only flags (zero button/click or keyboard events).
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: norm_x,
                    dy: norm_y,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(AppError::MouseError(
                "Windows SendInput was blocked (check if the desktop is locked or an elevated window has focus)."
                    .into(),
            ));
        }
        Ok(())
    }

    fn release(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_virtual_handles_negative_multi_monitor_bounds() {
        // Dual monitor: left display at x=-1920..0, primary at x=0..1920 -> vx=-1920, vw=3840, vh=1080.
        let (x0, y0) = WindowsMouseManager::normalize_virtual(-1920, 0, -1920, 0, 3840, 1080);
        assert_eq!((x0, y0), (0, 0));

        let (x1, y1) = WindowsMouseManager::normalize_virtual(1919, 1079, -1920, 0, 3840, 1080);
        assert_eq!((x1, y1), (65535, 65535));

        // Out-of-bounds values clamp cleanly.
        let (xc, yc) = WindowsMouseManager::normalize_virtual(-5000, 9999, -1920, 0, 3840, 1080);
        assert_eq!((xc, yc), (0, 65535));
    }
}
