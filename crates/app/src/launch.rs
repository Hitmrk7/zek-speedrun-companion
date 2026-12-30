//! Lancer le jeu depuis le logiciel, et ouvrir le logiciel quand le jeu se lance.
//!
//! Un veilleur démarre avec Windows : c'est ce même programme avec `--watch`, sans fenêtre. Il lit la
//! liste des programmes ouverts, sans jamais ouvrir le jeu, et lance le logiciel quand le jeu arrive.

use std::path::Path;
use std::process::Command;
use std::ptr;
use std::thread;
use std::time::Duration;

use game_reader::{RecorderLock, is_game_running};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

use crate::account::open_address;
use crate::wide;

/// Le veilleur : ce programme, sans fenêtre.
pub const WATCH: &str = "--watch";
/// Ouvert par le veilleur.
pub const WITH_GAME: &str = "--with-game";

const STEAM: &str = "steam://rungameid/2246340";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// `installer.nsh` utilise le même nom.
const NAME: &str = "Hunting Companion";
/// `installer.nsh` attend un peu plus longtemps que le veilleur s'arrête.
const EVERY: Duration = Duration::from_secs(2);

#[tauri::command]
pub fn launch_game() -> Result<(), String> {
    open_address(STEAM).map_err(|_| "Steam could not be opened.".to_owned())
}

/// Ce que Windows lance à l'ouverture de la session. `None` : programme pas installé, comme une
/// version d'essai, qui ne doit rien changer dans Windows.
fn command() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let installed = |folder: &Path| folder.join("uninstall.exe").is_file();
    program
        .parent()
        .is_some_and(installed)
        .then(|| format!("\"{}\" {WATCH}", program.display()))
}

fn registered(name: &str) -> Option<String> {
    let (key, name) = (wide(RUN_KEY), wide(name));
    let mut value = vec![0_u16; 1024];
    let mut size = size_of_val(value.as_slice()) as u32;
    // SAFETY: les textes finissent par un zéro ; Windows écrit au plus `size` octets dans `value`.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let end = value.iter().position(|unit| *unit == 0)?;
    (result == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&value[..end]))
}

fn register(name: &str, command: Option<&str>) {
    let (key, name) = (wide(RUN_KEY), wide(name));
    // SAFETY: les textes finissent par un zéro, compté dans la taille donnée en octets.
    unsafe {
        match command.map(wide) {
            Some(command) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                size_of_val(command.as_slice()) as u32,
            ),
            None => RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()),
        }
    };
}

/// Applique le réglage. Décoché, le veilleur voit que Windows ne le lance plus et s'arrête.
pub fn open_with_game(enabled: bool) {
    let Some(command) = command() else {
        return;
    };
    let wanted = enabled.then_some(command);
    if registered(NAME) != wanted {
        register(NAME, wanted.as_deref());
    }
    if enabled {
        // S'il tourne déjà, le nouveau s'arrête tout de suite.
        start(WATCH);
    }
}

fn start(argument: &str) {
    if let Ok(program) = std::env::current_exe() {
        let _ = Command::new(program).arg(argument).spawn();
    }
}

/// Le veilleur. Un jeu déjà ouvert ne compte pas : l'utilisateur a pu fermer le logiciel exprès.
pub fn watch() {
    let Some(_lock) = RecorderLock::named("Local\\HuntingCompanionWatcher") else {
        return;
    };
    let command = command();
    let mut before = is_game_running();
    while command.is_some() && registered(NAME) == command {
        thread::sleep(EVERY);
        let now = is_game_running();
        if now && !before {
            start(WITH_GAME);
        }
        before = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_remembers_and_forgets_the_watcher() {
        let name = format!("Hunting Companion test {}", std::process::id());
        assert_eq!(registered(&name), None);
        let command = r#""C:\Users\Zoé\Hunting Companion\app.exe" --watch"#;
        register(&name, Some(command));
        let found = registered(&name);
        register(&name, None);
        assert_eq!(found.as_deref(), Some(command));
        assert_eq!(registered(&name), None);
    }

    #[test]
    fn a_trial_version_never_starts_with_windows() {
        assert_eq!(command(), None);
    }
}
