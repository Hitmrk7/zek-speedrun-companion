//! La fenêtre principale et les éléments posés sur le jeu : le chrono, la barre de vie, le DPS meter,
//! les hitzones et les objets.
//! Ce sont des fenêtres Windows normales, au-dessus du jeu : rien n'est ajouté dans le jeu.

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindow,
};

use crate::store::Settings;
use crate::{App, lock};

pub const TITLE: &str = "Hunting Companion";
/// Taille de la maquette, avec une marge pour l'ombre.
const WIDTH: f64 = 404.0 + 2.0 * MARGIN;
const HEIGHT: f64 = 334.0 + 2.0 * MARGIN;
const COMPACT_HEIGHT: f64 = 94.0 + 2.0 * MARGIN;
const MARGIN: f64 = 16.0;
/// Barre de vie : la largeur vient du thème HunterPie de l'utilisateur, la hauteur laisse la place
/// aux 31 parties de Nu Udra et à deux lignes d'altérations.
const BAR_WIDTH: f64 = 600.0 + 2.0 * MARGIN;
const BAR_HEIGHT: f64 = 728.0 + 2.0 * MARGIN;
/// Bord gauche de la barre dans le même HunterPie, sur un écran de 2560 pixels.
const BAR_LEFT: f64 = 828.0 / 2560.0;
/// DPS meter : la largeur vient du même HunterPie, la hauteur laisse la place à huit chasseurs.
const METER_WIDTH: f64 = 360.0 + 2.0 * MARGIN;
const METER_HEIGHT: f64 = 236.0 + 2.0 * MARGIN;
/// Bord droit et haut du DPS meter dans le même HunterPie, sur un écran de 2560 × 1440.
const METER_RIGHT: f64 = (2175.0 + 360.0) / 2560.0;
const METER_TOP: f64 = 722.0 / 1440.0;
/// Hitzones : la hauteur laisse la place aux 11 lignes de Zoh Shia.
const HITZONES_WIDTH: f64 = 420.0 + 2.0 * MARGIN;
const HITZONES_HEIGHT: f64 = 330.0 + 2.0 * MARGIN;
/// Objets : 14 lignes pour Guardian Ebony Odogaron.
const DROPS_WIDTH: f64 = 540.0 + 2.0 * MARGIN;
const DROPS_HEIGHT: f64 = 400.0 + 2.0 * MARGIN;
/// À gauche, entre les joueurs en haut et la carte en bas.
const HITZONES_TOP: f64 = 0.16;
const DROPS_TOP: f64 = 0.4;

/// Un élément posé sur le jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Overlay {
    Timer,
    Monsters,
    Meter,
    Hitzones,
    Drops,
}

impl Overlay {
    pub const ALL: [Self; 5] = [
        Self::Timer,
        Self::Monsters,
        Self::Meter,
        Self::Hitzones,
        Self::Drops,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Timer => "overlay",
            Self::Monsters => "monsters",
            Self::Meter => "meter",
            Self::Hitzones => "hitzones",
            Self::Drops => "drops",
        }
    }

    pub fn of(window: &WebviewWindow) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|overlay| overlay.label() == window.label())
    }

    pub fn is_enabled(self, settings: &Settings) -> bool {
        let checked = match self {
            Self::Timer => settings.overlay,
            Self::Monsters => settings.monsters,
            Self::Meter => settings.meter,
            Self::Hitzones => settings.hitzones,
            Self::Drops => settings.drops,
        };
        settings.overlays && checked
    }

    /// Position choisie à la main.
    pub fn position(self, settings: &mut Settings) -> &mut Option<(i32, i32)> {
        match self {
            Self::Timer => &mut settings.position,
            Self::Monsters => &mut settings.monsters_position,
            Self::Meter => &mut settings.meter_position,
            Self::Hitzones => &mut settings.hitzones_position,
            Self::Drops => &mut settings.drops_position,
        }
    }

    /// Taille sur un écran 1440p.
    fn size(self, settings: &Settings) -> (f64, f64) {
        let (width, height, scale) = match self {
            Self::Timer if settings.compact => (WIDTH, COMPACT_HEIGHT, settings.scale),
            Self::Timer => (WIDTH, HEIGHT, settings.scale),
            Self::Monsters => (BAR_WIDTH, BAR_HEIGHT, settings.monsters_scale),
            Self::Meter => (METER_WIDTH, METER_HEIGHT, settings.meter_scale),
            Self::Hitzones => (HITZONES_WIDTH, HITZONES_HEIGHT, settings.hitzones_scale),
            Self::Drops => (DROPS_WIDTH, DROPS_HEIGHT, settings.drops_scale),
        };
        (width * scale, height * scale)
    }
}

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

/// `minimized` : ouvert avec le jeu, le logiciel reste dans la barre des tâches.
pub fn create(app: &AppHandle, minimized: bool) -> tauri::Result<()> {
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
            .visible(!minimized)
            .focused(!minimized)
    })?;
    if minimized {
        // Sans l'activer : le clavier reste au jeu.
        show(&main, SW_SHOWMINNOACTIVE);
    }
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

    for overlay in Overlay::ALL {
        create_overlay(app, overlay)?;
    }
    Ok(())
}

fn create_overlay(app: &AppHandle, overlay: Overlay) -> tauri::Result<()> {
    let (page, title) = match overlay {
        Overlay::Timer => ("overlay.html", "Hunting Companion Overlay"),
        Overlay::Monsters => ("monsters.html", "Hunting Companion Monsters"),
        Overlay::Meter => ("meter.html", "Hunting Companion Meter"),
        Overlay::Hitzones => ("hitzones.html", "Hunting Companion Hitzones"),
        Overlay::Drops => ("drops.html", "Hunting Companion Drops"),
    };
    let (width, height) = overlay.size(&Settings::default());
    let window = build(|| {
        WebviewWindowBuilder::new(app, overlay.label(), WebviewUrl::App(page.into()))
            .title(title)
            .inner_size(width, height)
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
    window.on_window_event(move |event| {
        if !matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            return;
        }
        let Some(layout) = layout(&handle, overlay) else {
            return;
        };
        if let WindowEvent::Moved(position) = event
            && !layout.stretched
            && *lock(&handle.state::<App>().moving) == Some(overlay)
        {
            choose_position(&handle, overlay, position.x, position.y);
        }
        let _ = handle.emit_to(overlay.label(), "layout", layout);
    });
    apply(app, overlay)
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

/// Où dessiner l'élément dans sa fenêtre, selon la taille que Windows lui a vraiment donnée.
pub fn layout(app: &AppHandle, overlay: Overlay) -> Option<Layout> {
    let window = app.get_webview_window(overlay.label())?;
    let (position, size) = (window.outer_position().ok()?, window.inner_size().ok()?);
    let actual = Place {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    let wanted = lock(&app.state::<App>().places)[overlay as usize];
    Some(layout_in(wanted, actual))
}

fn choose_position(app: &AppHandle, overlay: Overlay, x: i32, y: i32) {
    let state = app.state::<App>();
    {
        let place = &mut lock(&state.places)[overlay as usize];
        (place.x, place.y) = (x, y);
    }
    *overlay.position(&mut lock(&state.settings)) = Some((x, y));
}

/// Déplace l'élément au doigt, ou dans une fenêtre étirée que Windows ne laisse pas bouger.
pub fn shift(app: &AppHandle, overlay: Overlay, dx: i32, dy: i32) -> tauri::Result<()> {
    let window = app.get_webview_window(overlay.label());
    let (Some(window), Some(before)) = (window, layout(app, overlay)) else {
        return Ok(());
    };
    let place = lock(&app.state::<App>().places)[overlay as usize];
    let (x, y) = (place.x + dx, place.y + dy);
    choose_position(app, overlay, x, y);
    if !before.stretched {
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    if let Some(layout) = layout(app, overlay) {
        app.emit_to(overlay.label(), "layout", layout)?;
    }
    Ok(())
}

pub fn is_active(app: &App, overlay: Overlay) -> bool {
    app.active[overlay as usize].load(Ordering::Relaxed)
}

/// La notification d'un record utilise la fenêtre du chrono, même s'il est décoché.
pub fn set_notice(app: &AppHandle, shown: bool) {
    let records = &app.state::<App>().records;
    records.on_game.store(shown, Ordering::Relaxed);
    let _ = apply(app, Overlay::Timer);
}

/// Il y a quelque chose à montrer : une run ou son résultat, un monstre, ou des dégâts.
pub fn set_active(app: &AppHandle, overlay: Overlay, active: bool) {
    app.state::<App>().active[overlay as usize].store(active, Ordering::Relaxed);
    // Le jeu a pu changer la résolution de l'écran depuis l'ouverture du logiciel.
    if active && apply(app, overlay).is_ok() {
        return;
    }
    if let Some(window) = app.get_webview_window(overlay.label()) {
        refresh_visibility(app, overlay, &window);
    }
}

/// Applique les réglages : taille, position, clics.
pub fn apply(app: &AppHandle, overlay: Overlay) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(overlay.label()) else {
        return Ok(());
    };
    let state = app.state::<App>();
    let mut settings = lock(&state.settings).clone();
    let (width, height) = overlay.size(&settings);
    let chosen = *overlay.position(&mut settings);
    let moving = *lock(&state.moving) == Some(overlay);
    let monitor = if moving {
        window.current_monitor()?
    } else {
        chosen_monitor(&window, chosen)?
    };
    let factor = monitor
        .as_ref()
        .map_or(1.0, |monitor| overlay_factor(monitor.size().height));
    let size = PhysicalSize::new(
        (width * factor).round() as u32,
        (height * factor).round() as u32,
    );
    let position = if moving {
        let place = lock(&state.places)[overlay as usize];
        PhysicalPosition::new(place.x, place.y)
    } else {
        position(monitor.as_ref(), overlay, chosen, size.width)
    };
    lock(&state.places)[overlay as usize] = Place {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    };
    // La position d'abord : en changeant d'écran, Windows peut changer la taille.
    window.set_position(position)?;
    window.set_size(size)?;
    if let Some(layout) = layout(app, overlay) {
        app.emit_to(overlay.label(), "layout", layout)?;
    }
    // Hors déplacement, la souris passe à travers et reste dans le jeu.
    window.set_ignore_cursor_events(!moving)?;
    refresh_visibility(app, overlay, &window);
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

/// La position choisie si elle est encore sur un écran. Sinon, le chrono est en haut à droite, et
/// la barre de vie et le DPS meter à la même place que dans le HunterPie de l'utilisateur.
fn position(
    monitor: Option<&Monitor>,
    overlay: Overlay,
    chosen: Option<(i32, i32)>,
    width: u32,
) -> PhysicalPosition<i32> {
    let Some(monitor) = monitor else {
        return PhysicalPosition::new(0, 0);
    };
    if let Some((x, y)) = chosen.filter(|(x, y)| contains(monitor, *x, *y)) {
        return PhysicalPosition::new(x, y);
    }
    let origin = monitor.position();
    let (x, y) = default_position(overlay, *monitor.size(), width);
    PhysicalPosition::new(origin.x + x, origin.y + y)
}

fn default_position(overlay: Overlay, screen: PhysicalSize<u32>, width: u32) -> (i32, i32) {
    let (screen_width, screen_height) = (f64::from(screen.width), f64::from(screen.height));
    // Marge de l'ombre, comprise dans la fenêtre.
    let shadow = |design: f64| (f64::from(width) * MARGIN / design).round() as i32;
    match overlay {
        Overlay::Timer => {
            let margin = (12.0 * overlay_factor(screen.height)) as i32;
            (screen.width as i32 - width as i32 - margin, margin)
        }
        Overlay::Monsters => {
            // La marge de l'ombre dépasse en haut de l'écran.
            let shadow = shadow(BAR_WIDTH);
            let left = (screen_width * BAR_LEFT).round() as i32;
            (left - shadow, -shadow)
        }
        Overlay::Meter => {
            // Placé par son bord droit : en 1080p, il est un peu plus large que sa part d'écran.
            let shadow = shadow(METER_WIDTH);
            let right = (screen_width * METER_RIGHT).round() as i32;
            let top = (screen_height * METER_TOP).round() as i32;
            (right + shadow - width as i32, top - shadow)
        }
        Overlay::Hitzones => (0, (screen_height * HITZONES_TOP).round() as i32),
        Overlay::Drops => (0, (screen_height * DROPS_TOP).round() as i32),
    }
}

fn show(window: &WebviewWindow, command: SHOW_WINDOW_CMD) {
    if let Ok(handle) = window.hwnd() {
        // SAFETY: fenêtre de ce programme ; un handle périmé fait seulement échouer l'appel.
        unsafe { ShowWindow(handle.0, command) };
    }
}

/// Affiche sans activer : l'overlay ne doit jamais prendre le clavier au jeu.
fn refresh_visibility(app: &AppHandle, overlay: Overlay, window: &WebviewWindow) {
    let state = app.state::<App>();
    let moving = *lock(&state.moving) == Some(overlay);
    let active = is_active(&state, overlay);
    let settings = lock(&state.settings).clone();
    let notice = overlay == Overlay::Timer
        && settings.overlays
        && state.records.on_game.load(Ordering::Relaxed);
    let visible = moving || notice || (active && overlay.is_enabled(&settings));
    let command = if visible { SW_SHOWNOACTIVATE } else { SW_HIDE };
    show(window, command);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_can_be_hidden_without_losing_the_choices() {
        let mut settings = Settings {
            drops: true,
            ..Settings::default()
        };
        assert!(Overlay::Drops.is_enabled(&settings) && !Overlay::Hitzones.is_enabled(&settings));
        settings.overlays = false;
        assert!(
            !Overlay::ALL
                .iter()
                .any(|overlay| overlay.is_enabled(&settings))
        );
        settings.overlays = true;
        assert!(Overlay::Drops.is_enabled(&settings));
    }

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
            // La barre de vie aussi, et elle tient entre son bord gauche et le chrono.
            let bar = BAR_WIDTH * overlay_factor(height) / width;
            assert!((0.23..0.32).contains(&bar), "{height} : {bar}");
            assert!(BAR_LEFT + bar + share < 1.0, "{height}");
            // Le DPS meter tient dans l'écran, sous le chrono.
            let factor = overlay_factor(height);
            let (meter, screen) = (
                METER_WIDTH * factor,
                PhysicalSize::new(width as u32, height),
            );
            let (x, y) = default_position(Overlay::Meter, screen, meter.round() as u32);
            assert!(
                f64::from(x) + (METER_WIDTH - MARGIN) * factor <= width,
                "{height}"
            );
            assert!(
                f64::from(y) + METER_HEIGHT * factor <= f64::from(height),
                "{height}"
            );
            assert!(f64::from(y) > (HEIGHT + 12.0) * factor, "{height}");
            // À gauche, les hitzones et les objets ne touchent pas la barre de vie.
            for (overlay, wide, high) in [
                (Overlay::Hitzones, HITZONES_WIDTH, HITZONES_HEIGHT),
                (Overlay::Drops, DROPS_WIDTH, DROPS_HEIGHT),
            ] {
                let (_, top) = default_position(overlay, screen, 0);
                assert!(wide * factor / width < BAR_LEFT, "{height}");
                assert!(
                    f64::from(top) + high * factor <= f64::from(height),
                    "{height}"
                );
            }
        }
        // Même place que dans le HunterPie de l'utilisateur, sans la marge de 16.
        let screen = PhysicalSize::new(2560, 1440);
        assert_eq!(default_position(Overlay::Meter, screen, 392), (2159, 706));
        assert_eq!(default_position(Overlay::Monsters, screen, 632), (812, -16));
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
