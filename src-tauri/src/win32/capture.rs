use std::path::Path;

use windows::{
    core::{w, BOOL, GUID, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND, LPARAM, PROPERTYKEY, RECT, TRUE},
        Graphics::{
            Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
            Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST},
        },
        Storage::Packaging::Appx::GetApplicationUserModelId,
        System::{
            Com::{CoTaskMemFree, StructuredStorage::PropVariantToStringAlloc},
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::{
            Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            WindowsAndMessaging::{
                EnumWindows, FindWindowExW, GetClassNameW, GetWindow, GetWindowLongPtrW,
                GetWindowPlacement, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
                IsIconic, IsWindowVisible, IsZoomed, GWL_EXSTYLE, GW_OWNER, WINDOWPLACEMENT,
                WPF_RESTORETOMAXIMIZED, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            },
        },
    },
};

use super::{monitors, wide_to_string};
use crate::models::{Rect, WindowEntry};

/// Desktop und Taskleisten.
const SHELL_CLASSES: [&str; 4] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Progman",
    "WorkerW",
];
/// Rahmenfenster, in dem UWP-Apps laufen. Es gehört ApplicationFrameHost.exe.
const UWP_FRAME_CLASS: &str = "ApplicationFrameWindow";
const PKEY_APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

pub struct LiveWindow {
    pub hwnd: HWND,
    pub entry: WindowEntry,
}

/// Alle echten Benutzer-Fenster des aktuellen virtuellen Desktops, von vorne nach hinten.
pub fn user_windows() -> Vec<LiveWindow> {
    unsafe extern "system" fn collect(hwnd: HWND, out: LPARAM) -> BOOL {
        let handles = unsafe { &mut *(out.0 as *mut Vec<HWND>) };
        handles.push(hwnd);
        TRUE
    }

    let mut handles: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut handles as isize));
    }
    handles
        .into_iter()
        .filter(|&hwnd| is_user_window(hwnd))
        .filter_map(|hwnd| Some((hwnd, describe(hwnd)?)))
        .zip(0..)
        .map(|((hwnd, entry), id)| LiveWindow {
            hwnd,
            entry: WindowEntry { id, ..entry },
        })
        .collect()
}

pub fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(rect.into())
}

pub fn placement(hwnd: HWND) -> Option<WINDOWPLACEMENT> {
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(hwnd, &mut placement) }.ok()?;
    Some(placement)
}

fn is_user_window(hwnd: HWND) -> bool {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() || process_id(hwnd) == std::process::id() {
        return false;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let has = |flag: u32| style & flag != 0;
    if has(WS_EX_TOOLWINDOW.0) {
        return false;
    }
    // Wie Alt+Tab: Dialoge (mit Besitzer) und nicht aktivierbare Overlays zählen
    // nur, wenn sie ausdrücklich in der Taskleiste erscheinen wollen.
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid());
    if (owned || has(WS_EX_NOACTIVATE.0)) && !has(WS_EX_APPWINDOW.0) {
        return false;
    }
    !is_cloaked(hwnd)
        && !title(hwnd).trim().is_empty()
        && !SHELL_CLASSES.contains(&class_name(hwnd).as_str())
}

/// `None`, wenn das Fenster inzwischen weg ist oder keiner App zugeordnet werden kann.
fn describe(hwnd: HWND) -> Option<WindowEntry> {
    let placement = placement(hwnd)?;

    let (dx, dy) =
        monitors::workspace_offset(unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) });
    let mut restore_rect = Rect::from(placement.rcNormalPosition);
    restore_rect.x += dx;
    restore_rect.y += dy;

    let is_minimized = unsafe { IsIconic(hwnd) }.as_bool();
    let is_maximized = if is_minimized {
        placement.flags.contains(WPF_RESTORETOMAXIMIZED)
    } else {
        unsafe { IsZoomed(hwnd) }.as_bool()
    };
    // Minimierte Fenster liegen technisch bei -32000/-32000.
    let rect = if is_minimized {
        restore_rect
    } else {
        window_rect(hwnd)?
    };
    if rect.width <= 0 || rect.height <= 0 {
        return None;
    }

    let (exe_path, app_id) = identify_app(hwnd)?;
    let process_name = Path::new(&exe_path)
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some(WindowEntry {
        id: 0,
        title: title(hwnd),
        exe_path,
        process_name,
        app_id,
        rect,
        visible_rect: if is_minimized {
            None
        } else {
            frame_bounds(hwnd)
        },
        restore_rect,
        is_maximized,
        is_minimized,
    })
}

/// Exe-Pfad und – bei Store-Apps – die App-ID.
fn identify_app(hwnd: HWND) -> Option<(String, Option<String>)> {
    if class_name(hwnd) != UWP_FRAME_CLASS {
        return process_info(process_id(hwnd));
    }
    // Minimierte UWP-Apps haben kein CoreWindow im Rahmen, die ID am Rahmen bleibt aber.
    let core = unsafe {
        FindWindowExW(
            Some(hwnd),
            None,
            w!("Windows.UI.Core.CoreWindow"),
            PCWSTR::null(),
        )
    };
    let app = core.ok().and_then(|core| process_info(process_id(core)));
    match (window_app_id(hwnd), app) {
        (Some(id), Some((exe, _))) => Some((exe, Some(id))),
        (Some(id), None) => Some((process_info(process_id(hwnd))?.0, Some(id))),
        (None, app) => app,
    }
}

fn process_info(pid: u32) -> Option<(String, Option<String>)> {
    struct Process(HANDLE);
    impl Drop for Process {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    let process =
        Process(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut path = vec![0u16; 32_768];
    let mut len = path.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;

    let mut id = [0u16; 256];
    let mut id_len = id.len() as u32;
    let result =
        unsafe { GetApplicationUserModelId(process.0, &mut id_len, Some(PWSTR(id.as_mut_ptr()))) };
    let app_id = (result == ERROR_SUCCESS).then(|| wide_to_string(&id));
    Some((String::from_utf16_lossy(&path[..len as usize]), app_id))
}

fn window_app_id(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_APP_USER_MODEL_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let id = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        id.filter(|id| !id.is_empty())
    }
}

/// Fensterrahmen, wie er zu sehen ist. `GetWindowRect` zählt die unsichtbaren
/// Ränder zum Greifen mit.
fn frame_bounds(hwnd: HWND) -> Option<Rect> {
    let mut bounds = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some(bounds.into())
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
    }
    .is_ok()
        && cloaked != 0
}

fn process_id(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    unsafe { GetWindowTextW(hwnd, &mut buffer) };
    wide_to_string(&buffer)
}

fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 257];
    unsafe { GetClassNameW(hwnd, &mut buffer) };
    wide_to_string(&buffer)
}
