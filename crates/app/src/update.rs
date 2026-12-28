//! Mises à jour : cherchées sur GitHub, installées seulement si l'utilisateur le demande.
//! Chaque installateur est signé, une signature fausse est refusée.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{App, lock};

const IN_QUEST: &str = "A quest is in progress. Finish it first, so your run is saved.";

#[derive(Debug, Clone, Serialize)]
pub struct Versions {
    current: String,
    /// `None` si le logiciel est à jour.
    available: Option<String>,
}

async fn find(handle: &AppHandle) -> Result<Option<Update>, String> {
    let updater = handle.updater().map_err(|error| error.to_string())?;
    updater
        .check()
        .await
        .map_err(|error| format!("Could not check for updates: {error}"))
}

#[tauri::command]
pub fn current_version(handle: AppHandle) -> String {
    handle.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(handle: AppHandle) -> Result<Versions, String> {
    let available = find(&handle).await?.map(|update| update.version);
    Ok(Versions {
        current: current_version(handle),
        available,
    })
}

fn refuse_during_quest(handle: &AppHandle) -> Result<(), String> {
    if lock(&handle.state::<App>().status).recording {
        return Err(IN_QUEST.to_owned());
    }
    Ok(())
}

/// Télécharge, vérifie la signature, puis ferme le logiciel et lance l'installateur, qui le rouvre.
#[tauri::command]
pub async fn install_update(handle: AppHandle) -> Result<(), String> {
    refuse_during_quest(&handle)?;
    let update = find(&handle)
        .await?
        .ok_or("You already have the latest version.")?;
    let mut received = 0;
    let mut shown = None;
    let progress = handle.clone();
    let installer = update
        .download(
            |size, total| {
                received += size as u64;
                let percent = total
                    .filter(|total| *total > 0)
                    .map(|total| (received * 100 / total).min(100));
                if percent != shown {
                    shown = percent;
                    let _ = progress.emit("update-progress", percent);
                }
            },
            || {},
        )
        .await
        .map_err(|error| format!("The update could not be downloaded: {error}"))?;
    // Une quête a pu commencer pendant le téléchargement.
    refuse_during_quest(&handle)?;
    update
        .install(installer)
        .map_err(|error| format!("The update could not be installed: {error}"))
}
