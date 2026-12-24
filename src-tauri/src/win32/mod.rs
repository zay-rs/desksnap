pub mod capture;
pub mod monitors;
pub mod restore;

use windows::Win32::{
    Foundation::RECT,
    System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
    UI::HiDpi::{
        SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    },
};

use crate::models::Rect;

/// Bereitet den aktuellen Thread für die Engine vor: physische Koordinaten
/// (Per-Monitor-V2) unabhängig vom Prozess-Manifest sowie COM.
pub struct ThreadScope {
    previous_dpi: DPI_AWARENESS_CONTEXT,
    com_initialized: bool,
}

impl ThreadScope {
    pub fn enter() -> Self {
        unsafe {
            Self {
                previous_dpi: SetThreadDpiAwarenessContext(
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                ),
                com_initialized: CoInitializeEx(None, COINIT_MULTITHREADED).is_ok(),
            }
        }
    }
}

impl Drop for ThreadScope {
    fn drop(&mut self) {
        unsafe {
            if self.com_initialized {
                CoUninitialize();
            }
            SetThreadDpiAwarenessContext(self.previous_dpi);
        }
    }
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Self {
        Self {
            x: r.left,
            y: r.top,
            width: r.right - r.left,
            height: r.bottom - r.top,
        }
    }
}

impl From<Rect> for RECT {
    fn from(r: Rect) -> Self {
        Self {
            left: r.x,
            top: r.y,
            right: r.x + r.width,
            bottom: r.y + r.height,
        }
    }
}

/// UTF-16-Puffer bis zur ersten Null.
fn wide_to_string(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}
