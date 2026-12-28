//! Déchiffrement des PV des monstres et de leurs parties, et des statistiques d'arme du DPS meter.
//! Rien d'autre : chaque donnée a eu l'accord de l'utilisateur (voir `README.md`).
//!
//! Calcul repris de HunterPie (Apache-2.0, voir `THIRD_PARTY.md`).

use std::arch::x86_64::{__m128i, _mm_aesdeclast_si128, _mm_xor_si128};

use crate::{AddressMap, Memory, ReadError};

type Block = [u8; 16];

pub struct HealthKeys {
    key: Block,
    round: Block,
}

impl HealthKeys {
    pub fn read(memory: &impl Memory, base: u64, map: &AddressMap) -> Result<Self, ReadError> {
        let mut keys = Self {
            key: [0; 16],
            round: [0; 16],
        };
        memory.read(base + map.address("Encryption::Key"), &mut keys.key)?;
        memory.read(base + map.address("Encryption::Round"), &mut keys.round)?;
        Ok(keys)
    }

    /// `None` si le processeur n'a pas les instructions AES.
    pub fn decrypt(&self, encrypted: Block) -> Option<f32> {
        if !is_x86_feature_detected!("aes") {
            return None;
        }
        // SAFETY: la présence des instructions AES vient d'être vérifiée.
        let [a, b, c, d, ..] = unsafe { decrypt_block(encrypted, self.key, self.round) };
        Some(f32::from_le_bytes([a, b, c, d]))
    }
}

#[target_feature(enable = "aes")]
fn decrypt_block(encrypted: Block, key: Block, round: Block) -> Block {
    let state = _mm_xor_si128(to_vector(encrypted), to_vector(key));
    from_vector(_mm_aesdeclast_si128(state, to_vector(round)))
}

fn to_vector(block: Block) -> __m128i {
    // SAFETY: deux types de 16 octets où toute combinaison de bits est valide.
    unsafe { std::mem::transmute(block) }
}

fn from_vector(vector: __m128i) -> Block {
    // SAFETY: deux types de 16 octets où toute combinaison de bits est valide.
    unsafe { std::mem::transmute(vector) }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::arch::x86_64::_mm_aesenclast_si128;

    pub const KEY: Block = *b"zek-test-key-001";
    pub const ROUND: Block = *b"zek-test-round-1";

    /// Opération inverse, pour fabriquer des PV chiffrés simulés.
    pub fn encrypt(value: f32) -> Block {
        #[target_feature(enable = "aes")]
        fn encrypt_block(plain: Block) -> Block {
            let state = _mm_xor_si128(to_vector(plain), to_vector(ROUND));
            from_vector(_mm_aesenclast_si128(state, to_vector(KEY)))
        }
        assert!(is_x86_feature_detected!("aes"));
        let mut plain = [0; 16];
        plain[..4].copy_from_slice(&value.to_le_bytes());
        // SAFETY: la présence des instructions AES vient d'être vérifiée.
        unsafe { encrypt_block(plain) }
    }

    #[test]
    fn decrypts_what_was_encrypted() {
        let keys = HealthKeys {
            key: KEY,
            round: ROUND,
        };
        for value in [0.0, 1.0, 24_960.0, 52_000.5] {
            assert_eq!(keys.decrypt(encrypt(value)), Some(value));
        }
    }

    #[test]
    fn matches_the_aes_standard() {
        // Dans la table inverse officielle d'AES, 0x00 devient 0x52.
        let keys = HealthKeys {
            key: [0; 16],
            round: [0; 16],
        };
        assert_eq!(keys.decrypt([0; 16]), Some(f32::from_le_bytes([0x52; 4])));
    }
}
