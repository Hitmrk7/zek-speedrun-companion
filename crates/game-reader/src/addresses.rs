use std::collections::HashMap;

/// Adresses du jeu, valables pour une seule version exacte.
#[derive(Debug)]
pub struct AddressMap {
    addresses: HashMap<&'static str, u64>,
    offsets: HashMap<&'static str, Vec<u64>>,
}

impl AddressMap {
    /// `None` si cette version exacte n'est pas prise en charge.
    pub fn for_version(version: &str) -> Option<Self> {
        match version {
            "1.43.0.0" => Some(Self::parse(include_str!("../addresses/1.43.0.0.txt"))),
            _ => None,
        }
    }

    /// Les fichiers sont inclus à la compilation : une erreur ici est une erreur de notre part.
    fn parse(text: &'static str) -> Self {
        let mut map = Self {
            addresses: HashMap::new(),
            offsets: HashMap::new(),
        };
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<_> = line.split_whitespace().collect();
            match parts[..] {
                ["Address", name, value] => {
                    map.addresses.insert(name, hex(value));
                }
                ["Offset", name, values] => {
                    map.offsets
                        .insert(name, values.split(',').map(hex).collect());
                }
                _ => panic!("ligne d'adresse invalide : {line}"),
            }
        }
        map
    }

    pub fn address(&self, name: &str) -> u64 {
        self.addresses[name]
    }

    pub fn offsets(&self, name: &str) -> &[u64] {
        &self.offsets[name]
    }
}

fn hex(value: &str) -> u64 {
    value
        .strip_prefix("0x")
        .and_then(|digits| u64::from_str_radix(digits, 16).ok())
        .unwrap_or_else(|| panic!("nombre hexadécimal invalide : {value}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_version_is_accepted() {
        assert!(AddressMap::for_version("1.43.0.0").is_some());
        assert!(AddressMap::for_version("1.43.0.1").is_none());
        assert!(AddressMap::for_version("1.42.0.3").is_none());
    }

    #[test]
    fn needed_entries_are_present() {
        let map = AddressMap::for_version("1.43.0.0").unwrap();
        assert_eq!(map.address("Game::QuestManager"), 0x148E_BCD0);
        assert_eq!(map.offsets("Quest::Data"), [0x178, 0x30]);
        assert_eq!(
            map.offsets("Quest::CurrentInformation"),
            [0x178, 0x38, 0x18]
        );
        assert_eq!(map.offsets("Quest::IsRetrying"), [0x178, 0xD5]);
    }
}
