//! Notes et réglages, gardés à côté des journaux dans `logs/`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub type Notes = BTreeMap<String, String>;

pub const NOTES: &str = "notes.json";
pub const SETTINGS: &str = "settings.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Décoché : rien ne s'affiche sur le jeu, mais chaque case ci-dessous garde sa valeur.
    pub overlays: bool,
    pub overlay: bool,
    /// Seulement le chrono et l'écart.
    pub compact: bool,
    pub scale: f64,
    pub opacity: f64,
    /// Position choisie à la main, en pixels de l'écran.
    pub position: Option<(i32, i32)>,
    /// Barre de vie des monstres.
    pub monsters: bool,
    /// Vie des parties, sous la barre de vie.
    pub monsters_parts: bool,
    pub monsters_scale: f64,
    pub monsters_opacity: f64,
    pub monsters_position: Option<(i32, i32)>,
    /// DPS meter.
    pub meter: bool,
    pub meter_scale: f64,
    pub meter_opacity: f64,
    pub meter_position: Option<(i32, i32)>,
    /// Hitzones du monstre combattu.
    pub hitzones: bool,
    pub hitzones_scale: f64,
    pub hitzones_opacity: f64,
    pub hitzones_position: Option<(i32, i32)>,
    /// Objets du monstre combattu.
    pub drops: bool,
    pub drops_scale: f64,
    pub drops_opacity: f64,
    pub drops_position: Option<(i32, i32)>,
    /// Notifications quand quelqu'un bat un record du groupe.
    pub notices: bool,
    /// Ses propres records, sur le salon Discord du groupe.
    pub discord: bool,
    /// S'ouvrir quand le jeu se lance.
    pub with_game: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            overlays: true,
            overlay: true,
            compact: false,
            scale: 1.0,
            opacity: 1.0,
            position: None,
            monsters: true,
            monsters_parts: true,
            monsters_scale: 1.0,
            monsters_opacity: 1.0,
            monsters_position: None,
            meter: true,
            meter_scale: 1.0,
            meter_opacity: 1.0,
            meter_position: None,
            // À ajouter soi-même : l'écran est déjà bien rempli.
            hitzones: false,
            hitzones_scale: 1.0,
            hitzones_opacity: 1.0,
            hitzones_position: None,
            drops: false,
            drops_scale: 1.0,
            drops_opacity: 1.0,
            drops_position: None,
            notices: true,
            discord: true,
            with_game: true,
        }
    }
}

impl Settings {
    pub fn clamped(mut self) -> Self {
        let clamp = |values: [&mut f64; 5], least: f64, most: f64| {
            for value in values {
                *value = if value.is_finite() {
                    value.clamp(least, most)
                } else {
                    1.0
                };
            }
        };
        let scales = [
            &mut self.scale,
            &mut self.monsters_scale,
            &mut self.meter_scale,
            &mut self.hitzones_scale,
            &mut self.drops_scale,
        ];
        clamp(scales, 0.5, 2.0);
        // Un élément tout à fait transparent aurait l'air en panne : la case sert à le cacher.
        let opacities = [
            &mut self.opacity,
            &mut self.monsters_opacity,
            &mut self.meter_opacity,
            &mut self.hitzones_opacity,
            &mut self.drops_opacity,
        ];
        clamp(opacities, 0.2, 1.0);
        self
    }
}

/// Un fichier absent donne la valeur par défaut. Un fichier abîmé est une erreur : il ne faut pas
/// l'écraser sans le dire.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error),
    }
}

/// Écrit à côté puis remplace : une coupure ne peut pas laisser un fichier à moitié écrit.
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_survive_a_restart_and_a_damaged_file_is_an_error() {
        let folder = std::env::temp_dir().join(format!("zek-store-{}", std::process::id()));
        let path = folder.join(NOTES);
        assert!(load::<Notes>(&path).unwrap().is_empty());
        let notes = Notes::from([("run".to_owned(), "Très bon départ\nligne 2".to_owned())]);
        save(&path, &notes).unwrap();
        save(&path, &notes).unwrap();
        assert_eq!(load::<Notes>(&path).unwrap(), notes);
        fs::write(&path, "{").unwrap();
        assert!(load::<Notes>(&path).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn unknown_or_missing_settings_keep_their_default() {
        let settings: Settings =
            serde_json::from_str(r#"{"compact":true,"scale":9,"drops_opacity":0}"#).unwrap();
        let settings = settings.clamped();
        assert!(settings.overlay && settings.compact && settings.monsters && settings.meter);
        assert!(settings.monsters_parts && settings.notices && settings.discord);
        assert!(settings.overlays && settings.with_game && !settings.hitzones && !settings.drops);
        assert_eq!((settings.scale, settings.monsters_scale), (2.0, 1.0));
        assert_eq!((settings.drops_opacity, settings.meter_opacity), (0.2, 1.0));
    }
}
