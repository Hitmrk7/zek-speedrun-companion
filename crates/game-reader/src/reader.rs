//! Lecture complète du jeu à un instant donné.

use std::time::{Duration, Instant};

use crate::crypto::HealthKeys;
use crate::{
    AddressMap, Equipment, GameProcess, Monster, MonsterDetails, Observation, Party, PartyReader,
    QuestState, ReadError, read_details, read_equipment, read_monsters, read_own_damage,
    read_player_count, read_quest, read_quest_targets, read_target, read_weapon,
};

/// L'équipement change rarement : inutile de le relire à chaque fois.
const EQUIPMENT_EVERY: Duration = Duration::from_secs(1);
const DAMAGE_EVERY: Duration = Duration::from_millis(100);

pub struct GameReader<'a> {
    game: &'a GameProcess,
    map: AddressMap,
    equipment: Option<Equipment>,
    equipment_read_at: Option<Instant>,
    damage_read_at: Option<Instant>,
    party: PartyReader,
}

impl<'a> GameReader<'a> {
    /// `None` si la version exacte du jeu n'est pas prise en charge.
    pub fn new(game: &'a GameProcess) -> Option<Self> {
        Some(Self {
            map: AddressMap::for_version(&game.version)?,
            game,
            equipment: None,
            equipment_read_at: None,
            damage_read_at: None,
            party: PartyReader::default(),
        })
    }

    /// Le second résultat dit pourquoi la liste des monstres est vide, si elle est illisible.
    pub fn observe(&mut self) -> (Observation, Option<ReadError>) {
        let (game, base, map) = (self.game, self.game.base, &self.map);
        let quest = read_quest(game, base, map);
        let monsters = read_monsters(game, base, map);
        let monster_error = monsters.as_ref().err().copied();
        if self
            .equipment_read_at
            .is_none_or(|last| last.elapsed() >= EQUIPMENT_EVERY)
        {
            self.equipment_read_at = Some(Instant::now());
            self.equipment = read_equipment(game, base, map).ok().flatten();
        }
        let targets = read_quest_targets(game, base, map).unwrap_or_default();
        let damage = if quest.state == QuestState::InQuest
            && self
                .damage_read_at
                .is_none_or(|last| last.elapsed() >= DAMAGE_EVERY)
        {
            self.damage_read_at = Some(Instant::now());
            read_own_damage(game, base, map, &targets).ok()
        } else {
            None
        };
        let seen = Observation {
            quest,
            targets,
            monsters: monsters.unwrap_or_default(),
            weapon: read_weapon(game, base, map).ok().flatten(),
            players: read_player_count(game, base, map).ok().flatten(),
            equipment: self.equipment.clone(),
            damage,
        };
        (seen, monster_error)
    }

    /// Dégâts du groupe. À n'appeler que si le DPS meter est affiché : cette lecture concerne aussi
    /// les autres joueurs.
    pub fn party(&mut self, seen: &Observation) -> Result<Party, ReadError> {
        let in_quest = seen.quest.state == QuestState::InQuest;
        let targets = in_quest.then_some(&seen.targets[..]);
        self.party.read(
            self.game,
            self.game.base,
            &self.map,
            targets,
            &seen.monsters,
        )
    }

    /// Ce que la barre de vie montre en plus, dans le même ordre que `monsters`.
    pub fn details(&self, monsters: &[Monster]) -> Vec<MonsterDetails> {
        let target = read_target(self.game, self.game.base, &self.map);
        let keys = HealthKeys::read(self.game, self.game.base, &self.map).ok();
        monsters
            .iter()
            .map(|monster| {
                read_details(self.game, monster.address, &self.map, target, keys.as_ref())
            })
            .collect()
    }
}
