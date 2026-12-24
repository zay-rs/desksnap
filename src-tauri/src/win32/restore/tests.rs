use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
};

use super::*;
use crate::win32::ThreadScope;

const AREA: Rect = Rect {
    x: 0,
    y: 0,
    width: 1920,
    height: 1040,
};

fn entry(exe: &str, title: &str) -> WindowEntry {
    let rect = Rect {
        x: 0,
        y: 0,
        width: 100,
        height: 100,
    };
    WindowEntry {
        id: 0,
        title: title.into(),
        exe_path: exe.into(),
        process_name: exe.into(),
        app_id: None,
        rect,
        visible_rect: None,
        restore_rect: rect,
        is_maximized: false,
        is_minimized: false,
    }
}

fn live(exe: &str, title: &str) -> LiveWindow {
    LiveWindow {
        hwnd: HWND::default(),
        entry: entry(exe, title),
    }
}

#[test]
fn matching_prefers_title_and_uses_each_window_once() {
    let entries = [
        entry(r"C:\A.exe", "eins"),
        entry(r"C:\A.exe", "zwei"),
        entry(r"C:\A.exe", "drei"),
    ];
    let windows = [
        live(r"C:\b.exe", "eins"),
        live(r"c:\a.EXE", "zwei"),
        live(r"C:\A.exe", "neu"),
    ];
    assert_eq!(match_windows(&entries, &windows), [Some(2), Some(1), None]);
}

#[test]
fn store_apps_match_by_app_id_across_updates() {
    let mut old = entry(r"C:\WindowsApps\App_1.0\app.exe", "x");
    let mut new = live(r"C:\WindowsApps\App_1.1\app.exe", "x");
    old.app_id = Some("App!Main".into());
    new.entry.app_id = Some("App!Main".into());
    assert_eq!(match_windows(&[old], &[new]), [Some(0)]);
}

#[test]
fn clamping_keeps_windows_inside_area() {
    let lost = Rect {
        x: 2500,
        y: -900,
        width: 800,
        height: 2000,
    };
    assert_eq!(
        clamp_into(lost, AREA),
        Rect {
            x: 1120,
            y: 0,
            width: 800,
            height: 1040
        }
    );
}

#[test]
fn steam_helper_is_launched_through_steam_exe() {
    let root = std::env::temp_dir().join(format!("desksnap-steam-{}", std::process::id()));
    let helper_dir = root.join(r"bin\cef\cef.win64");
    std::fs::create_dir_all(&helper_dir).unwrap();
    std::fs::write(root.join("steam.exe"), "").unwrap();
    let helper = helper_dir.join("steamwebhelper.exe");
    let steam = WindowEntry {
        process_name: "steamwebhelper.exe".into(),
        ..entry(helper.to_str().unwrap(), "Steam")
    };

    let command = launch_command(&steam).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(command.get_program(), root.join("steam.exe"));
    assert_eq!(command.get_args().collect::<Vec<_>>(), [STEAM_OPEN_MAIN]);

    let fallback = launch_command(&steam).unwrap();
    assert!(Path::new(fallback.get_program()).ends_with("explorer.exe"));
    assert_eq!(fallback.get_args().collect::<Vec<_>>(), [STEAM_OPEN_MAIN]);
}

#[test]
fn launching_unknown_exe_fails() {
    let outcome = restore(&[entry(r"C:\gibt\es\nicht.exe", "x")], false);
    assert_eq!(outcome[0].status, RestoreStatus::Failed);
}

/// Zeigt, was `capture` gerade erfasst. Verändert nichts.
/// `cargo test -- --ignored --nocapture live_capture`
#[test]
#[ignore = "liest den echten Desktop"]
fn live_capture() {
    let _scope = ThreadScope::enter();
    println!("{:#?}", monitors::list());
    for w in user_windows() {
        let e = w.entry;
        println!(
            "{:<28} max={:<5} min={:<5} {:?} app_id={:?}",
            e.process_name, e.is_maximized, e.is_minimized, e.rect, e.app_id
        );
    }
}

/// Startet die Test-App aus DESKSNAP_TEST_EXE und prüft alle Zustandswechsel an ihr.
/// Andere Fenster werden nicht angefasst.
#[test]
#[ignore = "öffnet und bewegt ein echtes Fenster"]
fn live_restore() {
    let exe = std::env::var("DESKSNAP_TEST_EXE").expect("DESKSNAP_TEST_EXE fehlt");
    let _scope = ThreadScope::enter();
    let find = || {
        user_windows()
            .into_iter()
            .find(|w| same_app(&w.entry, &entry(&exe, "")))
    };
    assert!(find().is_none(), "Test-App läuft schon");

    let mut wanted = Vec::new();
    for monitor in monitors::list() {
        let rect = Rect {
            x: monitor.x + 120,
            y: monitor.y + 90,
            width: 640,
            height: 480,
        };
        let normal = WindowEntry {
            rect,
            restore_rect: rect,
            ..entry(&exe, "")
        };
        let bounds = Rect {
            x: monitor.x,
            y: monitor.y,
            width: monitor.width,
            height: monitor.height,
        };
        let maximized = WindowEntry {
            rect: bounds,
            is_maximized: true,
            ..normal.clone()
        };
        let minimized = WindowEntry {
            is_minimized: true,
            ..normal.clone()
        };
        let min_from_max = WindowEntry {
            is_maximized: true,
            ..minimized.clone()
        };
        // Jeder Übergang, auch direkt zwischen maximiert und minimiert.
        for e in [
            &normal,
            &maximized,
            &normal,
            &minimized,
            &normal,
            &min_from_max,
            &normal,
            &maximized,
            &minimized,
            &maximized,
            &min_from_max,
            &maximized,
        ] {
            wanted.push(e.clone());
        }
    }

    // Auch der Rückweg zum ersten Monitor zählt (andere Skalierung).
    wanted.push(wanted[0].clone());
    wanted.push(wanted[wanted.len() - 2].clone());
    wanted.push(wanted[0].clone());

    for (step, target) in wanted.iter().enumerate() {
        let start = Instant::now();
        let outcome = &restore(std::slice::from_ref(target), false)[0];
        let expected = if step == 0 {
            RestoreStatus::Launched
        } else {
            RestoreStatus::Moved
        };
        println!(
            "Schritt {step}: {:?} in {:?}",
            outcome.status,
            start.elapsed()
        );
        assert_eq!(
            (outcome.status, &outcome.message),
            (expected, &None),
            "Schritt {step}"
        );

        let actual = find().expect("Fenster fehlt").entry;
        assert_eq!(
            (
                actual.is_maximized,
                actual.is_minimized,
                actual.restore_rect
            ),
            (
                target.is_maximized,
                target.is_minimized,
                target.restore_rect
            ),
            "Schritt {step}"
        );
        if !target.is_maximized {
            assert_eq!(actual.rect, target.rect, "Schritt {step}");
        }
    }

    let own = [find().unwrap()];
    minimize_unassigned(&own, &[]);
    assert!(wait_until(1000, || is_iconic(own[0].hwnd)));
    unsafe { PostMessageW(Some(own[0].hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
}
