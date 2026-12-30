//! Échanges avec le serveur des comptes, et ce que cet appareil sait déjà de son contenu.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use game_reader::RunResult;
use reqwest::{Client, Method, StatusCode, redirect};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Une run normale fait 40 Ko. Au-delà, le fichier reçu n'est pas une run.
const MAX_RUN: u64 = 16 << 20;

#[derive(Debug)]
pub enum Failure {
    /// Le serveur ne reconnaît plus cet appareil.
    SignedOut,
    /// Un autre appareil a changé la note entre-temps.
    Conflict,
    /// Le serveur a refusé, et dit pourquoi.
    Refused(String),
    /// Pas d'Internet, ou serveur en panne : on réessaiera.
    Offline,
    /// Problème sur cet appareil.
    Local(String),
}

impl From<reqwest::Error> for Failure {
    fn from(_: reqwest::Error) -> Self {
        Self::Offline
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Local(error.to_string())
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::SignedOut => "You were signed out on this device. Sign in again.",
            Self::Conflict => "A note is being changed on another device.",
            Self::Offline => "The server could not be reached. Your runs are safe on this device.",
            Self::Refused(reason) | Self::Local(reason) => reason,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct User {
    /// Change si le compte est effacé puis recréé.
    pub id: String,
    /// La personne, même si son compte a été recréé.
    pub discord_id: String,
    pub name: String,
    pub avatar: Option<String>,
    pub created_at: u64,
}

#[derive(Debug, Deserialize)]
pub struct SignedIn {
    pub token: String,
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub last_seen: u64,
    pub current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub user: User,
    pub runs: u32,
    pub devices: Vec<Device>,
}

/// Une autre personne, telle que le serveur la montre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteFriend {
    #[serde(flatten)]
    pub person: Person,
    /// Numéro de sa dernière run.
    pub seq: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FriendList {
    /// Le code à donner pour être ajouté.
    pub code: String,
    pub friends: Vec<RemoteFriend>,
    pub received: Vec<Person>,
    pub sent: Vec<Person>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AskedFriend {
    pub name: String,
    /// Vrai si l'autre personne avait déjà demandé.
    pub accepted: bool,
}

#[derive(Debug, Deserialize)]
pub struct FriendRuns {
    pub seq: u64,
    pub more: bool,
    pub runs: Vec<RemoteRun>,
}

#[derive(Debug, Deserialize)]
pub struct RemoteRun {
    pub id: String,
    /// Vide pour la run d'un ami : ses appareils restent privés.
    #[serde(default)]
    pub device: String,
    data: String,
}

impl RemoteRun {
    #[cfg(test)]
    pub fn new(id: &str, data: String) -> Self {
        Self {
            id: id.to_owned(),
            device: String::new(),
            data,
        }
    }

    pub fn text(&self) -> io::Result<String> {
        unpack(&self.data)
    }
}

/// Un record, pour le message sur Discord. Le serveur connaît déjà le nom des personnes.
#[derive(Debug, Serialize)]
pub struct RemoteRecord {
    pub quest: String,
    pub weapon: Option<String>,
    pub players: u8,
    pub final_ms: u32,
    pub previous_ms: u32,
    /// L'ami qui avait le record. Absent : la même personne.
    pub holder: Option<String>,
}

/// Une run postée à la main sur le salon Discord du groupe.
#[derive(Debug, Serialize)]
pub struct SharedRun {
    pub quest: String,
    pub monsters: String,
    pub weapon: Option<String>,
    pub players: Option<u8>,
    pub result: RunResult,
    pub time_ms: Option<u32>,
    pub is_pb: bool,
    pub dps: Option<u32>,
    pub splits: Vec<SharedSplit>,
}

#[derive(Debug, Serialize)]
pub struct SharedSplit {
    pub name: String,
    pub time_ms: u32,
}

#[derive(Debug, Deserialize)]
pub struct RemoteNote {
    pub run_id: String,
    pub seq: u64,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct Changes {
    pub seq: u64,
    pub more: bool,
    pub runs: Vec<RemoteRun>,
    pub notes: Vec<RemoteNote>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KnownNote {
    pub seq: u64,
    pub text: String,
}

/// Ce que le serveur contient déjà, d'après cet appareil. Gardé après une déconnexion : les runs
/// d'une personne ne doivent pas partir dans le compte d'une autre.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub owner: Option<User>,
    /// Dernier changement reçu.
    pub seq: u64,
    /// Runs présentes sur le serveur, et l'appareil qui les a faites.
    pub runs: BTreeMap<String, String>,
    pub notes: BTreeMap<String, KnownNote>,
    /// Runs envoyées par cet appareil, pas encore comparées à celles des amis.
    pub sent_runs: Vec<String>,
    /// Records à écrire sur Discord.
    pub unposted: Vec<String>,
}

impl Known {
    /// Refuse une autre personne. Un compte effacé puis recréé repart de zéro.
    pub fn sign_in(&mut self, user: &User) -> Result<(), String> {
        match &self.owner {
            Some(owner) if owner.discord_id != user.discord_id => {
                return Err(format!(
                    "The runs on this device belong to {}. Sign in with that Discord account.",
                    owner.name
                ));
            }
            Some(owner) if owner.id == user.id => {}
            _ => *self = Self::default(),
        }
        self.owner = Some(user.clone());
        Ok(())
    }

    /// Applique une note reçue. Rien n'est perdu si elle a aussi changé ici.
    pub fn receive_note(&mut self, notes: &mut BTreeMap<String, String>, remote: RemoteNote) {
        let RemoteNote { run_id, seq, text } = remote;
        let base = self.notes.get(&run_id).map_or("", |note| &note.text);
        let local = notes.get(&run_id).map_or("", String::as_str);
        let merged = merge_note(base, local, &text);
        if merged.is_empty() {
            notes.remove(&run_id);
        } else {
            notes.insert(run_id.clone(), merged);
        }
        self.notes.insert(run_id, KnownNote { seq, text });
    }

    /// Notes changées ici depuis le dernier échange. Une note effacée part vide.
    pub fn changed_notes(&self, notes: &BTreeMap<String, String>) -> Vec<(String, KnownNote)> {
        let removed = self
            .notes
            .iter()
            .filter(|(id, known)| !notes.contains_key(*id) && !known.text.is_empty())
            .map(|(id, known)| (id, known.seq, ""));
        let changed = notes.iter().filter_map(|(id, text)| {
            let known = self.notes.get(id);
            (known.map_or("", |known| &known.text) != text)
                .then(|| (id, known.map_or(0, |known| known.seq), text.as_str()))
        });
        removed
            .chain(changed)
            .filter(|(id, ..)| is_run_id(id))
            .map(|(id, seq, text)| {
                let text = text.to_owned();
                (id.clone(), KnownNote { seq, text })
            })
            .collect()
    }
}

/// `base` : le dernier texte connu des deux côtés. Si les deux ont changé, on garde les deux.
pub fn merge_note(base: &str, local: &str, remote: &str) -> String {
    if local == base {
        remote.to_owned()
    } else if remote == base {
        local.to_owned()
    } else if remote.contains(local) {
        remote.to_owned()
    } else if local.contains(remote) {
        local.to_owned()
    } else {
        format!("{local}\n\n{remote}")
    }
}

/// Le nom vient du serveur et devient un nom de fichier : rien d'autre qu'un nom simple.
pub fn is_run_id(id: &str) -> bool {
    (1..=100).contains(&id.len())
        && id
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, b'-' | b'_'))
}

pub fn pack(text: &str) -> io::Result<String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(text.as_bytes())?;
    Ok(STANDARD.encode(encoder.finish()?))
}

fn unpack(data: &str) -> io::Result<String> {
    let packed = STANDARD.decode(data).map_err(io::Error::other)?;
    let mut text = String::new();
    GzDecoder::new(&*packed)
        .take(MAX_RUN)
        .read_to_string(&mut text)?;
    Ok(text)
}

#[derive(Clone)]
pub struct Server {
    client: Client,
    address: String,
}

impl Server {
    pub fn new(address: String) -> Self {
        // Le module des mises à jour fait la même chose : le premier des deux gagne.
        #[expect(
            deprecated,
            reason = "celui du module des mises à jour, déjà dans le programme"
        )]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(40))
            .build()
            .expect("réglages fixes du client web");
        Self { client, address }
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<T, Failure> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.address));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let answer = request.send().await?;
        let status = answer.status();
        if status.is_success() {
            return Ok(answer.json().await?);
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(Failure::SignedOut);
        }
        if status == StatusCode::CONFLICT {
            return Err(Failure::Conflict);
        }
        #[derive(Deserialize)]
        struct Reason {
            error: String,
        }
        // Sans explication, ce n'est pas notre serveur qui a répondu (limite du jour, panne).
        match answer.json::<Reason>().await {
            Ok(Reason { error }) if status != StatusCode::INTERNAL_SERVER_ERROR => {
                Err(Failure::Refused(error))
            }
            _ => Err(Failure::Offline),
        }
    }

    pub async fn sign_in(
        &self,
        code: &str,
        verifier: &str,
        device_id: &str,
        device: &str,
    ) -> Result<SignedIn, Failure> {
        let body =
            json!({ "code": code, "verifier": verifier, "device_id": device_id, "device": device });
        self.call(Method::POST, "/token", None, Some(body)).await
    }

    pub async fn profile(&self, token: &str) -> Result<Profile, Failure> {
        self.call(Method::GET, "/account", Some(token), None).await
    }

    pub async fn changes(&self, token: &str, since: u64) -> Result<Changes, Failure> {
        let path = format!("/changes?since={since}");
        self.call(Method::GET, &path, Some(token), None).await
    }

    pub async fn send_run(&self, token: &str, id: &str, text: &str) -> Result<(), Failure> {
        let body = json!({ "data": pack(text)? });
        self.done(Method::PUT, &format!("/runs/{id}"), token, Some(body))
            .await
    }

    pub async fn send_record(
        &self,
        token: &str,
        run: &str,
        record: &RemoteRecord,
    ) -> Result<(), Failure> {
        let body = serde_json::to_value(record).map_err(io::Error::from)?;
        self.done(Method::PUT, &format!("/records/{run}"), token, Some(body))
            .await
    }

    pub async fn share_run(&self, token: &str, id: &str, run: &SharedRun) -> Result<(), Failure> {
        let body = serde_json::to_value(run).map_err(io::Error::from)?;
        self.done(Method::POST, &format!("/shared/{id}"), token, Some(body))
            .await
    }

    /// Renvoie le numéro de la note enregistrée.
    pub async fn send_note(&self, token: &str, id: &str, note: &KnownNote) -> Result<u64, Failure> {
        #[derive(Deserialize)]
        struct Saved {
            seq: u64,
        }
        let body = json!({ "text": note.text, "base": note.seq });
        let path = format!("/notes/{id}");
        let saved: Saved = self
            .call(Method::PUT, &path, Some(token), Some(body))
            .await?;
        Ok(saved.seq)
    }

    pub async fn friends(&self, token: &str) -> Result<FriendList, Failure> {
        self.call(Method::GET, "/friends", Some(token), None).await
    }

    pub async fn ask_friend(&self, token: &str, code: &str) -> Result<AskedFriend, Failure> {
        let body = json!({ "code": code });
        self.call(Method::POST, "/friends", Some(token), Some(body))
            .await
    }

    pub async fn accept_friend(&self, token: &str, id: &str) -> Result<(), Failure> {
        self.friend(Method::PUT, token, id).await
    }

    pub async fn remove_friend(&self, token: &str, id: &str) -> Result<(), Failure> {
        self.friend(Method::DELETE, token, id).await
    }

    async fn friend(&self, method: Method, token: &str, id: &str) -> Result<(), Failure> {
        if !is_run_id(id) {
            return Err(Failure::Refused("Unknown friend.".to_owned()));
        }
        self.done(method, &format!("/friends/{id}"), token, None)
            .await
    }

    pub async fn friend_runs(
        &self,
        token: &str,
        id: &str,
        since: u64,
    ) -> Result<FriendRuns, Failure> {
        let path = format!("/friends/{id}?since={since}");
        self.call(Method::GET, &path, Some(token), None).await
    }

    pub async fn sign_out(&self, token: &str) -> Result<(), Failure> {
        self.done(Method::POST, "/logout", token, None).await
    }

    pub async fn sign_out_device(&self, token: &str, id: &str) -> Result<(), Failure> {
        self.done(Method::DELETE, &format!("/devices/{id}"), token, None)
            .await
    }

    pub async fn delete_account(&self, token: &str) -> Result<(), Failure> {
        self.done(Method::DELETE, "/account", token, None).await
    }

    async fn done(
        &self,
        method: Method,
        path: &str,
        token: &str,
        body: Option<Value>,
    ) -> Result<(), Failure> {
        self.call::<Value>(method, path, Some(token), body).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, discord_id: &str) -> User {
        User {
            id: id.to_owned(),
            discord_id: discord_id.to_owned(),
            name: discord_id.to_owned(),
            avatar: None,
            created_at: 0,
        }
    }

    #[test]
    fn a_run_is_smaller_on_the_way_and_comes_back_identical() {
        let text = r#"{"type":"monster_health","value":7690.8}"#.repeat(1_000);
        let packed = pack(&text).unwrap();
        assert!(packed.len() * 20 < text.len());
        assert_eq!(unpack(&packed).unwrap(), text);
        assert!(unpack("not a run").is_err());
    }

    #[test]
    fn a_run_name_can_never_leave_its_folder() {
        assert!(is_run_id("2026-12-28T14-12-58-536_quest-93"));
        for id in ["", "..", "../x", "a/b", "a\\b", "C:x", "a.jsonl"] {
            assert!(!is_run_id(id), "{id}");
        }
    }

    #[test]
    fn a_note_changed_on_both_devices_keeps_both_texts() {
        assert_eq!(merge_note("a", "a", "b"), "b");
        assert_eq!(merge_note("a", "b", "a"), "b");
        assert_eq!(merge_note("a", "a", ""), "");
        assert_eq!(merge_note("a", "pc", "claw"), "pc\n\nclaw");
        // Déjà réunies par l'autre appareil : pas de doublon.
        assert_eq!(merge_note("a", "pc", "pc\n\nclaw"), "pc\n\nclaw");
        // Effacée ici, réécrite là-bas : le texte gagne.
        assert_eq!(merge_note("a", "", "b"), "b");
        // Effacée ici seulement.
        assert_eq!(merge_note("a", "", "a"), "");
    }

    #[test]
    fn only_changed_notes_are_sent() {
        let mut known = Known::default();
        let mut notes = BTreeMap::from([("same".to_owned(), "x".to_owned())]);
        for (id, text) in [("same", "x"), ("removed", "y"), ("changed", "old")] {
            let note = RemoteNote {
                run_id: id.to_owned(),
                seq: 4,
                text: text.to_owned(),
            };
            known.receive_note(&mut notes, note);
        }
        assert!(known.changed_notes(&notes).is_empty());
        notes.remove("removed");
        notes.insert("changed".to_owned(), "new".to_owned());
        notes.insert("added".to_owned(), "z".to_owned());
        let sent: Vec<_> = known
            .changed_notes(&notes)
            .into_iter()
            .map(|(id, note)| (id, note.seq, note.text))
            .collect();
        let expected = [("removed", 4, ""), ("added", 0, "z"), ("changed", 4, "new")]
            .map(|(id, seq, text)| (id.to_owned(), seq, text.to_owned()));
        assert_eq!(sent, expected);
    }

    #[test]
    fn runs_never_go_to_the_account_of_someone_else() {
        let mut known = Known::default();
        known.sign_in(&user("1", "alice")).unwrap();
        known.seq = 9;
        assert!(known.sign_in(&user("2", "bob")).is_err());
        known.sign_in(&user("1", "alice")).unwrap();
        assert_eq!(known.seq, 9);
        // Compte effacé puis recréé : tout est à renvoyer.
        known.sign_in(&user("3", "alice")).unwrap();
        assert_eq!(known.seq, 0);
    }
}
