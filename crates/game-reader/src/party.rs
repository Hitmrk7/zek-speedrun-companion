//! Dégâts du groupe, pour le DPS meter : joueurs et chasseurs de soutien.
//!
//! L'utilisateur a autorisé cette lecture le 28 décembre 2026, pour l'affichage seulement. Rien sur
//! les autres ne doit être enregistré : ces types ne sont volontairement pas `Serialize`, et ne font
//! pas partie de `Observation`. Seule exception, demandée le 29 décembre 2026 : ses propres dégâts,
//! lus à part par `read_own_damage` et gardés avec la run.
//!
//! La disposition des données et les calculs viennent de HunterPie (Apache-2.0, voir
//! `THIRD_PARTY.md`).

use std::collections::HashSet;

use crate::crypto::HealthKeys;
use crate::monster::read_stable_block;
use crate::{AddressMap, Memory, Monster, ReadError, Weapon};

#[derive(Debug, Clone, PartialEq)]
pub enum MemberName {
    Player(String),
    /// Chasseur de soutien contrôlé par le jeu : son numéro.
    Support(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartyMember {
    /// Reconnaît le même membre d'une lecture à l'autre.
    pub key: u64,
    pub name: MemberName,
    pub is_self: bool,
    /// Place dans le groupe. `None` pour un chasseur de soutien.
    pub slot: Option<i32>,
    pub weapon: Option<Weapon>,
    pub rank: Option<i32>,
    pub damage: f32,
    pub attack: Option<f32>,
    pub element: Option<f32>,
    pub affinity: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Party {
    pub members: Vec<PartyMember>,
    /// Zone de chasse. `None` dans un camp, un village ou un chargement.
    pub stage: Option<i32>,
    /// Morts de la quête et maximum.
    pub deaths: Option<(i64, i64)>,
}

const PLAYER_BASE: u64 = 0x10;
const PLAYER_STATE: u64 = 0x4C;
const READY: i32 = 6;

const CONTEXT_NAME: u64 = 0x38;
const CONTEXT_NETWORK: u64 = 0x40;
const NETWORK_QUEST_INDEX: u64 = 0x28;
const TEXT_LENGTH: u64 = 0x10;
const TEXT: u64 = 0x14;
const MAX_NAME: i32 = 64;

const STAGE_ID: u64 = 0x88;
const STAGE_IS_SAFE: u64 = 0xC5;
/// Lieux sans chasse que le jeu ne marque pas comme sûrs.
const SAFE_STAGES: [i32; 2] = [12, 14];
const LOADING: i32 = 6;

const LIST_ITEMS: u64 = 0x10;
const LIST_LENGTH: u64 = 0x18;
const ARRAY_LENGTH: u64 = 0x1C;
const ARRAY_ITEMS: u64 = 0x20;
const MAX_PLAYERS: i32 = 4;

const PARTY_INDEX_SIZE: u64 = 0x18;
const PARTY_INDEX: u64 = 0x10;

const WEAPON_CODE: u64 = 0xC8;
const ATTACK: u64 = 0x18;
const ELEMENT: u64 = 0x40;
const AFFINITY: u64 = 0x20;

const NPC_CREATION: u64 = 0x10;
const NPC_CONTEXT: u64 = 0x28;
const NPC_KIND: u64 = 0x38;
const NPC_STATE: u64 = 0x44;
const NPC_WEAPON: u64 = 0x24;
const NPC_NUMBER: u64 = 0x28;
const HANDLER: i32 = 3;
const IN_PARTY: i32 = 2;
const MAX_NPCS: i32 = 10;

const REMOTE_DAMAGE_SIZE: u64 = 0x78;
const TARGET_DAMAGE: u64 = 0x10;
const TARGET_KEY: u64 = 0x18;
/// La liste des dégâts s'allonge sans fin : seuls les derniers comptent.
const MAX_HISTORY: i32 = 100;

const MAX_DEATHS: u64 = 0xB8;

/// Ce qu'il faut retenir d'une lecture à l'autre.
#[derive(Default)]
pub struct PartyReader {
    /// Joueurs déjà vus prêts : un court changement d'état ne les fait pas disparaître.
    known: Vec<u64>,
    /// Hors quête, les dégâts comptent sur tous les monstres vus.
    monsters: HashSet<i32>,
}

struct Game<'a, M> {
    memory: &'a M,
    base: u64,
    map: &'a AddressMap,
    keys: Option<HealthKeys>,
}

impl PartyReader {
    /// `targets` : clés des monstres de la quête, seulement pendant une quête.
    pub fn read(
        &mut self,
        memory: &impl Memory,
        base: u64,
        map: &AddressMap,
        targets: Option<&[i32]>,
        monsters: &[Monster],
    ) -> Result<Party, ReadError> {
        let game = Game {
            memory,
            base,
            map,
            keys: HealthKeys::read(memory, base, map).ok(),
        };
        if targets.is_some() {
            self.monsters.clear();
        } else {
            self.monsters
                .extend(monsters.iter().filter_map(|monster| monster.target_key));
        }
        let stage = game.stage().ok().flatten();
        // Ni en quête ni en zone de chasse : rien à montrer, donc rien à lire.
        if targets.is_none() && stage.is_none() {
            return Ok(Party::default());
        }
        let seen = &self.monsters;
        let counts = |key: i32| targets.map_or(seen.contains(&key), |keys| keys.contains(&key));
        let mut members = game.players(&mut self.known, &counts)?;
        members.extend(game.support_hunters(&counts).unwrap_or_default());
        Ok(Party {
            members,
            stage,
            deaths: targets.and_then(|_| game.deaths().ok().flatten()),
        })
    }
}

/// Dégâts du joueur local pendant une quête. Ne lit rien sur les autres joueurs.
pub fn read_own_damage(
    memory: &impl Memory,
    base: u64,
    map: &AddressMap,
    targets: &[i32],
) -> Result<f32, ReadError> {
    let game = Game {
        memory,
        base,
        map,
        keys: None,
    };
    let own = game.pointer("Game::PlayerManager", "Player::Local")?;
    Ok(game.damage(own, None, &|key| targets.contains(&key)))
}

impl<M: Memory> Game<'_, M> {
    /// Adresse d'une valeur rangée sous l'un des gestionnaires du jeu.
    fn at(&self, manager: &str, offsets: &str) -> Result<u64, ReadError> {
        self.memory.follow(
            self.base + self.map.address(manager),
            self.map.offsets(offsets),
        )
    }

    fn pointer(&self, manager: &str, offsets: &str) -> Result<u64, ReadError> {
        self.memory.read_pointer(self.at(manager, offsets)?)
    }

    fn below(&self, address: u64, offsets: &str) -> Result<u64, ReadError> {
        self.memory
            .follow_pointers(address, self.map.offsets(offsets))
    }

    fn stage(&self) -> Result<Option<i32>, ReadError> {
        let player = self.pointer("Game::PlayerManager", "Player::Local")?;
        let stage = self.below(player, "Player::Stage")?;
        let id = self.memory.read_i32(stage + STAGE_ID)?;
        let mut is_safe = [0];
        self.memory.read(stage + STAGE_IS_SAFE, &mut is_safe)?;
        let paused = self
            .memory
            .read_i32(self.at("Game::PauseManager", "Game::PauseState")?)?;
        let hunting =
            id >= 0 && is_safe == [0] && !SAFE_STAGES.contains(&id) && paused & LOADING == 0;
        Ok(hunting.then_some(id))
    }

    fn deaths(&self) -> Result<Option<(i64, i64)>, ReadError> {
        let information = self.pointer("Game::QuestManager", "Quest::CurrentInformation")?;
        let max = self.divided(information + MAX_DEATHS)?;
        let deaths = self.divided(self.at("Game::QuestManager", "Quest::DieCount")?)?;
        Ok(((1..100).contains(&max) && (0..100).contains(&deaths)).then_some((deaths, max)))
    }

    /// Nombre caché par le jeu sous la forme d'une division.
    fn divided(&self, address: u64) -> Result<i64, ReadError> {
        let mut bytes = [0; 16];
        self.memory.read(address, &mut bytes)?;
        let [value, divisor] =
            [0, 8].map(|at| i64::from_le_bytes(std::array::from_fn(|index| bytes[at + index])));
        Ok(value.checked_div(divisor).unwrap_or(0))
    }

    fn players(
        &self,
        known: &mut Vec<u64>,
        counts: &impl Fn(i32) -> bool,
    ) -> Result<Vec<PartyMember>, ReadError> {
        let memory = self.memory;
        let own = self.pointer("Game::PlayerManager", "Player::Local")?;
        let party = self.pointer("Game::PlayerManager", "Player::Party")?;
        let numbers = memory.read_pointer(party + LIST_ITEMS)?;
        let indexes = self.pointer("Game::PlayerManager", "Player::Quest::PlayerIndexes")?;
        // Seul, la liste peut être vide.
        let count = memory.read_i32(party + LIST_LENGTH)?.max(1);
        if count > MAX_PLAYERS
            || memory.read_i32(numbers + ARRAY_LENGTH)? != MAX_PLAYERS
            || memory.read_i32(indexes + ARRAY_LENGTH)? < MAX_PLAYERS
        {
            return Err(ReadError::Unreadable);
        }
        let list = self.at("Game::PlayerManager", "Player::List")?;
        let mut ready = Vec::new();
        let mut members = Vec::new();
        for index in 0..count as u64 {
            // Un joueur illisible (qui arrive ou qui part) est ignoré.
            let member = memory
                .read_i32(numbers + ARRAY_ITEMS + index * 4)
                .and_then(|number| {
                    let number = u64::try_from(number).map_err(|_| ReadError::Unreadable)?;
                    let entry = memory.read_pointer(list + number * 8)?;
                    let player = memory.read_pointer(entry + PLAYER_BASE)?;
                    if memory.read_i32(entry + PLAYER_STATE)? != READY && !known.contains(&player) {
                        return Err(ReadError::Unreadable);
                    }
                    ready.push(player);
                    self.player(player, player == own, indexes, counts)
                });
            members.extend(member);
        }
        *known = ready;
        Ok(members)
    }

    fn player(
        &self,
        player: u64,
        is_self: bool,
        indexes: u64,
        counts: &impl Fn(i32) -> bool,
    ) -> Result<PartyMember, ReadError> {
        let memory = self.memory;
        let context = self.below(player, "Player::Context")?;
        let network = memory.read_pointer(context + CONTEXT_NETWORK)?;
        let quest_index = memory.read_i32(network + NETWORK_QUEST_INDEX)?;
        if !(0..MAX_PLAYERS).contains(&quest_index) {
            return Err(ReadError::Unreadable);
        }
        let slot = memory.read_i32(
            indexes + ARRAY_ITEMS + quest_index as u64 * PARTY_INDEX_SIZE + PARTY_INDEX,
        )?;
        let name = self.text(memory.read_pointer(context + CONTEXT_NAME)?)?;
        if name.is_empty() || !(0..MAX_PLAYERS).contains(&slot) {
            return Err(ReadError::Unreadable);
        }
        let place = slot as u64;
        let damage = self.damage(player, (!is_self).then_some(place), counts);
        let rank = if is_self {
            self.at("Game::SaveManager", "Save::Player::HunterRank")
        } else {
            self.at("Game::NetworkManager", "Network::Party")
                .and_then(|list| {
                    let offsets = self.map.offsets("Network::Party::Member::HunterRank");
                    memory.follow(list + place * 8, offsets)
                })
        };
        let mut weapon = [u8::MAX];
        let _ = self
            .below(player, "Player::Gear")
            .and_then(|gear| memory.read(gear + WEAPON_CODE, &mut weapon));
        let status = |name, offset| {
            let block = read_stable_block(memory, self.below(player, name).ok()? + offset).ok()?;
            let value = self.keys.as_ref()?.decrypt(block)?;
            (value.is_finite() && value.abs() < 1e6).then_some(value)
        };
        Ok(PartyMember {
            key: player,
            name: MemberName::Player(name),
            is_self,
            slot: Some(slot),
            weapon: Weapon::from_code(weapon[0]),
            rank: rank
                .and_then(|address| memory.read_i32(address))
                .ok()
                .filter(|rank| (1..10_000).contains(rank)),
            damage,
            attack: status("Player::Status::Damage", ATTACK),
            // Le jeu affiche dix fois la valeur gardée en mémoire.
            element: status("Player::Status::Damage", ELEMENT).map(|value| value * 10.0),
            affinity: status("Player::Status::Affinity", AFFINITY),
        })
    }

    /// `place` : celle d'un autre joueur, `None` pour le joueur local.
    fn damage(&self, player: u64, place: Option<u64>, counts: &impl Fn(i32) -> bool) -> f32 {
        let synced = match place {
            None => self.at("Game::QuestManager", "Quest::LocalPlayer::Damage"),
            Some(place) => self
                .at("Game::QuestManager", "Quest::RemotePlayer::Damage")
                .map(|address| address + place * REMOTE_DAMAGE_SIZE),
        };
        match synced.and_then(|address| self.memory.read_f32(address)) {
            Ok(damage) if damage.is_finite() && damage > 0.0 => damage,
            _ => self
                .below(player, "Player::DamageHistory")
                .and_then(|history| self.history(history, counts))
                .unwrap_or(0.0),
        }
    }

    fn text(&self, address: u64) -> Result<String, ReadError> {
        let length = self
            .memory
            .read_i32(address + TEXT_LENGTH)?
            .clamp(0, MAX_NAME);
        let mut bytes = vec![0; length as usize * 2];
        self.memory.read(address + TEXT, &mut bytes)?;
        let units: Vec<_> = bytes
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .take_while(|unit| *unit != 0)
            .collect();
        Ok(String::from_utf16_lossy(&units))
    }

    /// Une ligne par monstre touché : on garde ceux qui comptent.
    fn history(&self, list: u64, counts: &impl Fn(i32) -> bool) -> Result<f32, ReadError> {
        let memory = self.memory;
        let length = memory.read_i32(list + LIST_LENGTH)?;
        if length <= 0 {
            return Ok(0.0);
        }
        let items = memory.read_pointer(list + LIST_ITEMS)? + ARRAY_ITEMS;
        let mut total = 0.0;
        for index in (length - MAX_HISTORY).max(0)..length {
            let Ok(entry) = memory.read_pointer(items + index as u64 * 8) else {
                continue;
            };
            if counts(memory.read_i32(entry + TARGET_KEY)?) {
                let damage = memory.read_f32(entry + TARGET_DAMAGE)?;
                if damage.is_finite() && damage > 0.0 {
                    total += damage;
                }
            }
        }
        Ok(total)
    }

    fn support_hunters(
        &self,
        counts: &impl Fn(i32) -> bool,
    ) -> Result<Vec<PartyMember>, ReadError> {
        let array = self.pointer("Game::NpcManager", "Npcs::Party")?;
        let count = self
            .memory
            .read_i32(array + ARRAY_LENGTH)?
            .clamp(0, MAX_NPCS);
        Ok((0..count as u64)
            .filter_map(|index| {
                self.support_hunter(array + ARRAY_ITEMS + index * 8, counts)
                    .ok()
                    .flatten()
            })
            .collect())
    }

    fn support_hunter(
        &self,
        item: u64,
        counts: &impl Fn(i32) -> bool,
    ) -> Result<Option<PartyMember>, ReadError> {
        let memory = self.memory;
        let npc = memory.read_pointer(item)?;
        if memory.read_i32(npc + NPC_STATE)? != IN_PARTY
            || memory.read_i32(npc + NPC_KIND)? == HANDLER
        {
            return Ok(None);
        }
        let creation = memory.read_pointer(npc + NPC_CREATION)?;
        let number = memory.read_i32(creation + NPC_NUMBER)?;
        let mut code = [0];
        memory.read(creation + NPC_WEAPON, &mut code)?;
        let weapon = Weapon::from_code(code[0]);
        if number < 0 || weapon.is_none() {
            return Ok(None);
        }
        let context = memory.read_pointer(npc + NPC_CONTEXT)?;
        Ok(Some(PartyMember {
            key: context,
            name: MemberName::Support(number),
            is_self: false,
            slot: None,
            weapon,
            rank: None,
            damage: self
                .below(context, "Npc::DamageHistory")
                .and_then(|history| self.history(history, counts))
                .unwrap_or(0.0),
            attack: None,
            element: None,
            affinity: None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::tests::{KEY, ROUND, encrypt};
    use crate::memory::fake::FakeMemory;

    const BASE: u64 = 0x1_4000_0000;

    /// Mémoire simulée qui invente les pointeurs intermédiaires.
    struct Fake {
        memory: FakeMemory,
        map: AddressMap,
        next: u64,
    }

    impl Fake {
        fn new() -> Self {
            let map = AddressMap::for_version("1.43.0.0").unwrap();
            let mut memory = FakeMemory::default();
            memory.put(BASE + map.address("Encryption::Key"), &KEY);
            memory.put(BASE + map.address("Encryption::Round"), &ROUND);
            Self {
                memory,
                map,
                next: 0x100_0000,
            }
        }

        fn space(&mut self) -> u64 {
            self.next += 0x1_0000;
            self.next
        }

        /// Suit un pointeur, ou le crée s'il n'existe pas encore.
        fn step(&mut self, at: u64) -> u64 {
            self.memory.read_pointer(at).unwrap_or_else(|_| {
                let to = self.space();
                self.pointer(at, to);
                to
            })
        }

        fn pointer(&mut self, at: u64, to: u64) {
            self.memory.put(at, &to.to_le_bytes());
        }

        fn int(&mut self, at: u64, value: i32) {
            self.memory.put(at, &value.to_le_bytes());
        }

        fn float(&mut self, at: u64, value: f32) {
            self.memory.put(at, &value.to_le_bytes());
        }

        fn at(&mut self, manager: &str, offsets: &str) -> u64 {
            let start = BASE + self.map.address(manager);
            let offsets = self.map.offsets(offsets).to_vec();
            offsets
                .into_iter()
                .fold(start, |at, offset| self.step(at) + offset)
        }

        fn below(&mut self, address: u64, offsets: &str) -> u64 {
            let offsets = self.map.offsets(offsets).to_vec();
            offsets
                .into_iter()
                .fold(address, |at, offset| self.step(at + offset))
        }

        fn array(&mut self, at: u64, items: &[u64]) {
            self.int(at + ARRAY_LENGTH, items.len() as i32);
            for (index, item) in (0..).zip(items) {
                self.pointer(at + ARRAY_ITEMS + index * 8, *item);
            }
        }

        fn history(&mut self, list: u64, damages: &[(i32, f32)]) {
            let items: Vec<_> = damages.iter().map(|_| self.space()).collect();
            for (item, (key, damage)) in items.iter().zip(damages) {
                self.float(item + TARGET_DAMAGE, *damage);
                self.int(item + TARGET_KEY, *key);
            }
            let array = self.step(list + LIST_ITEMS);
            self.array(array, &items);
            self.int(list + LIST_LENGTH, items.len() as i32);
        }

        fn encrypted(&mut self, pointer: u64, value: f32) {
            let block = self.step(pointer);
            self.memory.put(block + 0x10, &encrypt(value));
        }

        /// `number` : place dans la liste des joueurs du jeu. 0 est toujours le joueur local.
        fn player(&mut self, number: u64, quest_index: i32, slot: i32, name: &str) -> u64 {
            let list = self.at("Game::PlayerManager", "Player::List");
            let entry = self.step(list + number * 8);
            self.int(entry + PLAYER_STATE, READY);
            let player = self.step(entry + PLAYER_BASE);
            let context = self.below(player, "Player::Context");
            let network = self.step(context + CONTEXT_NETWORK);
            self.int(network + NETWORK_QUEST_INDEX, quest_index);
            let text = self.step(context + CONTEXT_NAME);
            let units: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            self.int(text + TEXT_LENGTH, units.len() as i32 / 2);
            self.memory.put(text + TEXT, &units);
            let gear = self.below(player, "Player::Gear");
            self.memory.put(gear + WEAPON_CODE, &[11]);
            let damage = self.below(player, "Player::Status::Damage");
            self.encrypted(damage + ATTACK, 230.0);
            self.encrypted(damage + ELEMENT, 40.0);
            let affinity = self.below(player, "Player::Status::Affinity");
            self.encrypted(affinity + AFFINITY, -15.0);
            let indexes = self.at("Game::PlayerManager", "Player::Quest::PlayerIndexes");
            let indexes = self.step(indexes);
            self.int(indexes + ARRAY_LENGTH, 4);
            let index = indexes + ARRAY_ITEMS + quest_index as u64 * PARTY_INDEX_SIZE;
            self.int(index + PARTY_INDEX, slot);
            player
        }

        fn stage(&mut self, id: i32, is_safe: bool, pause: i32) {
            let player = self.at("Game::PlayerManager", "Player::Local");
            let player = self.step(player);
            let stage = self.below(player, "Player::Stage");
            self.int(stage + STAGE_ID, id);
            self.memory.put(stage + STAGE_IS_SAFE, &[u8::from(is_safe)]);
            let paused = self.at("Game::PauseManager", "Game::PauseState");
            self.int(paused, pause);
        }

        fn read(&self, reader: &mut PartyReader, targets: Option<&[i32]>) -> Party {
            reader
                .read(&self.memory, BASE, &self.map, targets, &[])
                .unwrap()
        }
    }

    /// Moi, un autre joueur et un chasseur de soutien, dans la zone 3.
    fn hunt() -> (Fake, u64, u64) {
        let mut fake = Fake::new();
        let me = fake.player(0, 1, 2, "Zek");
        let other = fake.player(5, 0, 0, "Élan 狩");
        fake.stage(3, false, 0);

        let party = fake.at("Game::PlayerManager", "Player::Party");
        let party = fake.step(party);
        fake.int(party + LIST_LENGTH, 2);
        let numbers = fake.step(party + LIST_ITEMS);
        fake.int(numbers + ARRAY_LENGTH, 4);
        fake.int(numbers + ARRAY_ITEMS, 0);
        fake.int(numbers + ARRAY_ITEMS + 4, 5);

        let rank = fake.at("Game::SaveManager", "Save::Player::HunterRank");
        fake.int(rank, 95);
        let list = fake.at("Game::NetworkManager", "Network::Party");
        let offsets = fake
            .map
            .offsets("Network::Party::Member::HunterRank")
            .to_vec();
        let rank = offsets
            .into_iter()
            .fold(list, |at, offset| fake.step(at) + offset);
        fake.int(rank, 212);

        let array = fake.at("Game::NpcManager", "Npcs::Party");
        let array = fake.step(array);
        let (npc, handler) = (fake.space(), fake.space());
        fake.array(array, &[npc, handler]);
        for (npc, kind) in [(npc, 1), (handler, HANDLER)] {
            fake.int(npc + NPC_STATE, IN_PARTY);
            fake.int(npc + NPC_KIND, kind);
        }
        let creation = fake.step(npc + NPC_CREATION);
        fake.int(creation + NPC_NUMBER, 9);
        fake.memory.put(creation + NPC_WEAPON, &[6]);
        let context = fake.step(npc + NPC_CONTEXT);
        let history = fake.below(context, "Npc::DamageHistory");
        fake.history(history, &[(7, 50.0), (8, 1_000.0)]);
        (fake, me, other)
    }

    #[test]
    fn reads_players_and_support_hunters() {
        let (mut fake, me, other) = hunt();
        let history = fake.below(me, "Player::DamageHistory");
        fake.history(history, &[(7, 1_200.0), (8, 9_000.0), (7, 300.0)]);
        let remote = fake.at("Game::QuestManager", "Quest::RemotePlayer::Damage");
        fake.float(remote, 640.5);

        let party = fake.read(&mut PartyReader::default(), Some(&[7]));
        assert_eq!(party.stage, Some(3));
        let [first, second, third] = &party.members[..] else {
            panic!("trois membres attendus : {:?}", party.members);
        };
        assert_eq!(
            *first,
            PartyMember {
                key: me,
                name: MemberName::Player("Zek".to_owned()),
                is_self: true,
                slot: Some(2),
                weapon: Some(Weapon::Bow),
                rank: Some(95),
                damage: 1_500.0,
                attack: Some(230.0),
                element: Some(400.0),
                affinity: Some(-15.0),
            }
        );
        assert_eq!(second.name, MemberName::Player("Élan 狩".to_owned()));
        assert_eq!((second.key, second.is_self), (other, false));
        assert_eq!((second.slot, second.rank), (Some(0), Some(212)));
        assert_eq!(second.damage, 640.5);
        assert_eq!(third.name, MemberName::Support(9));
        assert_eq!((third.weapon, third.slot), (Some(Weapon::Lance), None));
        assert_eq!((third.damage, third.attack), (50.0, None));
    }

    #[test]
    fn the_damage_shared_by_the_quest_comes_first() {
        let (mut fake, me, _) = hunt();
        let history = fake.below(me, "Player::DamageHistory");
        fake.history(history, &[(7, 1_200.0)]);
        let synced = fake.at("Game::QuestManager", "Quest::LocalPlayer::Damage");
        fake.float(synced, 1_350.0);
        let mut reader = PartyReader::default();
        assert_eq!(
            fake.read(&mut reader, Some(&[7])).members[0].damage,
            1_350.0
        );
        let own = |fake: &Fake| read_own_damage(&fake.memory, BASE, &fake.map, &[7]).unwrap();
        assert_eq!(own(&fake), 1_350.0);
        fake.float(synced, 0.0);
        assert_eq!(own(&fake), 1_200.0);
        assert_eq!(
            fake.read(&mut reader, Some(&[7])).members[0].damage,
            1_200.0
        );
    }

    #[test]
    fn nothing_is_read_outside_a_quest_and_a_hunting_zone() {
        let (mut fake, ..) = hunt();
        let mut reader = PartyReader::default();
        assert_eq!(fake.read(&mut reader, None).members.len(), 3);
        for (id, is_safe, pause) in [(3, true, 0), (12, false, 0), (-1, false, 0), (3, false, 2)] {
            fake.stage(id, is_safe, pause);
            assert_eq!(fake.read(&mut reader, None), Party::default());
        }
        // Pendant une quête, le camp ne cache pas le DPS meter.
        fake.stage(3, true, 0);
        let party = fake.read(&mut reader, Some(&[7]));
        assert_eq!((party.members.len(), party.stage), (3, None));
    }

    #[test]
    fn a_player_who_is_not_ready_is_ignored_unless_already_known() {
        let (mut fake, ..) = hunt();
        let list = fake.at("Game::PlayerManager", "Player::List");
        let entry = fake.step(list + 5 * 8);
        let count = |reader: &mut PartyReader, fake: &Fake| fake.read(reader, None).members.len();
        let mut reader = PartyReader::default();
        assert_eq!(count(&mut reader, &fake), 3);
        fake.int(entry + PLAYER_STATE, 2);
        assert_eq!(count(&mut reader, &fake), 3);
        assert_eq!(count(&mut PartyReader::default(), &fake), 2);
    }

    #[test]
    fn reads_the_death_count() {
        let (mut fake, ..) = hunt();
        let mut reader = PartyReader::default();
        assert_eq!(fake.read(&mut reader, Some(&[7])).deaths, None);
        let information = fake.at("Game::QuestManager", "Quest::CurrentInformation");
        let information = fake.step(information);
        let deaths = fake.at("Game::QuestManager", "Quest::DieCount");
        for (at, value) in [(information + MAX_DEATHS, 3_i64), (deaths, 1)] {
            fake.memory.put(at, &(value * 977).to_le_bytes());
            fake.memory.put(at + 8, &977_i64.to_le_bytes());
        }
        assert_eq!(fake.read(&mut reader, Some(&[7])).deaths, Some((1, 3)));
        // Un diviseur nul ne doit pas arrêter le programme.
        fake.memory.put(information + MAX_DEATHS + 8, &[0; 8]);
        assert_eq!(fake.read(&mut reader, Some(&[7])).deaths, None);
    }
}
