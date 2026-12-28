/// Pourquoi une valeur n'a pas pu être lue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    /// Un pointeur de la chaîne est nul : la donnée n'existe pas pour l'instant.
    Null,
    /// Windows a refusé ou n'a lu qu'une partie de la donnée.
    Unreadable,
}

/// Accès en lecture seule à la mémoire du jeu (ou à une mémoire simulée dans les tests).
pub trait Memory {
    fn read(&self, address: u64, buffer: &mut [u8]) -> Result<(), ReadError>;

    fn read_pointer(&self, address: u64) -> Result<u64, ReadError> {
        let mut bytes = [0; 8];
        self.read(address, &mut bytes)?;
        match u64::from_le_bytes(bytes) {
            0 => Err(ReadError::Null),
            pointer => Ok(pointer),
        }
    }

    /// Pour chaque décalage : lit le pointeur à l'adresse courante, puis ajoute le décalage.
    /// Renvoie l'adresse de la valeur finale, sans la lire.
    fn follow(&self, address: u64, offsets: &[u64]) -> Result<u64, ReadError> {
        offsets.iter().try_fold(address, |address, offset| {
            self.read_pointer(address)?
                .checked_add(*offset)
                .ok_or(ReadError::Unreadable)
        })
    }

    /// Comme `follow`, mais le décalage est ajouté avant chaque lecture de pointeur.
    /// Renvoie le dernier pointeur lu.
    fn follow_pointers(&self, address: u64, offsets: &[u64]) -> Result<u64, ReadError> {
        offsets.iter().try_fold(address, |address, offset| {
            self.read_pointer(address.checked_add(*offset).ok_or(ReadError::Unreadable)?)
        })
    }

    fn read_i32(&self, address: u64) -> Result<i32, ReadError> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(i32::from_le_bytes(bytes))
    }

    fn read_f32(&self, address: u64) -> Result<f32, ReadError> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(f32::from_le_bytes(bytes))
    }
}

#[cfg(test)]
pub mod fake {
    use super::{Memory, ReadError};
    use std::collections::HashMap;

    /// Mémoire simulée : seuls les octets écrits sont lisibles.
    #[derive(Default)]
    pub struct FakeMemory(HashMap<u64, u8>);

    impl FakeMemory {
        pub fn put(&mut self, address: u64, bytes: &[u8]) {
            self.0.extend((address..).zip(bytes.iter().copied()));
        }
    }

    impl Memory for FakeMemory {
        fn read(&self, address: u64, buffer: &mut [u8]) -> Result<(), ReadError> {
            for (address, byte) in (address..).zip(buffer) {
                *byte = *self.0.get(&address).ok_or(ReadError::Unreadable)?;
            }
            Ok(())
        }
    }
}
