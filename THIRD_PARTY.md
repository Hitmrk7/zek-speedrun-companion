# Sources tierces

## HunterPie

- Projet : https://github.com/HunterPie/HunterPie
- Licence : Apache-2.0 (https://www.apache.org/licenses/LICENSE-2.0)
- Version étudiée : commit `1fa919b7706624dc1a956e9e6e113183b001ce1f`
- Repris ici : quelques adresses du jeu (`crates/game-reader/addresses/`) et la disposition des données de quête et de monstre et du joueur (`quest.rs`, `monster.rs`, `player.rs`) et le calcul des PV (`crypto.rs`) dans `crates/game-reader/src/`, réécrits en Rust.
- Barre de vie : règles d'affichage (`crates/app/src/bar.rs`), icônes d'éléments et de couronnes (`crates/app/ui/monsters/`, converties en SVG), couleurs (`crates/app/ui/monsters.css`), données `monster_traits.json` et `ailments.json` dans `data/database/`.
- DPS meter : disposition des données du groupe (`crates/game-reader/src/party.rs`), calculs (`crates/app/src/meter.rs`), icônes d'armes, de temps et de morts (`crates/app/ui/meter/`, converties en SVG), couleurs (`crates/app/ui/meter.css`), noms des chasseurs de soutien (`data/database/npcs.json`).

Le code source de HunterPie n'est pas dans ce dépôt.

## Projets consultés pour l'équipement

Lus pour comprendre le nom et le sens des champs. Aucun code n'en est copié.

- https://github.com/Diegoeyza/linked-restock (Apache-2.0) : `_EquipIndex`, `_EquipBox`, noms des champs d'une pièce
- https://github.com/kvasszn/ree-save-editor (GPL-3.0) : catégories de pièces, format des charms aléatoires

## mhdb-wilds-data

- Projet : https://github.com/LartTyler/mhdb-wilds-data
- Licence : GPL-3.0
- Version utilisée : commit `c15e8c5488a17b4bcd2c6d5efaacbce68303f8d0`
- Repris ici : `data/database/`, réduit aux textes anglais et aux champs utiles. Voir `docs/base-de-donnees.md`.

## ree-save-editor, table des numéros

- Projet : https://github.com/kvasszn/ree-save-editor
- Licence : GPL-3.0
- Version utilisée : commit `5ed1743172901a35103ccd91db22db23a7344486`
- Repris ici : le champ `number` des fichiers de `data/database/`, tiré de `assets/mhwilds/enumsmhwilds.json`, `tools/icons/monsters.json`, et `artian_skills.json`, tiré de `assets/mhwilds/enums_mappings_mhwilds.json`. Le codage du bonus de fabrication a été compris en lisant `src/edit/types.rs`, sans copier son code.

## Tauri

- Projet : https://github.com/tauri-apps/tauri
- Licence : MIT ou Apache-2.0
- Version utilisée : 2.13.0, pour les fenêtres du logiciel.

## tauri-plugin-updater

- Projet : https://github.com/tauri-apps/plugins-workspace
- Licence : MIT ou Apache-2.0
- Version utilisée : 2.14.1, pour les mises à jour.

## Bibliothèques du compte en ligne

- reqwest, sha2, base64, getrandom et flate2 (MIT ou Apache-2.0), rustls (Apache-2.0, ISC ou MIT), ring (Apache-2.0 et ISC), tokio (MIT)
- Déjà utilisées par Tauri ou son module de mises à jour, sauf quelques versions. Le serveur n'a aucune dépendance.

## Barlow

- Projet : https://github.com/jpt/barlow, fichiers pris sur https://github.com/google/fonts
- Licence : SIL Open Font License 1.1 (`crates/app/ui/fonts/OFL.txt`)

## Work Sans

- Projet : https://github.com/weiweihuanghuang/Work-Sans, fichiers pris dans HunterPie
- Licence : SIL Open Font License 1.1 (`crates/app/ui/fonts/OFL-WorkSans.txt`)

## NSIS

- Projet : https://nsis.sourceforge.io, avec https://github.com/tauri-apps/nsis-tauri-utils
- Licence : zlib/libpng pour NSIS
- Utilisé pour fabriquer l'installateur.

## ree-pak-cli

- Projet : https://github.com/eigeen/ree-pak-rs
- Licence : MIT
- Version utilisée : 0.7.2, pour extraire les icônes. Le programme n'est pas dans ce dépôt.
- La liste `tools/icons/sample.list` est tirée de `MHWs_STM_Release.list`, fournie dans mhdb-wilds-data.
