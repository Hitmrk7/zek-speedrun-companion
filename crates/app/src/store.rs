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
    pub overlay: bool,
    /// Seulement le chrono et l'écart.
    pub compact: bool,
    pub scale: f64,
    /// Position choisie à la main, en pixels de l'écran.
    pub position: Option<(i32, i32)>,
    /// Barre de vie des monstres.
    pub monsters: bool,
    /// Vie des parties, sous la barre de vie.
    pub monsters_parts: bool,
    pub monsters_scale: f64,
    pub monsters_position: Option<(i32, i32)>,
    /// DPS meter.
    pub meter: bool,
    pub meter_scale: f64,
    pub meter_position: Option<(i32, i32)>,
    /// Notifications quand quelqu'un bat un record du groupe.
    pub notices: bool,
    /// Ses propres records, sur le salon Discord du groupe.
    pub discord: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            overlay: true,
            compact: false,
            scale: 1.0,
            position: None,
            monsters: true,
            monsters_parts: true,
            monsters_scale: 1.0,
            monsters_position: None,
            meter: true,
            meter_scale: 1.0,
            meter_position: None,
            notices: true,
            discord: true,
        }
    }
}

impl Settings {
    pub fn clamped(mut self) -> Self {
        for scale in [
            &mut self.scale,
            &mut self.monsters_scale,
            &mut self.meter_scale,
        ] {
            *scale = if scale.is_finite() {
                scale.clamp(0.5, 2.0)
            } else {
                1.0
            };
        }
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
        let settings: Settings = serde_json::from_str(r#"{"compact":true,"scale":9}"#).unwrap();
        let settings = settings.clamped();
        assert!(settings.overlay && settings.compact && settings.monsters && settings.meter);
        assert!(settings.monsters_parts && settings.notices && settings.discord);
        assert_eq!((settings.scale, settings.monsters_scale), (2.0, 1.0));
    }
}
