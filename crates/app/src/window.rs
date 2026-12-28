//! Les deux fenêtres. L'overlay est une fenêtre Windows normale, posée au-dessus du jeu :
//! rien n'est ajouté dans le jeu.

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use tauri::{
    AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};

use crate::{App, lock};

pub const TITLE: &str = "Zek Speedrun Companion";
/// Taille de la maquette, avec une marge pour l'ombre.
const WIDTH: f64 = 404.0 + 2.0 * MARGIN;
const HEIGHT: f64 = 334.0 + 2.0 * MARGIN;
const COMPACT_HEIGHT: f64 = 94.0 + 2.0 * MARGIN;
const MARGIN: f64 = 16.0;

/// L'overlay garde la même place à l'écran en 1080p, 1440p et 4K. La maquette est en 1440p.
/// En dessous de 85 %, le texte serait trop petit.
fn overlay_factor(screen_height: u32) -> f64 {
    (f64::from(screen_height) / 1440.0).clamp(0.85, 3.0)
}

/// Agrandit la fenêtre principale sur un écran 4K que Windows n'agrandit pas déjà.
fn main_zoom(screen_height: u32, windows_scale: f64) -> f64 {
    (f64::from(screen_height) / windows_scale / 1440.0).clamp(1.0, 2.0)
}

/// Taille de départ, sans dépasser l'espace libre de l'écran.
fn main_size(zoom: f64, free: LogicalSize<f64>) -> LogicalSize<f64> {
    LogicalSize::new(
        (1360.0 * zoom).min(free.width - 40.0),
        (900.0 * zoom).min(free.height - 50.0),
    )
}

fn zoom_for(monitor: &Monitor) -> f64 {
    main_zoom(monitor.size().height, monitor.scale_factor())
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let monitor = app.primary_monitor()?;
    let zoom = monitor.as_ref().map_or(1.0, zoom_for);
    let size = monitor.map_or(LogicalSize::new(1360.0, 900.0), |monitor| {
        let free = monitor.work_area().size;
        main_size(zoom, free.to_logical(monitor.scale_factor()))
    });
    let main = build(|| {
        WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .title(TITLE)
            .inner_size(size.width, size.height)
            .min_inner_size(960.0 * zoom, 560.0 * zoom)
            // La barre du haut est dessinée par le logiciel.
            .decorations(false)
            .background_color(tauri::window::Color(11, 14, 18, 255))
            .center()
    })?;
    main.set_zoom(zoom)?;
    let handle = app.clone();
    let window = main.clone();
    let shown = Mutex::new(zoom);
    main.on_window_event(move |event| match event {
        // L'overlay ne doit pas rester seul à l'écran.
        WindowEvent::Destroyed => handle.exit(0),
        // Passée sur un autre écran, la fenêtre s'adapte.
        WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
            let Ok(Some(monitor)) = window.current_monitor() else {
                return;
            };
            let (wanted, mut shown) = (zoom_for(&monitor), lock(&shown));
            if *shown != wanted && window.set_zoom(wanted).is_ok() {
                *shown = wanted;
            }
        }
        _ => {}
    });

    let overlay = build(|| {
        WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
            .title("Zek Speedrun Overlay")
            .inner_size(WIDTH, HEIGHT)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
    })?;
    let handle = app.clone();
    overlay.on_window_event(move |event| {
        let WindowEvent::Moved(position) = event else {
            return;
        };
        let state = handle.state::<App>();
        if state.moving.load(Ordering::Relaxed) {
            lock(&state.settings).position = Some((position.x, position.y));
        }
    });
    apply(app)
}

/// Juste après une fermeture, WebView2 peut être encore occupé : on réessaie quelques secondes.
fn build<'a>(
    builder: impl Fn() -> WebviewWindowBuilder<'a, Wry, AppHandle>,
) -> tauri::Result<WebviewWindow> {
    for _ in 0..20 {
        if let Ok(window) = builder().build() {
            return Ok(window);
        }
        thread::sleep(Duration::from_millis(300));
    }
    builder().build()
}

fn overlay(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("overlay")
}

/// Une run est en cours ou son résultat est encore affiché.
pub fn set_active(app: &AppHandle, active: bool) {
    app.state::<App>()
        .overlay_active
        .store(active, Ordering::Relaxed);
    if let Some(window) = overlay(app) {
        refresh_visibility(app, &window);
    }
}

/// Applique les réglages : taille, position, clics.
pub fn apply(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = overlay(app) else {
        return Ok(());
    };
    let state = app.state::<App>();
    let settings = lock(&state.settings).clone();
    let height = if settings.compact {
        COMPACT_HEIGHT
    } else {
        HEIGHT
    };
    let moving = state.moving.load(Ordering::Relaxed);
    let monitor = if moving {
        window.current_monitor()?
    } else {
        chosen_monitor(&window, settings.position)?
    };
    let factor = monitor
        .as_ref()
        .map_or(1.0, |monitor| overlay_factor(monitor.size().height));
    let size = PhysicalSize::new(
        (WIDTH * settings.scale * factor).round() as u32,
        (height * settings.scale * factor).round() as u32,
    );
    // La position d'abord : en changeant d'écran, Windows peut changer la taille.
    if !moving {
        window.set_position(position(monitor.as_ref(), settings.position, size.width))?;
    }
    window.set_size(size)?;
    // Hors déplacement, la souris passe à travers et reste dans le jeu.
    window.set_ignore_cursor_events(!moving)?;
    refresh_visibility(app, &window);
    Ok(())
}

/// L'écran de la position choisie, ou l'écran principal si elle n'est plus visible.
fn chosen_monitor(
    window: &WebviewWindow,
    chosen: Option<(i32, i32)>,
) -> tauri::Result<Option<Monitor>> {
    if let Some((x, y)) = chosen {
        let found = window
            .available_monitors()?
            .into_iter()
            .find(|monitor| contains(monitor, x, y));
        if found.is_some() {
            return Ok(found);
        }
    }
    window.primary_monitor()
}

fn contains(monitor: &Monitor, x: i32, y: i32) -> bool {
    let (origin, size) = (monitor.position(), monitor.size());
    let inside = |value: i32, start: i32, length: u32| {
        value >= start - 50 && i64::from(value) + 100 < i64::from(start) + i64::from(length)
    };
    inside(x, origin.x, size.width) && inside(y, origin.y, size.height)
}

/// La position choisie si elle est encore sur un écran, sinon en haut à droite.
fn position(
    monitor: Option<&Monitor>,
    chosen: Option<(i32, i32)>,
    width: u32,
) -> PhysicalPosition<i32> {
    let Some(monitor) = monitor else {
        return PhysicalPosition::new(0, 0);
    };
    if let Some((x, y)) = chosen.filter(|(x, y)| contains(monitor, *x, *y)) {
        return PhysicalPosition::new(x, y);
    }
    let margin = (12.0 * overlay_factor(monitor.size().height)) as i32;
    let origin = monitor.position();
    PhysicalPosition::new(
        origin.x + monitor.size().width as i32 - width as i32 - margin,
        origin.y + margin,
    )
}

/// Affiche sans activer : l'overlay ne doit jamais prendre le clavier au jeu.
fn refresh_visibility(app: &AppHandle, window: &WebviewWindow) {
    let state = app.state::<App>();
    let moving = state.moving.load(Ordering::Relaxed);
    let active = state.overlay_active.load(Ordering::Relaxed);
    let visible = moving || (active && lock(&state.settings).overlay);
    if let Ok(handle) = window.hwnd() {
        let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
        // SAFETY: fenêtre de ce programme ; un handle périmé fait seulement échouer l'appel.
        unsafe { ShowWindow(handle.0, command) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_fit_1080p_1440p_and_4k_screens() {
        // L'overlay occupe à peu près la même part de l'écran partout.
        for (width, height) in [(1920.0, 1080), (2560.0, 1440), (3840.0, 2160)] {
            let share = WIDTH * overlay_factor(height) / width;
            assert!((0.16..0.20).contains(&share), "{height} : {share}");
        }
        // Le zoom de Windows ne s'ajoute pas au nôtre.
        assert_eq!(main_zoom(1080, 1.0), 1.0);
        assert_eq!(main_zoom(1440, 1.0), 1.0);
        assert_eq!(main_zoom(2160, 1.0), 1.5);
        assert_eq!(main_zoom(2160, 1.5), 1.0);
        // Un portable 1080p agrandi à 125 % a moins de place que la taille prévue.
        let small = main_size(1.0, LogicalSize::new(1536.0, 824.0));
        assert_eq!((small.width, small.height), (1360.0, 774.0));
        let large = main_size(1.5, LogicalSize::new(3840.0, 2112.0));
        assert_eq!((large.width, large.height), (2040.0, 1350.0));
    }
}
