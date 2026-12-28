//! Construit la base anglaise `data/database/` à partir de mhdb-wilds-data.
//!
//! Usage : `cargo run -p build-database -- <dossier output/merged> <enumsmhwilds.json>
//! <enums_mappings_mhwilds.json>`
//!
//! Le deuxième fichier relie les numéros lus en mémoire (`number`) aux identifiants de la base
//! (`id`). Le troisième donne les bonus de set et de groupe des armes Artian.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::Path;
use std::{env, fs};

use serde_json::{Map, Value, json};

const DESTINATION: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/database");
/// Fichier de la base et nom de la table des numéros, dont les noms japonais diffèrent.
const WEAPONS: [(&str, &str); 14] = [
    ("Bow", "Bow"),
    ("ChargeBlade", "ChargeAxe"),
    ("DualBlades", "TwinSword"),
    ("GreatSword", "LongSword"),
    ("Gunlance", "GunLance"),
    ("Hammer", "Hammer"),
    ("HeavyBowgun", "HeavyBowgun"),
    ("HuntingHorn", "Whistle"),
    ("InsectGlaive", "Rod"),
    ("Lance", "Lance"),
    ("LightBowgun", "LightBowgun"),
    ("LongSword", "Tachi"),
    ("SwitchAxe", "SlashAxe"),
    ("SwordShield", "ShortSword"),
];

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let mut arguments = env::args().skip(1);
    let (Some(source), Some(numbers), Some(mappings)) =
        (arguments.next(), arguments.next(), arguments.next())
    else {
        return Err(
            "indiquer output/merged, enumsmhwilds.json, puis enums_mappings_mhwilds.json".into(),
        );
    };
    let source = Path::new(&source);
    let tables: Value = serde_json::from_str(&fs::read_to_string(numbers)?)?;
    let mappings: Value = serde_json::from_str(&fs::read_to_string(mappings)?)?;

    let mut skills = convert(&load(source, "Skill.json")?, skill)?;
    let mut monsters = convert(&load(source, "Monsters.json")?, monster)?;
    let mut quests = convert(&load(source, "Missions.json")?, quest)?;
    let mut armors = convert(&load(source, "Armor.json")?, armor)?;
    let mut charms = convert(&load(source, "Amulet.json")?, charm)?;
    let mut jewels = convert(&load(source, "Accessory.json")?, jewel)?;
    let mut weapons = Vec::new();
    for (file, table) in WEAPONS {
        let mut list = convert(&load(source, &format!("weapons/{file}.json"))?, weapon)?;
        number(&mut list, &tables, &format!("app.WeaponDef.{table}Id"));
        weapons.extend(list);
    }
    number(&mut skills, &tables, "app.HunterDef.Skill");
    number(&mut monsters, &tables, "app.EnemyDef.ID");
    number(&mut quests, &tables, "app.MissionIDList.ID");
    number(&mut armors, &tables, "app.ArmorDef.SERIES");
    number(&mut charms, &tables, "app.ArmorDef.AmuletType");
    number(&mut jewels, &tables, "app.EquipDef.ACCESSORY_ID");

    let artian_skills = artian_skills(&tables, &mappings, &skills)?;

    let skill_ids = ids(&skills);
    for list in [&weapons, &armors, &charms, &jewels] {
        check_skills(list, &skill_ids)?;
    }

    fs::create_dir_all(DESTINATION)?;
    for (name, list) in [
        ("skills", skills),
        ("monsters", monsters),
        ("quests", quests),
        ("weapons", weapons),
        ("armors", armors),
        ("charms", charms),
        ("jewels", jewels),
        ("artian_skills", artian_skills),
    ] {
        save(name, &list)?;
        // Les bonus Artian ont un code à eux, sans autre identifiant.
        let missing = list
            .iter()
            .filter(|entry| entry["number"].is_null())
            .count();
        println!("{name}: {} (sans numéro : {missing})", list.len());
    }
    Ok(())
}

/// Ajoute le numéro que le jeu utilise en mémoire, ou `null` s'il est inconnu.
///
/// Les deux tables `X` et `X_Fixed` partagent les mêmes clés.
fn number(list: &mut [Value], tables: &Value, name: &str) {
    let fixed = &tables[format!("{name}_Fixed")];
    let numbers: HashMap<&str, i64> = tables[name]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, number)| Some((fixed[key].as_str()?, number.as_str()?.parse().ok()?)))
        .collect();
    for entry in list {
        entry["number"] = json!(numbers.get(entry["id"].to_string().as_str()));
    }
}

/// Paires de bonus des armes Artian. `number` est le code contenu dans le bonus de fabrication.
fn artian_skills(tables: &Value, mappings: &Value, skills: &[Value]) -> Result<Vec<Value>> {
    let parse = |value: &Value| value.as_str()?.parse::<i64>().ok();
    // Texte (GUID) -> clé du skill -> numéro du jeu -> identifiant de la base.
    let by_text: HashMap<&str, &Value> = mappings["app.HunterDef.Skill"]
        .as_object()
        .ok_or("table des skills absente")?
        .iter()
        .filter_map(|(key, text)| {
            let number = parse(&tables["app.HunterDef.Skill"][key])?;
            let skill = skills.iter().find(|skill| skill["number"] == number)?;
            Some((text.as_str()?, &skill["id"]))
        })
        .collect();
    const PAIRS: &str = "app.ArtianDef.ArtianSkillType_Fixed";
    let mut list = Vec::new();
    for (key, pair) in mappings[PAIRS]
        .as_object()
        .ok_or("table des bonus Artian absente")?
    {
        let code = parse(&tables[PAIRS][key]).ok_or_else(|| format!("code absent : {key}"))?;
        let skills = pair
            .as_str()
            .unwrap_or_default()
            .split(',')
            .map(|text| by_text.get(text).copied())
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("skill inconnu : {key}"))?;
        list.push(json!({"number": code, "skills": skills}));
    }
    list.sort_by_key(|entry| entry["number"].as_i64());
    Ok(list)
}

fn load(source: &Path, name: &str) -> Result<Vec<Value>> {
    let path = source.join(name);
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(serde_json::from_str(&text)?)
}

/// Une entrée par ligne, pour voir facilement ce qui change après un patch.
fn save(name: &str, list: &[Value]) -> Result<()> {
    let lines: Vec<_> = list.iter().map(Value::to_string).collect();
    fs::write(
        Path::new(DESTINATION).join(format!("{name}.json")),
        format!("[\n{}\n]\n", lines.join(",\n")),
    )?;
    Ok(())
}

fn convert(list: &[Value], entry: fn(&Value) -> Result<Value>) -> Result<Vec<Value>> {
    list.iter()
        .map(|value| {
            entry(value).map_err(|error| format!("entrée {}: {error}", value["game_id"]).into())
        })
        .collect()
}

fn skill(value: &Value) -> Result<Value> {
    let ranks = convert(items(value, "ranks")?, |rank| {
        Ok(json!({
            "level": rank["level"],
            // Seuls les bonus de set et de groupe ont un nom par niveau.
            "name": english(rank, "names"),
            "effect": required_english(rank, "descriptions")?,
        }))
    })?;
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "names")?,
        "description": english(value, "descriptions"),
        "kind": value["kind"],
        "icon": value["icon"],
        "ranks": ranks,
    }))
}

fn monster(value: &Value) -> Result<Value> {
    // Les petits monstres n'ont pas de variantes.
    let variants = match value.get("variants") {
        Some(Value::Array(variants)) => convert(variants, |variant| {
            Ok(json!({
                "kind": variant["kind"],
                "name": required_english(variant, "names")?,
            }))
        })?,
        _ => Vec::new(),
    };
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "names")?,
        "kind": value["kind"],
        "base_health": value["base_health"],
        "variants": variants,
    }))
}

fn quest(value: &Value) -> Result<Value> {
    // Certaines missions d'histoire n'ont ni objectif, ni niveau.
    let objective = &value["objective"];
    let targets = match &objective["target"]["values"] {
        Value::Array(targets) => targets
            .iter()
            .map(|target| json!({"monster": target["monster_id"], "count": target["count"]}))
            .collect(),
        _ => Vec::new(),
    };
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "titles")?,
        "kind": value["kind"],
        "level": value["level"],
        "time_limit_minutes": value["time_limit_minutes"],
        "objective": objective["kind"],
        "targets": targets,
    }))
}

fn weapon(value: &Value) -> Result<Value> {
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "names")?,
        "kind": value["kind"],
        "rarity": value["rarity"],
        "attack": value["attack_raw"],
        "affinity": value["affinity"],
        "specials": value["specials"],
        "slots": value["slots"],
        "skills": value["skills"],
    }))
}

fn armor(value: &Value) -> Result<Value> {
    let pieces = convert(items(value, "pieces")?, |piece| {
        Ok(json!({
            "kind": piece["kind"],
            "name": required_english(piece, "names")?,
            "slots": piece["slots"],
            "skills": piece["skills"],
        }))
    })?;
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "names")?,
        "rarity": value["rarity"],
        "set_bonus": value["set_bonus_id"],
        "group_bonus": value["group_bonus_id"],
        "pieces": pieces,
    }))
}

fn charm(value: &Value) -> Result<Value> {
    let ranks = convert(items(value, "ranks")?, |rank| {
        Ok(json!({
            "level": rank["level"],
            "name": required_english(rank, "names")?,
            "rarity": rank["rarity"],
            "skills": rank["skills"],
        }))
    })?;
    Ok(json!({
        "id": value["game_id"],
        // Les skills d'un charm aléatoire se lisent en jeu, pas ici.
        "random": value["is_random"],
        "ranks": ranks,
    }))
}

fn jewel(value: &Value) -> Result<Value> {
    Ok(json!({
        "id": value["game_id"],
        "name": required_english(value, "names")?,
        "level": value["level"],
        "rarity": value["rarity"],
        "allowed_on": value["allowed_on"],
        "color": value["icon_color"],
        "skills": value["skills"],
    }))
}

fn items<'a>(value: &'a Value, field: &str) -> Result<&'a [Value]> {
    Ok(value[field]
        .as_array()
        .ok_or_else(|| format!("liste absente : {field}"))?)
}

/// Texte anglais, sans les retours à la ligne propres aux fenêtres du jeu.
fn english(value: &Value, field: &str) -> Option<String> {
    let text = value[field]["en"].as_str()?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (!text.is_empty()).then_some(text)
}

fn required_english(value: &Value, field: &str) -> Result<String> {
    Ok(english(value, field).ok_or_else(|| format!("texte anglais absent : {field}"))?)
}

fn ids(list: &[Value]) -> HashSet<String> {
    list.iter().map(|entry| entry["id"].to_string()).collect()
}

/// Refuse une base où une pièce renvoie à un skill inconnu.
fn check_skills(list: &[Value], known: &HashSet<String>) -> Result<()> {
    for entry in list {
        let children = ["pieces", "ranks"]
            .iter()
            .filter_map(|field| entry[*field].as_array())
            .flatten();
        for holder in children.chain([entry]) {
            let skills = holder["skills"].as_object();
            let bonuses = ["set_bonus", "group_bonus"]
                .iter()
                .map(|field| &holder[*field])
                .filter(|bonus| !bonus.is_null())
                .map(Value::to_string);
            let used = skills.into_iter().flat_map(Map::keys).cloned();
            if let Some(unknown) = used.chain(bonuses).find(|id| !known.contains(id)) {
                return Err(
                    format!("skill inconnu {unknown} dans l'entrée {}", entry["id"]).into(),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(name: &str) -> Vec<Value> {
        load(Path::new(DESTINATION), &format!("{name}.json")).unwrap()
    }

    #[test]
    fn english_text_is_on_one_line() {
        let value = json!({"names": {"en": "Affinity\r\n+4%", "fr": "x"}, "empty": {"en": ""}});
        assert_eq!(english(&value, "names").as_deref(), Some("Affinity +4%"));
        assert_eq!(english(&value, "empty"), None);
        assert!(required_english(&value, "absent").is_err());
    }

    #[test]
    fn numbers_come_from_the_shared_key() {
        let tables = json!({
            "X": {"A": "126", "126": "A", "B": "7", "7": "B"},
            "X_Fixed": {"A": "-55", "-55": "A"},
        });
        let mut list = [json!({"id": -55}), json!({"id": 3})];
        number(&mut list, &tables, "X");
        assert_eq!(list[0]["number"], 126);
        assert_eq!(list[1]["number"], Value::Null);
    }

    #[test]
    fn artian_codes_give_two_skills() {
        let tables = json!({
            "app.HunterDef.Skill": {"S1": "240", "S2": "182"},
            "app.ArtianDef.ArtianSkillType_Fixed": {"A": "281"},
        });
        let mappings = json!({
            "app.HunterDef.Skill": {"S1": "guid-1", "S2": "guid-2"},
            "app.ArtianDef.ArtianSkillType_Fixed": {"A": "guid-1,guid-2"},
        });
        let skills = [
            json!({"id": 5590, "number": 240}),
            json!({"id": 7, "number": 182}),
        ];
        assert_eq!(
            artian_skills(&tables, &mappings, &skills).unwrap(),
            [json!({"number": 281, "skills": [5590, 7]})]
        );
        assert!(artian_skills(&tables, &mappings, &skills[..1]).is_err());
    }

    #[test]
    fn an_unknown_skill_is_refused() {
        let known = HashSet::from(["1".to_owned()]);
        let armor = |skill: &str, bonus: Value| json!({"id": 9, "set_bonus": bonus, "pieces": [{"skills": {skill: 1}}]});
        assert!(check_skills(&[armor("1", Value::Null)], &known).is_ok());
        assert!(check_skills(&[armor("2", Value::Null)], &known).is_err());
        assert!(check_skills(&[armor("1", json!(3))], &known).is_err());
    }

    /// Équipement vu en jeu le 28 décembre 2026.
    #[test]
    fn the_database_knows_the_equipment_seen_in_game() {
        let named = |list: &[Value], name: &str| list.iter().any(|entry| entry["name"] == name);
        let jewels = database("jewels");
        for name in [
            "Critical Jewel III [3]",
            "Blaze/Handicraft Jwl [3]",
            "Mastery Jewel [3]",
            "Dragon/Bandolier Jwl [3]",
            "Spread Jewel [3]",
            "Tenderizer Jewel [3]",
            "Sane Jewel [1]",
            "Counter Jewel [2]",
            "Physique Jewel [1]",
            "Phoenix Jewel [2]",
        ] {
            assert!(named(&jewels, name), "{name}");
        }
        let pieces: Vec<Value> = database("armors")
            .iter()
            .flat_map(|armor| armor["pieces"].as_array().unwrap().clone())
            .collect();
        for name in [
            "G. Ebony Helm β",
            "Gogmazios Mail β",
            "G. Rathalos Vambraces β",
            "Gogmazios Coil α",
            "Sororal Boots α",
        ] {
            assert!(named(&pieces, name), "{name}");
        }
        let weapons = database("weapons");
        assert!(named(&weapons, "Eternal Cusp"));
        assert!(named(&weapons, "Calamitous Angel"));
        assert!(database("charms").iter().any(|charm| {
            charm["random"] == true && charm["ranks"][0]["name"] == "Secret Charm"
        }));
        let critical_eye = database("skills")
            .into_iter()
            .find(|skill| skill["name"] == "Critical Eye")
            .unwrap();
        assert_eq!(critical_eye["ranks"][2]["effect"], "Affinity +12%");
    }
}
