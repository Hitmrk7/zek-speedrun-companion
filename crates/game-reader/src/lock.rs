//! Un seul programme enregistre à la fois, sinon chaque run serait notée deux fois.

use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Libéré à la fermeture du programme, même après un plantage.
pub struct RecorderLock(HANDLE);

impl RecorderLock {
    /// `None` si un autre programme du projet tourne déjà.
    pub fn acquire() -> Option<Self> {
        Self::named("Local\\ZekSpeedrunCompanionRecorder")
    }

    /// Pareil, pour un autre usage que l'enregistrement.
    pub fn named(name: &str) -> Option<Self> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: `name` finit par un zéro et vit pendant l'appel.
        let (handle, error) = unsafe {
            let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
            (handle, GetLastError())
        };
        if handle.is_null() {
            return None;
        }
        let lock = Self(handle);
        (error != ERROR_ALREADY_EXISTS).then_some(lock)
    }
}

impl Drop for RecorderLock {
    fn drop(&mut self) {
        // SAFETY: handle valide, fermé une seule fois.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::RecorderLock;

    #[test]
    fn only_one_program_records_at_a_time() {
        let name = format!("Local\\ZekLockTest{}", std::process::id());
        let first = RecorderLock::named(&name);
        assert!(first.is_some());
        assert!(RecorderLock::named(&name).is_none());
        drop(first);
        assert!(RecorderLock::named(&name).is_some());
    }
}
