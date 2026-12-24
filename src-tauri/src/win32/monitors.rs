use windows::{
    core::BOOL,
    Win32::{
        Foundation::{LPARAM, RECT, TRUE},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
        },
        UI::WindowsAndMessaging::MONITORINFOF_PRIMARY,
    },
};

use super::wide_to_string;
use crate::models::{MonitorInfo, Rect};

pub fn list() -> Vec<MonitorInfo> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        out: LPARAM,
    ) -> BOOL {
        let handles = unsafe { &mut *(out.0 as *mut Vec<HMONITOR>) };
        handles.push(monitor);
        TRUE
    }

    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut handles as isize));
    }
    handles
        .into_iter()
        .filter_map(info)
        .map(|info| {
            let bounds = Rect::from(info.monitorInfo.rcMonitor);
            MonitorInfo {
                name: wide_to_string(&info.szDevice),
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
                is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            }
        })
        .collect()
}

/// Arbeitsbereich (ohne Taskleiste).
pub fn work_area(monitor: HMONITOR) -> Option<Rect> {
    info(monitor).map(|i| i.monitorInfo.rcWork.into())
}

/// Versatz zwischen Bildschirm- und „Workspace"-Koordinaten, wie sie
/// `WINDOWPLACEMENT` verwendet (ungleich 0 bei Taskleiste oben oder links).
pub fn workspace_offset(monitor: HMONITOR) -> (i32, i32) {
    info(monitor).map_or((0, 0), |i| {
        let MONITORINFO {
            rcMonitor, rcWork, ..
        } = i.monitorInfo;
        (rcWork.left - rcMonitor.left, rcWork.top - rcMonitor.top)
    })
}

fn info(monitor: HMONITOR) -> Option<MONITORINFOEXW> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }
        .as_bool()
        .then_some(info)
}
