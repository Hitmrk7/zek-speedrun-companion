//! Hunting Companion : liste des runs, fiche de run et overlay.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod account;
mod bar;
mod friends;
mod guide;
mod home;
mod launch;
mod meter;
mod overlay;
mod recorder;
mod records;
#[cfg(debug_assertions)]
mod simulation;
mod store;
mod sync;
#[cfg(test)]
mod tests;
mod update;
mod view;
mod window;

use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, PoisonError};

use account::Account;
use game_data::Database;
use game_reader::{Journal, RecorderLock, SavedRun, is_game_running};
use recorder::{Recorder, Status};
use records::Records;
use store::{NOTES, Notes, SETTINGS, Settings};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use view::{RunDetails, RunRow};
use window::Overlay;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsIconic, MB_ICONERROR, MessageBoxW, SW_RESTORE, SetForegroundWindow, ShowWindow,
};

pub struct App {
    database: Database,
    /// Triées par date.
    runs: Mutex<Vec<SavedRun>>,
    /// `None` si le fichier des notes est illisible : on ne l'écrase pas.
    notes: Mutex<Option<Notes>>,
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    folder: PathBuf,
    icons: PathBuf,
    /// Les éléments posés sur le jeu, dans l'ordre de `Overlay`.
    active: [AtomicBool; Overlay::ALL.len()],
    places: Mutex<[window::Place; Overlay::ALL.len()]>,
    moving: Mutex<Option<Overlay>>,
    account: Account,
    records: Records,
}

/// Un verrou « empoisonné » par un plantage ailleurs garde des données utilisables.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
fn list_runs(app: State<App>) -> Vec<RunRow> {
    let runs = lock(&app.runs);
    let notes = lock(&app.notes);
    let devices = app.account.other_devices();
    (0..runs.len())
        .map(|index| {
            let has_note = notes
                .as_ref()
                .is_some_and(|notes| notes.contains_key(&runs[index].id));
            RunRow {
                device: devices.get(&runs[index].id).cloned(),
                ..view::row(&app.database, &runs, index, has_note)
            }
        })
        .collect()
}

#[tauri::command]
fn home_page(app: State<App>) -> home::Home {
    home::home(&lock(&app.runs))
}

#[tauri::command]
fn run_details(app: State<App>, id: &str) -> Result<RunDetails, String> {
    let runs = lock(&app.runs);
    let index = runs
        .iter()
        .position(|saved| saved.id == id)
        .ok_or("This run no longer exists.")?;
    let note = lock(&app.notes)
        .as_ref()
        .and_then(|notes| notes.get(id).cloned())
        .unwrap_or_default();
    let mut details = view::details(&app.database, &runs, index, note);
    details.rivals = app
        .account
        .with_group(&runs, |people| view::rivals(people, 0, &runs[index].run));
    Ok(details)
}

#[tauri::command]
fn save_note(
    app: State<App>,
    id: String,
    text: String,
    previous: String,
) -> Result<String, String> {
    let mut notes = lock(&app.notes);
    let notes = notes
        .as_mut()
        .ok_or("The notes file is damaged, nothing was changed.")?;
    let mut changed = notes.clone();
    // La note a pu arriver d'un autre appareil pendant l'écriture.
    let current = changed.get(&id).map_or("", String::as_str);
    let text = sync::merge_note(&previous, &text, current);
    if text.trim().is_empty() {
        changed.remove(&id);
    } else {
        changed.insert(id, text.clone());
    }
    store::save(&app.folder.join(NOTES), &changed).map_err(|error| error.to_string())?;
    *notes = changed;
    app.account.wake();
    Ok(text)
}

#[tauri::command]
fn current_status(app: State<App>) -> Status {
    lock(&app.status).clone()
}

#[tauri::command]
fn current_settings(app: State<App>) -> Settings {
    lock(&app.settings).clone()
}

fn publish_settings(handle: &AppHandle, app: &App) -> Result<(), String> {
    for overlay in Overlay::ALL {
        window::apply(handle, overlay).map_err(|error| error.to_string())?;
    }
    let settings = lock(&app.settings).clone();
    let _ = handle.emit("settings", &settings);
    store::save(&app.folder.join(SETTINGS), &settings).map_err(|error| error.to_string())
}

#[tauri::command]
fn change_settings(handle: AppHandle, app: State<App>, settings: Settings) -> Result<(), String> {
    let with_game = settings.with_game;
    let changed = {
        // Les positions changent seulement en déplaçant les éléments.
        let mut current = lock(&app.settings);
        let changed = current.with_game != with_game;
        *current = Settings {
            position: current.position,
            monsters_position: current.monsters_position,
            meter_position: current.meter_position,
            hitzones_position: current.hitzones_position,
            drops_position: current.drops_position,
            ..settings
        }
        .clamped();
        changed
    };
    if changed {
        launch::open_with_game(with_game);
    }
    publish_settings(&handle, &app)
}

#[tauri::command]
fn reset_overlay_position(
    handle: AppHandle,
    app: State<App>,
    overlay: Overlay,
) -> Result<(), String> {
    *lock(&app.moving) = None;
    *overlay.position(&mut lock(&app.settings)) = None;
    let _ = handle.emit("moving", None::<Overlay>);
    publish_settings(&handle, &app)
}

/// Pendant le déplacement, l'élément s'affiche avec un exemple et accepte la souris.
/// Un seul à la fois : dans des fenêtres étirées sur tout l'écran, l'un cacherait l'autre.
#[tauri::command]
fn move_overlay(handle: AppHandle, app: State<App>, moving: Option<Overlay>) -> Result<(), String> {
    *lock(&app.moving) = moving;
    let _ = handle.emit("moving", moving);
    publish_settings(&handle, &app)
}

#[tauri::command]
fn drag_overlay(app: State<App>, window: WebviewWindow) -> Result<(), String> {
    if Overlay::of(&window) != *lock(&app.moving) {
        return Ok(());
    }
    window.start_dragging().map_err(|error| error.to_string())
}

#[tauri::command]
fn shift_overlay(handle: AppHandle, app: State<App>, dx: i32, dy: i32) -> Result<(), String> {
    let Some(overlay) = *lock(&app.moving) else {
        return Ok(());
    };
    window::shift(&handle, overlay, dx, dy).map_err(|error| error.to_string())
}

#[tauri::command]
fn overlay_layout(handle: AppHandle, window: WebviewWindow) -> Option<window::Layout> {
    window::layout(&handle, Overlay::of(&window)?)
}

/// Sert une icône de `data/icons/`. Seuls des noms simples sont acceptés.
fn icon(folder: &Path, path: &str) -> Response<Vec<u8>> {
    let name = path.trim_start_matches('/');
    let is_simple = name
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || letter == '-');
    let image = is_simple
        .then(|| std::fs::read(folder.join(format!("{name}.png"))).ok())
        .flatten();
    let mut response = Response::new(Vec::new());
    match image {
        Some(image) => *response.body_mut() = image,
        None => *response.status_mut() = StatusCode::NOT_FOUND,
    }
    let headers = response.headers_mut();
    headers.insert(
        "Content-Type",
        tauri::http::HeaderValue::from_static("image/png"),
    );
    headers.insert(
        "Cache-Control",
        tauri::http::HeaderValue::from_static("max-age=86400"),
    );
    response
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Sans console, une erreur au démarrage serait invisible.
fn fail(text: &str) -> ! {
    let (text, title) = (wide(text), wide(window::TITLE));
    // SAFETY: les deux textes finissent par un zéro et vivent pendant l'appel.
    unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
    std::process::exit(1);
}

/// Programme déjà ouvert : on montre sa fenêtre au lieu d'en ouvrir une seconde.
fn show_existing_window() {
    // Avec la classe : l'explorateur ouvert sur le dossier du projet a presque le même titre.
    let (class, title) = (wide("Tauri Window"), wide(window::TITLE));
    // SAFETY: les deux textes finissent par un zéro ; un handle nul est sans effet.
    unsafe {
        let window = FindWindowW(class.as_ptr(), title.as_ptr());
        // Ouvert avec le jeu, il est resté dans la barre des tâches.
        if IsIconic(window) != 0 {
            ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window);
    }
}

fn main() {
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some(launch::WATCH) {
        return launch::watch();
    }
    // Rouvert après une mise à jour, le logiciel garde cet argument : le jeu doit être là.
    let with_game = argument.as_deref() == Some(launch::WITH_GAME) && is_game_running();
    let recording = RecorderLock::acquire();
    // Une version d'essai avec son propre dossier peut tourner à côté du logiciel installé.
    let separate = cfg!(debug_assertions) && std::env::var_os("ZEK_LOGS").is_some();
    if recording.is_none() && !separate {
        // Le jeu se lance : pas question de passer devant lui.
        if argument.as_deref() != Some(launch::WITH_GAME) {
            show_existing_window();
        }
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_uri_scheme_protocol("icon", |context, request| {
            let state = context.app_handle().state::<App>();
            icon(&state.icons, request.uri().path())
        })
        .invoke_handler(tauri::generate_handler![
            list_runs,
            home_page,
            run_details,
            save_note,
            current_status,
            current_settings,
            change_settings,
            reset_overlay_position,
            move_overlay,
            drag_overlay,
            shift_overlay,
            overlay_layout,
            account::account,
            account::profile,
            account::sign_in,
            account::cancel_sign_in,
            account::sign_out,
            account::sign_out_device,
            account::delete_account,
            account::sync_now,
            friends::friends,
            friends::refresh_friends,
            friends::add_friend,
            friends::accept_friend,
            friends::remove_friend,
            friends::friend_profile,
            friends::friend_run_details,
            friends::leaderboard,
            launch::launch_game,
            records::current_notices,
            records::share_run,
            records::dismiss_notice,
            update::current_version,
            update::check_update,
            update::install_update,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let (folder, icons) = folders(&handle)?;
            let (state, journal) = load(folder, icons);
            app.manage(state);
            if let Err(error) = window::create(&handle, with_game) {
                fail(&format!("The window could not be opened.\n\n{error}"));
            }
            launch::open_with_game(lock(&app.state::<App>().settings).with_game);
            tauri::async_runtime::spawn(account::keep_in_sync(handle.clone()));
            let recorder = Recorder::new(handle, journal);
            std::thread::spawn(move || {
                #[cfg(debug_assertions)]
                if std::env::var_os("ZEK_SIMULATE").is_some() {
                    return simulation::run(recorder);
                }
                recorder.run();
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| fail(&error.to_string()));
}

/// Dossier des runs et dossier des icônes. Installé : les données de l'utilisateur sont à part du
/// programme, une mise à jour ne les touche pas.
#[cfg(not(debug_assertions))]
fn folders(handle: &AppHandle) -> tauri::Result<(PathBuf, PathBuf)> {
    let paths = handle.path();
    Ok((
        paths.app_data_dir()?.join("logs"),
        paths.resource_dir()?.join("icons"),
    ))
}

/// Version d'essai : tout est dans le dossier du projet, sauf si `ZEK_LOGS` donne un autre dossier.
#[cfg(debug_assertions)]
fn folders(_: &AppHandle) -> tauri::Result<(PathBuf, PathBuf)> {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let logs = std::env::var_os("ZEK_LOGS").map_or_else(|| project.join("logs"), PathBuf::from);
    Ok((logs, project.join("data/icons")))
}

fn load(folder: PathBuf, icons: PathBuf) -> (App, Journal) {
    let journal = Journal::new(folder.clone());
    let mut errors = Vec::new();
    let runs = match journal.load_runs() {
        Ok((runs, 0)) => runs,
        Ok((runs, unreadable)) => {
            errors.push(format!("{unreadable} run file(s) could not be read."));
            runs
        }
        Err(error) => {
            errors.push(format!("The runs could not be read: {error}"));
            Vec::new()
        }
    };
    let notes = match store::load(&folder.join(NOTES)) {
        Ok(notes) => Some(notes),
        Err(error) => {
            errors.push(format!("The notes could not be read: {error}"));
            None
        }
    };
    let settings: Settings = store::load(&folder.join(SETTINGS)).unwrap_or_default();
    let account = Account::load(&folder);
    let app = App {
        database: Database::load().expect("base de données intégrée au programme"),
        runs: Mutex::new(runs),
        notes: Mutex::new(notes),
        settings: Mutex::new(settings.clamped()),
        status: Mutex::new(Status {
            error: (!errors.is_empty()).then(|| errors.join(" ")),
            ..Status::default()
        }),
        folder,
        icons,
        active: Default::default(),
        places: Mutex::default(),
        moving: Mutex::default(),
        account,
        records: Records::default(),
    };
    (app, journal)
}
