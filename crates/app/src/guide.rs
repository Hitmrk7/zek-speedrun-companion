//! Les hitzones et les objets du monstre combattu, tirés de la base : rien de plus n'est lu dans le
//! jeu que le monstre verrouillé, l'arme et les étoiles de la quête.

use game_data::{Database, Drop, Hitzone};
use game_reader::{Monster, MonsterDetails, MonsterStatus, Observation, Weapon};
use serde::Serialize;

/// Les quêtes de 4 étoiles et plus sont de rang supérieur.
const HIGH_RANK: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Raw {
    Slash,
    Blunt,
    Pierce,
}

impl Raw {
    /// Les dégâts habituels de l'arme. La lance tranche aussi, et les munitions varient.
    fn of(weapon: Option<Weapon>) -> Self {
        match weapon {
            Some(Weapon::Hammer | Weapon::HuntingHorn) => Self::Blunt,
            Some(Weapon::Bow | Weapon::LightBowgun | Weapon::HeavyBowgun) => Self::Pierce,
            _ => Self::Slash,
        }
    }

    fn share(self, zone: &Hitzone) -> u8 {
        match self {
            Self::Slash => zone.slash,
            Self::Blunt => zone.blunt,
            Self::Pierce => zone.pierce,
        }
    }
}

/// Tout ce qui change l'affichage. Le reste vient de la base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Shown {
    address: u64,
    id: i32,
    role_id: i32,
    legendary_id: i32,
    raw: Raw,
    high_rank: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HitzonesView {
    pub name: String,
    pub icon: String,
    /// La colonne qui sert au classement : celle de l'arme en main.
    pub raw: Raw,
    /// De la partie la plus fragile à la plus résistante.
    pub zones: Vec<Hitzone>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DropsView {
    pub name: String,
    pub icon: String,
    pub rank: &'static str,
    /// Les plus rares d'abord.
    pub drops: Vec<Drop>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub hitzones: HitzonesView,
    pub drops: DropsView,
}

/// Retient le monstre montré.
#[derive(Default)]
pub struct GuideTracker {
    shown: Option<Shown>,
    /// La dernière arme lue : elle est parfois illisible un court instant.
    weapon: Option<Weapon>,
}

/// Ce qu'il faut faire des deux éléments à l'écran.
#[derive(Debug, PartialEq)]
pub enum Change {
    Same,
    Hide,
    Show(Box<Guide>),
}

impl GuideTracker {
    /// `details` suit l'ordre des monstres de `seen`.
    pub fn update(
        &mut self,
        database: &Database,
        seen: &Observation,
        details: &[MonsterDetails],
    ) -> Change {
        self.weapon = seen.weapon.or(self.weapon);
        let next = self.pick(database, seen, details).map(|monster| Shown {
            address: monster.address,
            id: monster.id,
            role_id: monster.role_id,
            legendary_id: monster.legendary_id,
            raw: Raw::of(self.weapon),
            // Un monstre alpha ou tempéré n'existe qu'en rang supérieur. Sans quête, c'est supposé.
            high_rank: monster.legendary_id != 0
                || seen.quest.level.is_none_or(|level| level >= HIGH_RANK),
        });
        if next == self.shown {
            return Change::Same;
        }
        self.shown = next;
        match next.and_then(|shown| guide(database, shown)) {
            Some(guide) => Change::Show(Box::new(guide)),
            None => Change::Hide,
        }
    }

    /// Le monstre verrouillé. Sinon celui déjà montré, puis une cible de la quête.
    fn pick<'a>(
        &self,
        database: &Database,
        seen: &'a Observation,
        details: &[MonsterDetails],
    ) -> Option<&'a Monster> {
        let alive = |monster: &&Monster| {
            let down = Some(MonsterStatus::Dead) == monster.status
                || Some(MonsterStatus::Captured) == monster.status;
            !down && database.monster_guide(monster.id).is_some()
        };
        let monsters = || seen.monsters.iter().filter(alive);
        let locked = seen.monsters.iter().zip(details);
        locked
            .filter(|(monster, details)| details.targeted && alive(monster))
            .map(|(monster, _)| monster)
            .next_back()
            .or_else(|| {
                let shown = self.shown?;
                monsters().find(|it| (it.address, it.id) == (shown.address, shown.id))
            })
            .or_else(|| {
                monsters().find(|it| it.target_key.is_some_and(|key| seen.targets.contains(&key)))
            })
    }
}

fn guide(database: &Database, shown: Shown) -> Option<Guide> {
    let known = database.monster_guide(shown.id)?;
    let name = database
        .monster(shown.id, shown.role_id, shown.legendary_id)?
        .to_owned();
    let icon = format!("monster-{}", shown.id);

    let mut zones = known.hitzones.clone();
    // Les dégâts bruts d'abord, puis le meilleur élément, puis les deux autres dégâts bruts.
    zones.sort_by_key(|zone| {
        let element = zone.elements().into_iter().max();
        let others = u16::from(zone.slash) + u16::from(zone.blunt) + u16::from(zone.pierce);
        std::cmp::Reverse((shown.raw.share(zone), element, others))
    });

    let (mut drops, rank) = known.drops(shown.high_rank);
    if shown.legendary_id == 0 {
        for drop in &mut drops {
            drop.tempered_wound = None;
        }
        drops.retain(Drop::has_source);
    }
    drops.sort_by_key(Drop::best_rate);
    Some(Guide {
        hitzones: HitzonesView {
            name: name.clone(),
            icon: icon.clone(),
            raw: shown.raw,
            zones,
        },
        drops: DropsView {
            name,
            icon,
            rank,
            drops,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_reader::{QuestSnapshot, QuestState};

    fn monster(address: u64, id: i32, legendary_id: i32) -> Monster {
        Monster {
            address,
            id,
            role_id: 0,
            legendary_id,
            target_key: Some(id),
            status: Some(MonsterStatus::Alive),
            health: None,
        }
    }

    fn seen(monsters: Vec<Monster>, level: Option<u8>, weapon: Option<Weapon>) -> Observation {
        Observation {
            quest: QuestSnapshot {
                state: QuestState::InQuest,
                quest_id: None,
                elapsed_ms: None,
                origin: None,
                level,
                strength: None,
                raw_codes: None,
            },
            targets: vec![26],
            monsters,
            weapon,
            players: None,
            equipment: None,
            damage: None,
        }
    }

    fn details(targeted: bool) -> MonsterDetails {
        MonsterDetails {
            targeted,
            ..MonsterDetails::default()
        }
    }

    fn shown(change: Change) -> Guide {
        match change {
            Change::Show(guide) => *guide,
            other => panic!("rien de nouveau : {other:?}"),
        }
    }

    #[test]
    fn the_guide_follows_the_locked_monster_then_the_quest_target() {
        let database = Database::load().unwrap();
        let mut tracker = GuideTracker::default();
        let both = || vec![monster(1, 5, 0), monster(2, 26, 0)];
        let hunt = seen(both(), Some(5), None);
        let none = [details(false), details(false)];
        let first = shown(tracker.update(&database, &hunt, &none));
        assert_eq!(first.hitzones.name, "Ajarakan");
        assert_eq!(tracker.update(&database, &hunt, &none), Change::Same);
        let other = [details(true), details(false)];
        let locked = shown(tracker.update(&database, &hunt, &other));
        assert_eq!(locked.drops.name, "Gypceros");
        // Le verrouillage lâché un instant ne change rien, la mort oui.
        assert_eq!(tracker.update(&database, &hunt, &none), Change::Same);
        let mut dead = both();
        dead[0].status = Some(MonsterStatus::Dead);
        let after = tracker.update(&database, &seen(dead, Some(5), None), &none);
        assert_eq!(shown(after).hitzones.name, "Ajarakan");
        let nobody = seen(vec![], Some(5), None);
        assert_eq!(tracker.update(&database, &nobody, &[]), Change::Hide);
        assert_eq!(tracker.update(&database, &nobody, &[]), Change::Same);
        // Un monstre qui passe, hors quête et sans verrouillage, n'intéresse personne.
        let stray = seen(vec![monster(1, 5, 0)], None, None);
        assert_eq!(
            tracker.update(&database, &stray, &[details(false)]),
            Change::Same
        );
    }

    #[test]
    fn zones_go_from_the_weakest_to_the_toughest_for_the_weapon() {
        let database = Database::load().unwrap();
        let show = |weapon| {
            let hunt = seen(vec![monster(1, 26, 0)], Some(5), Some(weapon));
            shown(GuideTracker::default().update(&database, &hunt, &[details(true)])).hitzones
        };
        let names = |view: &HitzonesView| -> Vec<String> {
            let names = view.zones.iter().filter_map(|zone| zone.name.clone());
            names.take(3).collect()
        };
        let sword = show(Weapon::LongSword);
        // Tête et bout de la queue : 45 toutes les deux en tranchant, et les mêmes éléments.
        assert_eq!(names(&sword), ["Forelegs", "Tail Tip", "Head"]);
        assert_eq!(sword.raw, Raw::Slash);
        assert_eq!(show(Weapon::Hammer).raw, Raw::Blunt);
        for guide in 0..60 {
            for (raw, weapon) in [
                (Raw::Slash, Weapon::DualBlades),
                (Raw::Blunt, Weapon::HuntingHorn),
                (Raw::Pierce, Weapon::Bow),
            ] {
                let hunt = seen(vec![monster(1, guide, 0)], Some(5), Some(weapon));
                let mut tracker = GuideTracker::default();
                if let Change::Show(guide) = tracker.update(&database, &hunt, &[details(true)]) {
                    let zones = &guide.hitzones.zones;
                    assert!(zones.is_sorted_by(|a, b| raw.share(a) >= raw.share(b)));
                    assert!(!zones.is_empty() && !guide.drops.drops.is_empty());
                }
            }
        }
    }

    #[test]
    fn drops_follow_the_rank_and_the_tempered_monster() {
        let database = Database::load().unwrap();
        let show = |level, legendary| {
            let hunt = seen(vec![monster(1, 26, legendary)], level, None);
            shown(GuideTracker::default().update(&database, &hunt, &[details(true)])).drops
        };
        let has = |view: &DropsView, name: &str| view.drops.iter().any(|drop| drop.name == name);
        let low = show(Some(3), 0);
        assert_eq!(low.rank, "Low rank");
        assert!(has(&low, "Ajarakan Scale") && !has(&low, "Ajarakan Scale+"));
        let high = show(Some(4), 0);
        assert_eq!(high.rank, "High rank");
        assert!(has(&high, "Ajarakan Scale+") && !has(&high, "Wyverian Bloodstone"));
        assert_eq!(high.drops[0].name, "Ajarakan Medulla");
        assert_eq!(high.drops[0].reward, Some([3, 7]));
        assert!(has(&show(Some(3), 1), "Wyverian Bloodstone"));
        assert_eq!(show(None, 0).rank, "High rank");
    }
}
