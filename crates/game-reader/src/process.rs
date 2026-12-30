//! Accès au processus du jeu, avec les droits minimaux de lecture.

use std::ffi::c_void;
use std::{fmt, mem, ptr};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    QueryFullProcessImageNameW,
};

use crate::{Memory, ReadError};

const GAME_EXE: &str = "MonsterHunterWilds.exe";
/// Code renvoyé par Windows tant qu'un processus tourne (`STILL_ACTIVE`).
const STILL_ACTIVE: u32 = 259;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttachError {
    GameNotRunning,
    /// Windows refuse l'ouverture en lecture. On s'arrête là, sans contournement.
    OpenRefused(u32),
    /// Le jeu est ouvert, mais son exe n'est pas encore lisible (démarrage).
    NotReady(u32),
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: le handle est valide et n'est fermé qu'ici.
        unsafe { CloseHandle(self.0) };
    }
}

pub struct GameProcess {
    handle: Handle,
    pub base: u64,
    pub version: String,
}

impl GameProcess {
    pub fn attach() -> Result<Self, AttachError> {
        Self::open(find_process(GAME_EXE).ok_or(AttachError::GameNotRunning)?)
    }

    fn open(process_id: u32) -> Result<Self, AttachError> {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ;
        // SAFETY: appel sans pointeur ; le résultat est vérifié juste après.
        let handle = unsafe { OpenProcess(rights, 0, process_id) };
        if handle.is_null() {
            return Err(AttachError::OpenRefused(last_error()));
        }
        let handle = Handle(handle);
        let base = main_module(&handle).ok_or_else(|| AttachError::NotReady(last_error()))?;
        let version = exe_path(&handle)
            .and_then(|path| file_version(&path))
            .unwrap_or_else(|| "unknown".to_owned());
        Ok(Self {
            handle,
            base,
            version,
        })
    }

    pub fn is_running(&self) -> bool {
        let mut code = 0;
        // SAFETY: handle valide, `code` vit pendant l'appel.
        unsafe { GetExitCodeProcess(self.handle.0, &mut code) != 0 && code == STILL_ACTIVE }
    }
}

impl Memory for GameProcess {
    fn read(&self, address: u64, buffer: &mut [u8]) -> Result<(), ReadError> {
        let mut read = 0;
        // SAFETY: Windows écrit au plus `buffer.len()` octets dans `buffer`.
        let ok = unsafe {
            ReadProcessMemory(
                self.handle.0,
                address as *const c_void,
                buffer.as_mut_ptr().cast(),
                buffer.len(),
                &mut read,
            )
        };
        if ok != 0 && read == buffer.len() {
            Ok(())
        } else {
            Err(ReadError::Unreadable)
        }
    }
}

impl fmt::Display for AttachError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GameNotRunning => write!(f, "game not running"),
            Self::OpenRefused(code) => {
                write!(f, "Windows refused read access (error {code})")
            }
            Self::NotReady(code) => write!(f, "game is starting (code {code})"),
        }
    }
}

fn last_error() -> u32 {
    // SAFETY: aucune condition.
    unsafe { GetLastError() }
}

/// Sans rien ouvrir : seulement la liste des programmes de Windows.
pub fn is_game_running() -> bool {
    find_process(GAME_EXE).is_some()
}

/// Cherche dans la liste des processus de Windows, sans ouvrir aucun processus.
fn find_process(name: &str) -> Option<u32> {
    // SAFETY: appel sans pointeur ; le résultat est vérifié juste après.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let snapshot = Handle(snapshot);
    // SAFETY: structure C composée d'entiers, valide à zéro.
    let mut entry: PROCESSENTRY32W = unsafe { mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    // SAFETY: `snapshot` est valide et `entry.dwSize` est renseigné.
    let mut found = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    while found {
        let end = entry.szExeFile.iter().position(|unit| *unit == 0);
        let exe = String::from_utf16_lossy(&entry.szExeFile[..end.unwrap_or(0)]);
        if exe.eq_ignore_ascii_case(name) {
            return Some(entry.th32ProcessID);
        }
        // SAFETY: mêmes conditions que ci-dessus.
        found = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    None
}

/// Adresse de l'exe en mémoire : Windows liste toujours l'exe en premier.
fn main_module(process: &Handle) -> Option<u64> {
    let mut module = ptr::null_mut();
    let mut needed = 0;
    // SAFETY: Windows écrit au plus la taille d'un module dans `module`.
    let ok = unsafe {
        K32EnumProcessModules(
            process.0,
            &mut module,
            size_of_val(&module) as u32,
            &mut needed,
        )
    };
    (ok != 0 && !module.is_null()).then_some(module as u64)
}

/// Chemin de l'exe, en UTF-16 terminé par zéro.
fn exe_path(process: &Handle) -> Option<Vec<u16>> {
    let mut path = vec![0; 32_768];
    let mut length = path.len() as u32;
    // SAFETY: `length` donne la taille réelle de `path`.
    let ok = unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut length) };
    path.truncate(length as usize);
    path.push(0);
    (ok != 0).then_some(path)
}

/// Version inscrite dans un fichier. `path` doit se terminer par zéro.
fn file_version(path: &[u16]) -> Option<String> {
    assert_eq!(path.last(), Some(&0));
    // SAFETY: `path` se termine par zéro ; Windows accepte un second paramètre nul.
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), ptr::null_mut()) };
    if size == 0 {
        return None;
    }
    let mut data = vec![0_u8; size as usize];
    // SAFETY: `data` fait exactement `size` octets.
    if unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let mut value = ptr::null_mut();
    let mut length = 0;
    let root = [u16::from(b'\\'), 0];
    // SAFETY: `data` vient de l'appel précédent ; `value` pointera à l'intérieur.
    let ok =
        unsafe { VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut value, &mut length) };
    if ok == 0 || value.is_null() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return None;
    }
    // SAFETY: taille vérifiée ci-dessus ; lecture sans exigence d'alignement.
    let info: VS_FIXEDFILEINFO = unsafe { ptr::read_unaligned(value.cast()) };
    Some(format!(
        "{}.{}.{}.{}",
        info.dwFileVersionMS >> 16,
        info.dwFileVersionMS & 0xFFFF,
        info.dwFileVersionLS >> 16,
        info.dwFileVersionLS & 0xFFFF
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vérifie les droits minimaux sur notre propre programme de test.
    #[test]
    fn minimal_rights_are_enough_to_read_a_process() {
        let process = GameProcess::open(std::process::id()).unwrap();
        assert!(process.is_running());
        let mut signature = [0; 2];
        process.read(process.base, &mut signature).unwrap();
        assert_eq!(&signature, b"MZ");

        let value = 0x1122_3344_5566_7788_u64;
        let address = &raw const value as u64;
        assert_eq!(process.read_pointer(address), Ok(value));
        assert_eq!(process.read_pointer(8), Err(ReadError::Unreadable));
    }

    #[test]
    fn unknown_process_is_not_found() {
        assert_eq!(find_process("zek-no-such-process.exe"), None);
    }

    /// Nécessite le jeu installé : `cargo test -- --ignored`.
    #[test]
    #[ignore = "nécessite le jeu installé"]
    fn reads_the_installed_game_version() {
        let path = r"C:\Program Files (x86)\Steam\steamapps\common\MonsterHunterWilds\MonsterHunterWilds.exe";
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        assert_eq!(file_version(&path).as_deref(), Some("1.43.0.0"));
    }
}
