use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{E_ACCESSDENIED, HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::{
        MonitorFromRect, MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTONULL,
    },
    UI::WindowsAndMessaging::{
        GetWindowLongPtrW, IsHungAppWindow, IsIconic, IsWindowVisible, IsZoomed,
        SendMessageTimeoutW, SetWindowPlacement, SetWindowPos, ShowWindowAsync, GWL_EXSTYLE,
        HWND_NOTOPMOST, HWND_TOPMOST, SMTO_ABORTIFHUNG, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, SW_SHOWMINIMIZED,
        SW_SHOWMINNOACTIVE, WINDOWPLACEMENT, WM_NULL, WPF_ASYNCWINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED, WS_EX_TOPMOST,
    },
};

use super::{
    capture::{placement, user_windows, window_rect, LiveWindow},
    monitors,
};
use crate::models::{Rect, RestoreOutcome, RestoreStatus, WindowEntry};

const LAUNCH_TIMEOUT: Duration = Duration::from_secs(15);
/// Öffnet das Hauptfenster, auch wenn Steam schon im Infobereich läuft.
const STEAM_OPEN_MAIN: &str = "steam://open/main";
const POLL_INTERVAL: Duration = Duration::from_millis(150);
/// So lange wird ein neues Fenster beobachtet: Splash-Screens verschwinden wieder,
/// und manche Apps setzen kurz nach dem Start ihre eigene Position.
const SETTLE_TIME: Duration = Duration::from_millis(1500);

/// Stellt die Fenster wieder her. Blockiert, bis alle Apps da sind oder das Timeout
/// abläuft, und gehört deshalb auf einen Hintergrund-Thread.
pub fn restore(saved: &[WindowEntry], minimize_others: bool) -> Vec<RestoreOutcome> {
    let entries: Vec<WindowEntry> = saved.iter().map(fit_to_monitors).collect();
    let live = user_windows();
    let assigned = match_windows(&entries, &live);
    let mut outcomes: Vec<Option<Outcome>> = vec![None; entries.len()];

    if minimize_others {
        minimize_unassigned(&live, &assigned);
    }
    // Starten vor dem Positionieren, damit die Apps parallel laden.
    let mut pending = launch_missing(&entries, &live, &assigned, &mut outcomes);

    let mut windows: Vec<Option<HWND>> = vec![None; entries.len()];
    for (i, window) in assigned.iter().enumerate() {
        if let Some(w) = window {
            let hwnd = live[*w].hwnd;
            windows[i] = Some(hwnd);
            outcomes[i] = Some(Outcome::placed(
                RestoreStatus::Moved,
                place(hwnd, &entries[i]),
            ));
        }
    }
    raise_in_order(&entries, &windows);
    if !pending.is_empty() {
        await_launched(&entries, &live, &mut pending, &mut outcomes, &mut windows);
        raise_in_order(&entries, &windows);
    }

    saved
        .iter()
        .zip(outcomes)
        .map(|(entry, outcome)| {
            let outcome = outcome.unwrap_or_else(|| {
                Outcome::new(
                    RestoreStatus::Missing,
                    "Fenster ist nicht rechtzeitig erschienen",
                )
            });
            RestoreOutcome {
                window_id: entry.id,
                title: entry.title.clone(),
                process_name: entry.process_name.clone(),
                status: outcome.status,
                message: outcome.message,
            }
        })
        .collect()
}

#[derive(Clone)]
struct Outcome {
    status: RestoreStatus,
    message: Option<String>,
}

impl Outcome {
    fn new(status: RestoreStatus, message: impl Into<String>) -> Self {
        Self {
            status,
            message: Some(message.into()),
        }
    }

    fn placed(status: RestoreStatus, result: Result<(), String>) -> Self {
        match result {
            Ok(()) => Self {
                status,
                message: None,
            },
            Err(message) => Self::new(RestoreStatus::Failed, message),
        }
    }
}

// --- Zuordnung ---------------------------------------------------------------

fn same_app(a: &WindowEntry, b: &WindowEntry) -> bool {
    match (&a.app_id, &b.app_id) {
        (Some(a), Some(b)) => a == b,
        _ => a.exe_path.to_lowercase() == b.exe_path.to_lowercase(),
    }
}

/// Ordnet jedem Eintrag höchstens ein Fenster derselben App zu. Gleiche Titel haben
/// Vorrang, der Rest folgt der Z-Reihenfolge.
fn match_windows(entries: &[WindowEntry], live: &[LiveWindow]) -> Vec<Option<usize>> {
    let mut assigned = vec![None; entries.len()];
    let mut used = vec![false; live.len()];
    for exact_title in [true, false] {
        for (entry, slot) in entries.iter().zip(&mut assigned) {
            if slot.is_some() {
                continue;
            }
            *slot = live.iter().enumerate().position(|(i, window)| {
                !used[i]
                    && same_app(entry, &window.entry)
                    && (!exact_title || entry.title == window.entry.title)
            });
            if let Some(i) = *slot {
                used[i] = true;
            }
        }
    }
    assigned
}

fn minimize_unassigned(live: &[LiveWindow], assigned: &[Option<usize>]) {
    for (i, window) in live.iter().enumerate() {
        if !assigned.contains(&Some(i)) && !window.entry.is_minimized {
            let _ = unsafe { ShowWindowAsync(window.hwnd, SW_SHOWMINNOACTIVE) };
        }
    }
}

// --- Starten -----------------------------------------------------------------

/// Eintrag, dessen App gerade startet.
struct Pending {
    index: usize,
    started: Instant,
    placed: Option<(HWND, Instant)>,
}

/// Startet jede fehlende App genau einmal, auch wenn mehrere Fenster gespeichert sind.
fn launch_missing(
    entries: &[WindowEntry],
    live: &[LiveWindow],
    assigned: &[Option<usize>],
    outcomes: &mut [Option<Outcome>],
) -> Vec<Pending> {
    let mut launched: Vec<(usize, Result<Instant, String>)> = Vec::new();
    let mut pending = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if assigned[index].is_some() {
            continue;
        }
        if live.iter().any(|window| same_app(entry, &window.entry)) {
            outcomes[index] = Some(Outcome::new(
                RestoreStatus::Missing,
                "Die App läuft, hat aber weniger Fenster als gespeichert",
            ));
            continue;
        }
        let known = launched
            .iter()
            .find(|(other, _)| same_app(entry, &entries[*other]));
        let result = match known {
            Some((_, result)) => result.clone(),
            None => {
                let result = launch(entry).map(|()| Instant::now());
                launched.push((index, result.clone()));
                result
            }
        };
        match result {
            Ok(started) => pending.push(Pending {
                index,
                started,
                placed: None,
            }),
            Err(message) => outcomes[index] = Some(Outcome::new(RestoreStatus::Failed, message)),
        }
    }
    pending
}

fn launch(entry: &WindowEntry) -> Result<(), String> {
    launch_command(entry)?
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("Die App konnte nicht gestartet werden: {e}"))
}

fn launch_command(entry: &WindowEntry) -> Result<Command, String> {
    if let Some(app_id) = &entry.app_id {
        return open_with_explorer(&format!("shell:AppsFolder\\{app_id}"));
    }
    let exe = Path::new(&entry.exe_path);
    if is_steam(entry) {
        return match find_steam(exe) {
            Some(steam) => {
                let mut command = Command::new(steam);
                command.arg(STEAM_OPEN_MAIN);
                Ok(command)
            }
            None => open_with_explorer(STEAM_OPEN_MAIN),
        };
    }
    if !exe.is_absolute() || !exe.is_file() {
        return Err(format!("{} wurde nicht gefunden", entry.exe_path));
    }
    let mut command = Command::new(exe);
    if let Some(dir) = exe.parent() {
        command.current_dir(dir);
    }
    Ok(command)
}

fn open_with_explorer(target: &str) -> Result<Command, String> {
    let windir = std::env::var_os("WINDIR").ok_or("%WINDIR% ist nicht gesetzt")?;
    let mut command = Command::new(Path::new(&windir).join("explorer.exe"));
    command.arg(target);
    Ok(command)
}

/// Steam zeigt seine Fenster über steamwebhelper.exe, das nur steam.exe starten kann.
fn is_steam(entry: &WindowEntry) -> bool {
    entry
        .process_name
        .eq_ignore_ascii_case("steamwebhelper.exe")
}

/// steamwebhelper.exe liegt mehrere Ebenen unter steam.exe (bin/cef/cef.win64).
fn find_steam(helper: &Path) -> Option<PathBuf> {
    helper
        .ancestors()
        .skip(1)
        .map(|dir| dir.join("steam.exe"))
        .find(|exe| exe.is_file())
}

/// Wartet auf die Fenster gestarteter Apps und positioniert sie.
fn await_launched(
    entries: &[WindowEntry],
    before: &[LiveWindow],
    pending: &mut Vec<Pending>,
    outcomes: &mut [Option<Outcome>],
    windows: &mut [Option<HWND>],
) {
    while !pending.is_empty() {
        // Splash-Screen verschwunden: weiter auf das Hauptfenster warten.
        for p in pending.iter_mut() {
            if p.placed
                .is_some_and(|(hwnd, _)| !unsafe { IsWindowVisible(hwnd) }.as_bool())
            {
                p.placed = None;
                windows[p.index] = None;
                outcomes[p.index] = None;
            }
        }

        let mut candidates = user_windows();
        candidates.retain(|window| {
            !before.iter().any(|b| b.hwnd == window.hwnd)
                && !pending
                    .iter()
                    .any(|p| p.placed.is_some_and(|(hwnd, _)| hwnd == window.hwnd))
                // Steam zeigt beim Start sekundenlang Anmelde- und Update-Fenster. Sie
                // gehören demselben Prozess und sind nur am Titel zu unterscheiden.
                && (!is_steam(&window.entry)
                    || pending
                        .iter()
                        .any(|p| entries[p.index].title == window.entry.title))
        });
        let waiting: Vec<usize> = (0..pending.len())
            .filter(|&i| pending[i].placed.is_none())
            .collect();
        let wanted: Vec<WindowEntry> = waiting
            .iter()
            .map(|&i| entries[pending[i].index].clone())
            .collect();
        for (&i, window) in waiting.iter().zip(match_windows(&wanted, &candidates)) {
            if let Some(w) = window {
                let hwnd = candidates[w].hwnd;
                let p = &mut pending[i];
                outcomes[p.index] = Some(Outcome::placed(
                    RestoreStatus::Launched,
                    place(hwnd, &entries[p.index]),
                ));
                p.placed = Some((hwnd, Instant::now()));
                windows[p.index] = Some(hwnd);
            }
        }

        // Apps, die eines ihrer Fenster schon länger zeigen, öffnen meist keine weiteren.
        let settled: Vec<usize> = pending
            .iter()
            .filter(|p| p.placed.is_some_and(|(_, at)| at.elapsed() >= SETTLE_TIME))
            .map(|p| p.index)
            .collect();
        pending.retain(|p| {
            let entry = &entries[p.index];
            let timed_out = p.started.elapsed() >= LAUNCH_TIMEOUT;
            match p.placed {
                Some((hwnd, at)) if timed_out || at.elapsed() >= SETTLE_TIME => {
                    if !is_placed(hwnd, entry) {
                        outcomes[p.index] =
                            Some(Outcome::placed(RestoreStatus::Launched, place(hwnd, entry)));
                    }
                    false
                }
                Some(_) => true,
                None => !timed_out && !settled.iter().any(|&s| same_app(entry, &entries[s])),
            }
        });
        if !pending.is_empty() {
            sleep(POLL_INTERVAL);
        }
    }
}

// --- Positionieren -----------------------------------------------------------

/// Bringt ein Fenster in den gespeicherten Zustand. Alle Aufrufe sind asynchron,
/// damit eine hängende App DeskSnap nicht blockiert.
fn place(hwnd: HWND, entry: &WindowEntry) -> Result<(), String> {
    if unsafe { IsHungAppWindow(hwnd) }.as_bool() {
        return Err("Die App reagiert nicht".into());
    }
    if entry.is_minimized {
        return place_minimized(hwnd, entry);
    }
    if !is_placed(hwnd, entry) {
        leave_min_max(hwnd)?;
        if entry.is_maximized {
            move_to(hwnd, entry.restore_rect)?;
            let _ = unsafe { ShowWindowAsync(hwnd, SW_MAXIMIZE) };
            wait_until(1000, || is_placed(hwnd, entry));
        } else {
            move_to(hwnd, entry.rect)?;
        }
    }
    if is_placed(hwnd, entry) {
        Ok(())
    } else {
        Err("Die App hat Position oder Größe nicht exakt übernommen".into())
    }
}

/// Setzt Normalposition und Minimierung in einem Schritt, ohne dass das Fenster aufblitzt.
fn place_minimized(hwnd: HWND, entry: &WindowEntry) -> Result<(), String> {
    let (dx, dy) = monitors::workspace_offset(nearest_monitor(entry.restore_rect));
    let mut normal = entry.restore_rect;
    normal.x -= dx;
    normal.y -= dy;
    let (flags, show) = if entry.is_maximized {
        // Windows wertet WPF_RESTORETOMAXIMIZED nur mit SW_SHOWMINIMIZED aus.
        (
            WPF_ASYNCWINDOWPLACEMENT | WPF_RESTORETOMAXIMIZED,
            SW_SHOWMINIMIZED,
        )
    } else {
        (WPF_ASYNCWINDOWPLACEMENT, SW_SHOWMINNOACTIVE)
    };
    let target = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        flags,
        showCmd: show.0 as u32,
        rcNormalPosition: normal.into(),
        ..Default::default()
    };
    unsafe { SetWindowPlacement(hwnd, &target) }.map_err(describe_error)?;
    if wait_until(500, || is_placed(hwnd, entry)) {
        return Ok(());
    }
    if entry.is_maximized {
        // Manchmal verwirft Windows WPF_RESTORETOMAXIMIZED. Wird ein maximiertes Fenster
        // minimiert, setzt Windows das Merkmal selbst.
        let _ = unsafe { ShowWindowAsync(hwnd, SW_MAXIMIZE) };
        wait_until(500, || is_zoomed(hwnd) && !is_iconic(hwnd));
        let _ = unsafe { ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE) };
        if wait_until(500, || is_placed(hwnd, entry)) {
            return Ok(());
        }
    }
    Err("Fenster ließ sich nicht minimieren".into())
}

/// Stellt die gespeicherte Reihenfolge her, von hinten nach vorne. Erst wenn alle Fenster
/// stehen, weil sich wiederhergestellte Fenster von selbst nach vorne drängen.
fn raise_in_order(entries: &[WindowEntry], windows: &[Option<HWND>]) {
    for (entry, window) in entries.iter().zip(windows).rev() {
        if let (Some(hwnd), false) = (window, entry.is_minimized) {
            raise(*hwnd);
        }
    }
}

/// Holt ein Fenster nach vorne, ohne ihm den Fokus zu geben. `HWND_TOP` ignoriert Windows,
/// wenn DeskSnap im Hintergrund ist, also bei Tastenkürzel und Tray. Der kurze Umweg über
/// „immer im Vordergrund" wirkt auch dann.
pub fn raise(hwnd: HWND) {
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if style & WS_EX_TOPMOST.0 != 0 {
        return;
    }
    // Synchron, sonst überholen sich die Fenster verschiedener Apps. Eine App, die nicht
    // antwortet, würde dabei blockieren und wird deshalb ausgelassen.
    let responds = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_NULL,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            200,
            None,
        )
    };
    if responds.0 == 0 {
        return;
    }
    for order in [HWND_TOPMOST, HWND_NOTOPMOST] {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(hwnd, Some(order), 0, 0, 0, 0, flags) };
    }
}

fn leave_min_max(hwnd: HWND) -> Result<(), String> {
    let is_normal = || !is_iconic(hwnd) && !is_zoomed(hwnd);
    // Minimiert -> maximiert -> normal braucht zwei Schritte.
    for _ in 0..4 {
        if is_normal() {
            return Ok(());
        }
        let _ = unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
        wait_until(400, is_normal);
    }
    if is_normal() {
        Ok(())
    } else {
        Err("Fenster ließ sich nicht wiederherstellen (läuft die App als Administrator?)".into())
    }
}

/// Wechselt ein Fenster auf einen Monitor mit anderer Skalierung, passt die App danach
/// oft selbst ihre Größe an (WM_DPICHANGED). Deshalb wird geprüft und nachgesetzt.
fn move_to(hwnd: HWND, target: Rect) -> Result<(), String> {
    let reached = || window_rect(hwnd) == Some(target);
    for _ in 0..4 {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS;
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                target.x,
                target.y,
                target.width,
                target.height,
                flags,
            )
        }
        .map_err(describe_error)?;
        if wait_until(200, reached) {
            sleep(Duration::from_millis(30));
            if reached() {
                break;
            }
        }
    }
    Ok(())
}

fn is_placed(hwnd: HWND, entry: &WindowEntry) -> bool {
    if entry.is_minimized {
        // Windows setzt das Merkmal erst kurz nach dem Minimieren.
        return is_iconic(hwnd)
            && placement(hwnd)
                .is_some_and(|p| p.flags.contains(WPF_RESTORETOMAXIMIZED) == entry.is_maximized);
    }
    if is_iconic(hwnd) || is_zoomed(hwnd) != entry.is_maximized {
        return false;
    }
    if entry.is_maximized {
        let current = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
        current == nearest_monitor(entry.rect)
    } else {
        window_rect(hwnd) == Some(entry.rect)
    }
}

/// Holt Fenster zurück, deren Monitor nicht mehr angeschlossen ist, und sorgt dafür,
/// dass maximierte Fenster auf dem richtigen Monitor maximiert werden.
fn fit_to_monitors(entry: &WindowEntry) -> WindowEntry {
    let mut entry = entry.clone();
    for rect in [&mut entry.rect, &mut entry.restore_rect] {
        let native = RECT::from(*rect);
        if unsafe { MonitorFromRect(&native, MONITOR_DEFAULTTONULL) }.is_invalid() {
            if let Some(area) = monitors::work_area(nearest_monitor(*rect)) {
                *rect = clamp_into(*rect, area);
            }
        }
    }
    if entry.is_maximized && !entry.is_minimized {
        let monitor = nearest_monitor(entry.rect);
        if nearest_monitor(entry.restore_rect) != monitor {
            if let Some(area) = monitors::work_area(monitor) {
                entry.restore_rect = clamp_into(entry.restore_rect, area);
            }
        }
    }
    entry
}

fn clamp_into(rect: Rect, area: Rect) -> Rect {
    let width = rect.width.min(area.width);
    let height = rect.height.min(area.height);
    Rect {
        x: rect.x.clamp(area.x, area.x + area.width - width),
        y: rect.y.clamp(area.y, area.y + area.height - height),
        width,
        height,
    }
}

fn nearest_monitor(rect: Rect) -> HMONITOR {
    unsafe { MonitorFromRect(&rect.into(), MONITOR_DEFAULTTONEAREST) }
}

fn is_iconic(hwnd: HWND) -> bool {
    unsafe { IsIconic(hwnd) }.as_bool()
}

fn is_zoomed(hwnd: HWND) -> bool {
    unsafe { IsZoomed(hwnd) }.as_bool()
}

fn wait_until(timeout_ms: u64, condition: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if condition() {
            return true;
        }
        if start.elapsed() >= Duration::from_millis(timeout_ms) {
            return false;
        }
        sleep(Duration::from_millis(10));
    }
}

fn describe_error(error: windows::core::Error) -> String {
    if error.code() == E_ACCESSDENIED {
        "Zugriff verweigert: Die App läuft als Administrator".into()
    } else {
        format!("Windows-Fehler: {}", error.message())
    }
}

#[cfg(test)]
mod tests;
