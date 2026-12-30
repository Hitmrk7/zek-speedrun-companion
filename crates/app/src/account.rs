//! Compte facultatif : connexion avec Discord, puis runs et notes communes à tous les appareils.
//! Sans compte, rien n'est envoyé.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use game_reader::SavedRun;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, State, Url};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::time::{sleep, timeout};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::friends::{self, Friends};
use crate::records::{self, Hunter};
use crate::store::{self, NOTES};
use crate::sync::{Failure, Known, KnownNote, Profile, Server, User, is_run_id};
use crate::{App, lock, wide};

/// Adresse du serveur, sans barre à la fin. Vide : la page dit que les comptes ne sont pas ouverts.
const SERVER: &str = "https://zek-companion.hunting-companion.workers.dev";
const ACCOUNT: &str = "account.json";
const KNOWN: &str = "sync.json";

/// Pour recevoir les runs des autres appareils.
const EVERY: Duration = Duration::from_secs(120);
/// Une note est enregistrée pendant qu'on l'écrit : on attend un peu avant d'envoyer.
const SETTLE: Duration = Duration::from_secs(3);
const SIGN_IN_LIMIT: Duration = Duration::from_secs(300);

/// Ce qui est gardé sur cet appareil quand on est connecté.
#[derive(Clone, Serialize, Deserialize)]
struct Session {
    /// Chiffrée par Windows : illisible depuis un autre compte Windows ou un autre PC.
    key: String,
    device_id: String,
    device: String,
    user: User,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    /// La clé déchiffrée.
    token: String,
    known: Known,
    signing_in: Option<JoinHandle<()>>,
    syncing: bool,
    last_sync_ms: Option<u64>,
    error: Option<String>,
}

pub struct Account {
    server: Option<Server>,
    folder: PathBuf,
    inner: Mutex<Inner>,
    /// Toujours verrouillé après `inner`.
    friends: Mutex<Friends>,
    /// Pris pendant tout un échange sur les amis.
    pub friends_turn: tokio::sync::Mutex<()>,
    wake: Notify,
}

/// Ce que l'interface affiche.
#[derive(Clone, Serialize)]
pub struct AccountView {
    /// Faux tant que le serveur n'existe pas.
    available: bool,
    user: Option<User>,
    /// Nom de cet appareil, ou celui proposé avant la connexion.
    device: String,
    signing_in: bool,
    syncing: bool,
    last_sync_ms: Option<u64>,
    /// Runs qui ne sont pas encore sur le serveur.
    waiting_runs: usize,
    error: Option<String>,
}

fn server_address() -> String {
    #[cfg(debug_assertions)]
    if let Ok(address) = std::env::var("ZEK_SERVER") {
        return address;
    }
    SERVER.to_owned()
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn random() -> Result<String, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Chiffre ou déchiffre avec le compte Windows de l'utilisateur.
fn windows_protect(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len().try_into().ok()?,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    let (none, flags) = (ptr::null(), CRYPTPROTECT_UI_FORBIDDEN);
    // SAFETY: `input` décrit `data`, seulement lu pendant l'appel. En cas de succès, Windows alloue
    // `output`, copié puis libéré une seule fois.
    unsafe {
        let done = if protect {
            CryptProtectData(
                &input,
                none,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        } else {
            let title = ptr::null_mut();
            CryptUnprotectData(
                &input,
                title,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                flags,
                &mut output,
            )
        };
        if done == 0 {
            return None;
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Some(result)
    }
}

fn open_token(session: &Session) -> Option<String> {
    let token = windows_protect(&STANDARD.decode(&session.key).ok()?, false)?;
    String::from_utf8(token).ok()
}

impl Account {
    pub fn load(folder: &Path) -> Self {
        let address = server_address();
        let session = store::load::<Option<Session>>(&folder.join(ACCOUNT)).unwrap_or_default();
        // Clé illisible (dossier copié depuis un autre PC) : il faudra se reconnecter.
        let token = session.as_ref().and_then(open_token);
        let inner = Inner {
            session: session.filter(|_| token.is_some()),
            token: token.unwrap_or_default(),
            known: store::load(&folder.join(KNOWN)).unwrap_or_default(),
            ..Inner::default()
        };
        let friends = match inner.session {
            Some(_) => Friends::load(folder),
            None => Friends::default(),
        };
        Self {
            server: (!address.is_empty()).then(|| Server::new(address)),
            folder: folder.to_owned(),
            inner: Mutex::new(inner),
            friends: Mutex::new(friends),
            friends_turn: tokio::sync::Mutex::new(()),
            wake: Notify::new(),
        }
    }

    /// Demande un échange avec le serveur, sans l'attendre.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// Runs faites sur un autre appareil, et son nom.
    pub fn other_devices(&self) -> BTreeMap<String, String> {
        let inner = lock(&self.inner);
        let mine = inner.session.as_ref().map(|session| &session.device);
        let runs = inner.known.runs.iter();
        runs.filter(|(_, device)| Some(*device) != mine)
            .map(|(id, device)| (id.clone(), device.clone()))
            .collect()
    }

    fn view(&self, runs: &[SavedRun]) -> AccountView {
        let inner = lock(&self.inner);
        let known = &inner.known.runs;
        AccountView {
            available: self.server.is_some(),
            user: inner.session.as_ref().map(|session| session.user.clone()),
            device: inner.session.as_ref().map_or_else(
                || {
                    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "My PC".to_owned());
                    device_name(&name)
                },
                |session| session.device.clone(),
            ),
            signing_in: inner.signing_in.is_some(),
            syncing: inner.syncing,
            last_sync_ms: inner.last_sync_ms,
            waiting_runs: runs
                .iter()
                .filter(|saved| !known.contains_key(&saved.id))
                .count(),
            error: inner.error.clone(),
        }
    }

    /// Lit les amis, avec la personne connectée.
    pub fn with_friends<T>(&self, read: impl FnOnce(Option<&User>, &Friends) -> T) -> T {
        let inner = lock(&self.inner);
        let user = inner.session.as_ref().map(|session| &session.user);
        read(user, &lock(&self.friends))
    }

    /// Lit les runs de tout le groupe : l'utilisateur d'abord, puis ses amis.
    pub fn with_group<T>(&self, mine: &[SavedRun], read: impl FnOnce(&[Hunter]) -> T) -> T {
        self.with_friends(|_, friends| {
            let me = Hunter {
                id: None,
                name: "you",
                runs: mine,
            };
            let others = friends.people().map(|(person, runs)| Hunter {
                id: Some(&person.id),
                name: &person.name,
                runs,
            });
            read(&[me].into_iter().chain(others).collect::<Vec<_>>())
        })
    }

    /// Change les amis, sauf si la personne s'est déconnectée entre-temps.
    pub fn change_friends<T>(
        &self,
        token: &str,
        change: impl FnOnce(&mut Friends, &Path) -> T,
    ) -> Result<T, Failure> {
        let inner = lock(&self.inner);
        if inner.session.is_none() || inner.token != token {
            return Err(Failure::SignedOut);
        }
        Ok(change(&mut lock(&self.friends), &self.folder))
    }

    pub fn connected(&self) -> Option<(Server, String)> {
        let inner = lock(&self.inner);
        inner.session.as_ref()?;
        Some((self.server.clone()?, inner.token.clone()))
    }

    fn save_known(&self, known: &Known) -> Result<(), Failure> {
        Ok(store::save(&self.folder.join(KNOWN), known)?)
    }

    /// Change ce qu'on sait du serveur, sauf si la personne s'est déconnectée entre-temps.
    pub fn update<T>(
        &self,
        token: &str,
        change: impl FnOnce(&mut Known) -> T,
    ) -> Result<T, Failure> {
        let mut inner = lock(&self.inner);
        if inner.session.is_none() || inner.token != token {
            return Err(Failure::SignedOut);
        }
        Ok(change(&mut inner.known))
    }

    /// Écrit sur le disque ce qu'on sait du serveur.
    pub fn remember(&self, token: &str) -> Result<(), Failure> {
        let known = self.update(token, |known| known.clone())?;
        self.save_known(&known)
    }

    /// Oublie la connexion et les amis. Les runs de l'utilisateur restent sur cet appareil.
    fn forget(&self, token: &str, error: Option<String>) {
        let mut inner = lock(&self.inner);
        if inner.token != token {
            return;
        }
        inner.session = None;
        inner.token.clear();
        inner.last_sync_ms = None;
        inner.error = error;
        let _ = fs::remove_file(self.folder.join(ACCOUNT));
        lock(&self.friends).clear(&self.folder);
    }
}

fn device_name(text: &str) -> String {
    let name: String = text.trim().chars().take(40).collect();
    if name.is_empty() {
        "My PC".to_owned()
    } else {
        name
    }
}

fn publish(handle: &AppHandle) {
    let _ = handle.emit("account", account(handle.state()));
}

#[tauri::command]
pub fn account(app: State<App>) -> AccountView {
    app.account.view(&lock(&app.runs))
}

#[tauri::command]
pub async fn profile(app: State<'_, App>) -> Result<Profile, String> {
    let (server, token) = app.account.connected().ok_or("You are signed out.")?;
    let profile = server.profile(&token).await;
    profile.map_err(|failure| failure.to_string())
}

#[tauri::command]
pub fn sync_now(app: State<App>) {
    app.account.wake();
}

/// Ouvre le navigateur, puis attend la réponse en arrière-plan.
#[tauri::command]
pub fn sign_in(handle: AppHandle, app: State<App>, device: &str) -> Result<(), String> {
    let server = app
        .account
        .server
        .clone()
        .ok_or("Accounts are not available yet.")?;
    let device = device_name(device);
    let task = {
        let handle = handle.clone();
        async move {
            let result = timeout(SIGN_IN_LIMIT, wait_for_browser(&handle, &server, device)).await;
            let error = match result {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(error),
                Err(_) => Some("Signing in took too long. Try again.".to_owned()),
            };
            let account = &handle.state::<App>().account;
            {
                let mut inner = lock(&account.inner);
                inner.signing_in = None;
                inner.error = error;
            }
            publish(&handle);
            account.wake();
        }
    };
    {
        // Le verrou est gardé jusqu'à la fin : la tâche ne peut pas finir avant d'être notée ici.
        let mut inner = lock(&app.account.inner);
        inner.error = None;
        if let Some(previous) = inner.signing_in.replace(tauri::async_runtime::spawn(task)) {
            previous.abort();
        }
    }
    publish(&handle);
    Ok(())
}

#[tauri::command]
pub fn cancel_sign_in(handle: AppHandle, app: State<App>) {
    if let Some(task) = lock(&app.account.inner).signing_in.take() {
        task.abort();
    }
    publish(&handle);
}

/// Discord renvoie le navigateur vers cet appareil, jamais vers un autre : un lien de connexion
/// envoyé par quelqu'un d'autre ne peut donc pas lui donner accès au compte.
async fn wait_for_browser(
    handle: &AppHandle,
    server: &Server,
    device: String,
) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|error| format!("Could not start signing in: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let (verifier, state) = (random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let address = server.address();
    open_address(&format!(
        "{address}/login?port={port}&challenge={challenge}&state={state}"
    ))?;
    let code = loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            continue;
        };
        // Un autre programme connecté sans rien dire ne doit pas bloquer la connexion.
        let answer = timeout(Duration::from_secs(5), read_answer(&mut stream, &state)).await;
        let Ok(Some(answer)) = answer else {
            continue;
        };
        let _ = respond(&mut stream, answer.is_some()).await;
        break answer.ok_or("Signing in was cancelled.")?;
    };
    let account = &handle.state::<App>().account;
    let device_id = lock(&account.inner)
        .session
        .as_ref()
        .map(|session| session.device_id.clone());
    let device_id = match device_id {
        Some(id) => id,
        None => random()?,
    };
    let signed_in = server
        .sign_in(&code, &verifier, &device_id, &device)
        .await
        .map_err(|failure| failure.to_string())?;
    let saved = save_session(account, &signed_in.token, signed_in.user, device_id, device);
    if let Err(error) = saved {
        let _ = server.sign_out(&signed_in.token).await;
        return Err(error);
    }
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    Ok(())
}

fn save_session(
    account: &Account,
    token: &str,
    user: User,
    device_id: String,
    device: String,
) -> Result<(), String> {
    let key = windows_protect(token.as_bytes(), true)
        .ok_or("Windows could not protect the sign-in on this device.")?;
    let mut inner = lock(&account.inner);
    let mut known = inner.known.clone();
    known.sign_in(&user)?;
    let session = Session {
        key: STANDARD.encode(key),
        device_id,
        device,
        user,
    };
    account
        .save_known(&known)
        .map_err(|failure| failure.to_string())?;
    store::save(&account.folder.join(ACCOUNT), &session).map_err(|error| error.to_string())?;
    inner.known = known;
    inner.session = Some(session);
    token.clone_into(&mut inner.token);
    inner.last_sync_ms = None;
    Ok(())
}

/// `None` : ce n'est pas la réponse attendue. `Some(None)` : connexion refusée dans le navigateur.
async fn read_answer(stream: &mut TcpStream, state: &str) -> Option<Option<String>> {
    let mut request = Vec::new();
    let mut buffer = [0; 2048];
    while !request.contains(&b'\n') {
        let size = stream.read(&mut buffer).await.ok()?;
        request.extend_from_slice(&buffer[..size]);
        if size == 0 || request.len() > 16_384 {
            return None;
        }
    }
    parse_answer(&String::from_utf8_lossy(&request), state)
}

fn parse_answer(request: &str, state: &str) -> Option<Option<String>> {
    let path = request.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse("http://127.0.0.1").ok()?.join(path).ok()?;
    let value = |name| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    (value("state")? == state).then(|| value("code"))
}

async fn respond(stream: &mut TcpStream, signed_in: bool) -> std::io::Result<()> {
    let (title, text) = if signed_in {
        ("You can go back to the app", "This tab can be closed.")
    } else {
        (
            "Sign-in cancelled",
            "Nothing was changed. This tab can be closed.",
        )
    };
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Hunting Companion</title>\
         <style>body{{margin:0;height:100vh;display:grid;place-content:center;text-align:center;\
         background:#0b0e12;color:#f6f5f1;font:20px/1.5 'Segoe UI',sans-serif}}h1{{margin:0;font-size:38px}}\
         p{{margin:8px 0;color:#9da6b0}}</style><h1>{title}</h1><p>{text}</p></html>"
    );
    let answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    stream.write_all(answer.as_bytes()).await?;
    stream.shutdown().await
}

/// Ouvre une adresse avec le programme prévu par Windows : le navigateur, ou Steam.
pub fn open_address(address: &str) -> Result<(), String> {
    // Essais automatiques : l'adresse est écrite dans un fichier, aucun navigateur ne s'ouvre.
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("ZEK_BROWSER") {
        return fs::write(path, address).map_err(|error| error.to_string());
    }
    let (verb, address) = (wide("open"), wide(address));
    // SAFETY: les deux textes finissent par un zéro et vivent pendant l'appel.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            address.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // D'après Windows, 32 ou moins est une erreur.
    if result as usize > 32 {
        Ok(())
    } else {
        Err("Your web browser could not be opened.".to_owned())
    }
}

#[tauri::command]
pub async fn sign_out(handle: AppHandle, app: State<'_, App>) -> Result<(), String> {
    if let Some((server, token)) = app.account.connected() {
        // Sans Internet, on se déconnecte quand même ici.
        let _ = server.sign_out(&token).await;
        app.account.forget(&token, None);
        records::clear(&handle);
        let _ = handle.emit("friends", ());
    }
    publish(&handle);
    Ok(())
}

#[tauri::command]
pub async fn sign_out_device(app: State<'_, App>, id: &str) -> Result<(), String> {
    if !is_run_id(id) {
        return Err("Unknown device.".to_owned());
    }
    let (server, token) = app.account.connected().ok_or("You are signed out.")?;
    let done = server.sign_out_device(&token, id).await;
    done.map_err(|failure| failure.to_string())
}

/// Efface tout du serveur. Les runs restent sur les appareils.
#[tauri::command]
pub async fn delete_account(handle: AppHandle, app: State<'_, App>) -> Result<(), String> {
    let (server, token) = app.account.connected().ok_or("You are signed out.")?;
    let done = server.delete_account(&token).await;
    done.map_err(|failure| failure.to_string())?;
    app.account.forget(&token, None);
    lock(&app.account.inner).known = Known::default();
    records::clear(&handle);
    let _ = handle.emit("friends", ());
    let _ = fs::remove_file(app.account.folder.join(KNOWN));
    publish(&handle);
    Ok(())
}

/// Tourne pendant toute la vie du programme.
pub async fn keep_in_sync(handle: AppHandle) {
    let state = handle.state::<App>();
    let account = &state.account;
    loop {
        // Rien pendant une quête : ni échange, ni PB qui change sur l'overlay.
        let recording = lock(&state.status).recording;
        if let Some((server, token)) = account.connected().filter(|_| !recording) {
            lock(&account.inner).syncing = true;
            publish(&handle);
            let result = sync(&handle, &server, &token).await;
            lock(&account.inner).syncing = false;
            match result {
                Err(Failure::SignedOut) => {
                    account.forget(&token, Some(Failure::SignedOut.to_string()));
                }
                Err(failure) => lock(&account.inner).error = Some(failure.to_string()),
                Ok(()) => {
                    let mut inner = lock(&account.inner);
                    inner.error = None;
                    inner.last_sync_ms = Some(now_ms());
                }
            }
            publish(&handle);
            // À part : un problème avec les amis ne doit pas faire croire que les runs sont perdues.
            // Les records viennent après : ils se comparent aux dernières runs des amis.
            if friends::refresh(&handle, &server, &token).await.is_ok() {
                let _ = records::from_this_device(&handle, &server, &token).await;
            }
        }
        if timeout(EVERY, account.wake.notified()).await.is_ok() {
            sleep(SETTLE).await;
        }
    }
}

async fn sync(handle: &AppHandle, server: &Server, token: &str) -> Result<(), Failure> {
    let mut result = Ok(());
    // Une note changée ailleurs entre la réception et l'envoi : un deuxième passage la réunit.
    for _ in 0..2 {
        receive(handle, server, token).await?;
        result = send(handle, server, token).await;
        if !matches!(result, Err(Failure::Conflict)) {
            break;
        }
    }
    result
}

async fn receive(handle: &AppHandle, server: &Server, token: &str) -> Result<(), Failure> {
    let app = handle.state::<App>();
    loop {
        let since = app.account.update(token, |known| known.seq)?;
        let changes = server.changes(token, since).await?;
        let mut news = !changes.notes.is_empty();
        let mut devices = BTreeMap::new();
        for run in changes.runs {
            if !is_run_id(&run.id) {
                continue;
            }
            news |= add_run(&app, &run.id, &run.text()?)?;
            devices.insert(run.id, run.device);
        }
        let known = {
            // L'ordre des verrous est partout le même : notes, puis compte.
            let mut notes = lock(&app.notes);
            let mut changed = notes.clone();
            let known = app.account.update(token, |known| {
                let mut next = known.clone();
                next.runs.extend(devices);
                if let Some(changed) = &mut changed {
                    for note in changes.notes {
                        next.receive_note(changed, note);
                    }
                }
                next.seq = changes.seq;
                next
            })?;
            if *notes != changed {
                store::save(&app.folder.join(NOTES), &changed)?;
                *notes = changed;
            }
            known
        };
        app.account
            .update(token, |current| *current = known.clone())?;
        app.account.save_known(&known)?;
        if news {
            let _ = handle.emit("runs-changed", ());
        }
        if !changes.more {
            return Ok(());
        }
    }
}

/// Enregistre une run reçue. Faux si elle était déjà là.
fn add_run(app: &App, id: &str, text: &str) -> Result<bool, Failure> {
    let saved = SavedRun::parse(id.to_owned(), text);
    let Some(Ok(saved)) = saved else {
        let reason = "A run from another device could not be read. Update the app on this device.";
        return Err(Failure::Local(reason.to_owned()));
    };
    let mut runs = lock(&app.runs);
    if runs.iter().any(|run| run.id == id) {
        return Ok(false);
    }
    fs::create_dir_all(&app.folder)?;
    // Écrit à côté puis renommé : une coupure ne laisse pas de run à moitié écrite.
    let temporary = app.folder.join(format!("{id}.tmp"));
    fs::write(&temporary, text)?;
    fs::rename(temporary, app.folder.join(format!("{id}.jsonl")))?;
    let started = saved.run.started_at_ms;
    let place = runs.partition_point(|run| run.run.started_at_ms <= started);
    runs.insert(place, saved);
    Ok(true)
}

async fn send(handle: &AppHandle, server: &Server, token: &str) -> Result<(), Failure> {
    let app = handle.state::<App>();
    let account = &app.account;
    let device = lock(&account.inner)
        .session
        .as_ref()
        .map(|session| session.device.clone())
        .ok_or(Failure::SignedOut)?;
    let ids: Vec<String> = {
        let runs = lock(&app.runs);
        let ids = runs.iter().map(|saved| saved.id.clone());
        account.update(token, |known| {
            ids.filter(|id| is_run_id(id) && !known.runs.contains_key(id))
                .collect()
        })?
    };
    let mut refused = None;
    let mut sent = 0;
    for id in ids {
        if lock(&app.status).recording {
            break;
        }
        let text = fs::read_to_string(app.folder.join(format!("{id}.jsonl")))?;
        match server.send_run(token, &id, &text).await {
            Ok(()) => account.update(token, |known| {
                known.sent_runs.push(id.clone());
                known.runs.insert(id, device.clone())
            })?,
            // Une run refusée ne doit pas bloquer les suivantes.
            Err(Failure::Refused(reason)) => {
                refused = Some(reason);
                continue;
            }
            Err(failure) => {
                let _ = account.remember(token);
                return Err(failure);
            }
        };
        sent += 1;
        if sent % 10 == 0 {
            account.remember(token)?;
            publish(handle);
        }
    }
    let notes = lock(&app.notes).clone().unwrap_or_default();
    // Notes illisibles : `None` devient vide et ferait croire que tout a été effacé.
    let readable = lock(&app.notes).is_some();
    let changed = account.update(token, |known| known.changed_notes(&notes))?;
    for (id, note) in changed.into_iter().filter(|_| readable) {
        match server.send_note(token, &id, &note).await {
            Ok(seq) => {
                let note = KnownNote { seq, ..note };
                account.update(token, |known| known.notes.insert(id, note))?;
            }
            Err(Failure::Refused(reason)) => refused = Some(reason),
            Err(failure) => {
                let _ = account.remember(token);
                return Err(failure);
            }
        }
    }
    account.remember(token)?;
    refused.map_or(Ok(()), |reason| Err(Failure::Refused(reason)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_kept_on_disk_is_not_readable() {
        let hidden = windows_protect(b"secret", true).unwrap();
        assert!(!hidden.windows(6).any(|part| part == b"secret"));
        assert_eq!(windows_protect(&hidden, false).unwrap(), b"secret");
        assert!(windows_protect(b"anything", false).is_none());
    }

    #[test]
    fn only_the_expected_browser_answer_is_accepted() {
        let ask = |path: &str| parse_answer(&format!("GET {path} HTTP/1.1\r\n"), "good");
        assert_eq!(ask("/?state=good&code=a.b"), Some(Some("a.b".to_owned())));
        assert_eq!(ask("/?state=good&error=cancelled"), Some(None));
        assert_eq!(ask("/?state=bad&code=a.b"), None);
        assert_eq!(ask("/favicon.ico"), None);
        assert_eq!(parse_answer("POST / HTTP/1.1", "good"), None);
    }
}
