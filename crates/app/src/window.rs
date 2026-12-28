//! Les deux fenêtres. L'overlay est une fenêtre Windows normale, posée au-dessus du jeu :
//! rien n'est ajouté dans le jeu.

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl,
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
/// En 1080p, 85 % au minimum : le texte serait trop petit. En dessous, il suit l'écran.
fn overlay_factor(screen_height: u32) -> f64 {
    let height = f64::from(screen_height);
    (height / 1440.0).clamp(0.85 * (height / 1080.0).min(1.0), 3.0)
}

/// Place voulue pour l'overlay, en pixels de l'écran.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Place {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Ce que la page de l'overlay doit savoir pour se dessiner au bon endroit.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
pub struct Layout {
    x: i32,
    y: i32,
    width: u32,
    stretched: bool,
}

/// Le mode plein écran des consoles portables étire toutes les fenêtres sur l'écran entier.
/// L'overlay garde alors sa taille et sa place à l'intérieur de sa fenêtre transparente.
fn layout_in(wanted: Place, window: Place) -> Layout {
    let stretched =
        window.width.abs_diff(wanted.width) > 2 || window.height.abs_diff(wanted.height) > 2;
    Layout {
        x: if stretched { wanted.x - window.x } else { 0 },
        y: if stretched { wanted.y - window.y } else { 0 },
        width: wanted.width,
        stretched,
    }
}

/// Agrandit la fenêtre principale sur un écran 4K que Windows n'agrandit pas déjà.
/// La réduit sur un très petit écran, pour que tout tienne.
fn main_zoom(screen_height: u32, windows_scale: f64, free: LogicalSize<f64>) -> f64 {
    let wanted = (f64::from(screen_height) / windows_scale / 1440.0).clamp(1.0, 2.0);
    let fits = ((free.width - 40.0) / 1100.0).min((free.height - 50.0) / 640.0);
    wanted.min(fits).max(0.6)
}

/// Taille de départ, sans dépasser l'espace libre de l'écran.
fn main_size(zoom: f64, free: LogicalSize<f64>) -> LogicalSize<f64> {
    LogicalSize::new(
        (1360.0 * zoom).min(free.width - 40.0),
        (900.0 * zoom).min(free.height - 50.0),
    )
}

fn zoom_for(monitor: &Monitor) -> f64 {
    let scale = monitor.scale_factor();
    let free = monitor.work_area().size.to_logical(scale);
    main_zoom(monitor.size().height, scale, free)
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
        if !matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            return;
        }
        let Some(layout) = layout(&handle) else {
            return;
        };
        if let WindowEvent::Moved(position) = event
            && !layout.stretched
            && handle.state::<App>().moving.load(Ordering::Relaxed)
        {
            choose_position(&handle, position.x, position.y);
        }
        let _ = handle.emit_to("overlay", "layout", layout);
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

/// Où dessiner l'overlay dans sa fenêtre, selon la taille que Windows lui a vraiment donnée.
pub fn layout(app: &AppHandle) -> Option<Layout> {
    let window = overlay(app)?;
    let (position, size) = (window.outer_position().ok()?, window.inner_size().ok()?);
    let actual = Place {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    let wanted = *lock(&app.state::<App>().place);
    Some(layout_in(wanted, actual))
}

fn choose_position(app: &AppHandle, x: i32, y: i32) {
    let state = app.state::<App>();
    {
        let mut place = lock(&state.place);
        (place.x, place.y) = (x, y);
    }
    lock(&state.settings).position = Some((x, y));
}

/// Déplace l'overlay au doigt, ou dans une fenêtre étirée que Windows ne laisse pas bouger.
pub fn shift(app: &AppHandle, dx: i32, dy: i32) -> tauri::Result<()> {
    let (Some(window), Some(before)) = (overlay(app), layout(app)) else {
        return Ok(());
    };
    let place = *lock(&app.state::<App>().place);
    choose_position(app, place.x + dx, place.y + dy);
    if !before.stretched {
        window.set_position(PhysicalPosition::new(place.x + dx, place.y + dy))?;
    }
    if let Some(layout) = layout(app) {
        app.emit_to("overlay", "layout", layout)?;
    }
    Ok(())
}

fn overlay(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("overlay")
}

/// Une run est en cours ou son résultat est encore affiché.
pub fn set_active(app: &AppHandle, active: bool) {
    app.state::<App>()
        .overlay_active
        .store(active, Ordering::Relaxed);
    // Le jeu a pu changer la résolution de l'écran depuis l'ouverture du logiciel.
    if active && apply(app).is_ok() {
        return;
    }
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
    let position = if moving {
        let place = lock(&state.place);
        PhysicalPosition::new(place.x, place.y)
    } else {
        position(monitor.as_ref(), settings.position, size.width)
    };
    *lock(&state.place) = Place {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    // La position d'abord : en changeant d'écran, Windows peut changer la taille.
    window.set_position(position)?;
    window.set_size(size)?;
    if let Some(layout) = layout(app) {
        app.emit_to("overlay", "layout", layout)?;
    }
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
        for (width, height) in [
            (1280.0, 720),
            (1280.0, 800),
            (1920.0, 1080),
            (1920.0, 1200),
            (2560.0, 1440),
            (3840.0, 2160),
        ] {
            let share = WIDTH * overlay_factor(height) / width;
            assert!((0.16..0.22).contains(&share), "{height} : {share}");
        }
        // Le zoom de Windows ne s'ajoute pas au nôtre.
        let zoom = |width: f64, height: u32, scale: f64| {
            let free = LogicalSize::new(width / scale, f64::from(height) / scale - 48.0);
            main_zoom(height, scale, free)
        };
        assert_eq!(zoom(1920.0, 1080, 1.0), 1.0);
        assert_eq!(zoom(2560.0, 1440, 1.0), 1.0);
        assert_eq!(zoom(3840.0, 2160, 1.0), 1.5);
        assert_eq!(zoom(3840.0, 2160, 1.5), 1.0);
        // Console portable 1200p que Windows agrandit à 150 % ou 200 %.
        assert_eq!(zoom(1920.0, 1200, 1.5), 1.0);
        assert!((0.75..0.8).contains(&zoom(1920.0, 1200, 2.0)));
        // Un portable 1080p agrandi à 125 % a moins de place que la taille prévue.
        let small = main_size(1.0, LogicalSize::new(1536.0, 824.0));
        assert_eq!((small.width, small.height), (1360.0, 774.0));
        let large = main_size(1.5, LogicalSize::new(3840.0, 2112.0));
        assert_eq!((large.width, large.height), (2040.0, 1350.0));
    }

    #[test]
    fn a_stretched_window_keeps_the_overlay_size_and_place() {
        let place = |x, y, width, height| Place {
            x,
            y,
            width,
            height,
        };
        let wanted = place(1540, 10, 371, 311);
        let normal = layout_in(wanted, wanted);
        assert_eq!((normal.x, normal.y, normal.stretched), (0, 0, false));
        let stretched = layout_in(wanted, place(0, 0, 1920, 1200));
        assert_eq!((stretched.x, stretched.y), (1540, 10));
        assert_eq!((stretched.width, stretched.stretched), (371, true));
    }
}
