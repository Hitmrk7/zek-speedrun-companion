# Base de données en anglais (phase 2)

## Source

- https://github.com/LartTyler/mhdb-wilds-data, commit `c15e8c5488a17b4bcd2c6d5efaacbce68303f8d0` du 18 décembre 2026, licence GPL-3.0.
- Le programme du jeu installé (1.43.0.0) date du 4 décembre 2026 : la base est plus récente. Elle n'indique pas de numéro de version du jeu, donc la correspondance exacte est **supposée**.

## Contenu de `data/database/`

| Fichier | Entrées | Contenu |
| --- | --- | --- |
| `skills.json` | 179 | effet de chaque niveau, bonus de set et de groupe compris |
| `monsters.json` | 55 | dont 34 grands monstres, PV de base, variantes |
| `monster_guides.json` | 34 | hitzones et taux des objets des grands monstres, par rang |
| `quests.json` | 216 | type, étoiles, objectif, monstres |
| `event_quests.json` | 79 | 65 quêtes événement, 13 défis et « Proof of a Hero », voir plus bas |
| `weapons.json` | 1188 | les 14 types |
| `armors.json` | 194 séries | 714 pièces |
| `charms.json` | 64 | dont 4 charms aléatoires |
| `jewels.json` | 361 | niveau, skills |
| `monster_traits.json` | 35 | faiblesses, types, tailles des couronnes, capture possible, noms des parties ; tiré de HunterPie |
| `ailments.json` | 24 | nom et couleur des altérations ; tiré de HunterPie |
| `artian_skills.json` | 294 | bonus de set et de groupe des armes Artian |

Pour la refaire après un patch : `cargo run -p build-database -- <dossier output/merged> <enumsmhwilds.json> <enums_mappings_mhwilds.json>`. L'outil s'arrête si un nom anglais manque ou si une pièce renvoie à un skill inconnu.

## Hitzones et objets

`monster_guides.json` vient de `Monsters.json`, `PartNames.json` et `Item.json` du même projet.

- Les parties qui prennent les mêmes dégâts sont sur une ligne : « Left Leg » et « Right Leg » donnent « Legs ».
- Une partie sans nom n'est gardée que si elle est plus fragile que toutes les autres pour une sorte d'arme.
- Chaque taux est `[le plus bas, le plus haut]`. Les récompenses de quête mélangent plusieurs tirages : leur total fait 400 % pour beaucoup de monstres.
- Non repris : restes trouvés sur la carte (`carve-rotten`, `carve-crystallized`), quantités, résistance à l'étourdissement.
- **Pas comparé au jeu** pour l'instant.

## Vérifié

- Aucun nom ni effet anglais manquant, aucun renvoi vers un skill ou un monstre inconnu.
- Les 18 noms de l'équipement vu le 28 décembre 2026 y sont : 2 armes, 5 armures, 10 jewels, 1 charm. Ajarakan, Doshaguma, Gypceros et « Scorching Simian » aussi.

## Lien avec les numéros lus en mémoire

Le jeu donne de petits numéros (jewel 126), la base utilise de longs identifiants. Le champ `number` de chaque entrée contient le numéro du jeu.

- Source : `assets/mhwilds/enumsmhwilds.json` de https://github.com/kvasszn/ree-save-editor (GPL-3.0), commit `5ed1743172901a35103ccd91db22db23a7344486`. Le fichier n'est pas dans ce dépôt.
- **Testé** : les 18 noms des captures du 28 décembre 2026 sont tous retrouvés à partir des numéros. Quêtes 76 et 93, Ajarakan, Gypceros et Tempered Doshaguma aussi.
- Armes, armures, charms, jewels, skills et monstres : **aucun numéro manquant**.
- La table date d'avril 2026, mais elle couvre toute la base du 18 décembre 2026.

## Skills actifs

`cargo run -p read-test -- --equipment` affiche l'équipement et le total des skills. Le total est **calculé**, pas lu dans le jeu : arme en main, armure, charm et leurs jewels. La seconde arme n'est pas comptée.

- **Testé** sur un équipement : les 14 skills, les 4 bonus de set et les 2 bonus de groupe sont identiques à l'écran « Active Skills » du jeu (captures du 28 décembre 2026).
- Seuils vus sur cet écran : 2 et 4 pièces pour un set, 3 pour un groupe. **Supposé** pareil pour tous les autres.
- Bonus d'une arme Artian : code à trois chiffres réparti dans le bonus de fabrication (21081011 donne 281, soit Gogmapocalypse et Lord's Fury). Vérifié en jeu sur une seule arme.

## Quêtes événement

Elles ne sont ni dans mhdb-wilds-data, ni parmi les textes des archives du jeu (vérifié pour 558 et 584). Le logiciel retrouve leur nom avec les étoiles, les monstres et leur variante. Si deux quêtes conviennent, il n'en choisit aucune et affiche « Unknown » avec le numéro.

- **Sources, lues le 29 décembre 2026** : la [page officielle de Capcom](https://info.monsterhunter.com/wilds/event-quest/en-us/schedule) pour les noms, les étoiles et les cibles. Quand elle dit seulement « all target monsters », les monstres viennent d'un [guide Steam](https://steamcommunity.com/sharedfiles/filedetails/?id=3439200603) et de [Game8](https://game8.co/games/Monster-Hunter-Wilds/archives/500845), comme les 5 quêtes d'ingrédients et les 2 défis absents de la page.
- **Confirmé en jeu par l'utilisateur** : 558 « Freedom from Solitude », 579 « Proof of a Hero » et 584 « Specter of Their Sins ». Leur numéro suffit (champ `number`).
- **Supposé** : tous les autres noms, tant qu'ils n'ont pas été vus en jeu.
- **« Proof of a Hero »** : quête optionnelle absente de mhdb-wilds-data. Étoiles et quatre monstres lus sur [Monster Hunter Wilds Database](https://mhws-info.eggtargaryen.com/en/missions/MISSION_109005). Numéro 579, vu en jeu le 29 décembre 2026.
- **Impossible à départager** : 13 quêtes, en 6 groupes (★6 Tempered Xu Wu, ★6 Nu Udra, ★6 Seregios, ★5 Doshaguma, ★5 Rathalos, ★4 Quematrice). Il faut confirmer leur numéro en jeu.
- **Défis libres** : 462, 536, 547, 557 et 559 ne sont jamais devinés, car ils ont le même monstre qu'une quête événement. Supposé d'après leurs codes de mission, qui suivent tous la même forme (602000, 622000…).
- **Nouvelle quête événement** : ajouter une ligne dans `event_quests.json`.

## Ce qui manque

- 97 quêtes sur 216 n'ont pas de numéro du jeu dans la table : elles s'affichent « unknown » avec leur numéro.
- Les noms des quêtes d'arène, de « Neon Neopterons » (petits monstres) et des cinq défis libres : ces quêtes s'affichent « Unknown » avec leur numéro.
- Le nom des cinq renforcements d'une arme Artian. Ils sont lus et enregistrés sous forme de numéros.
- Les missions d'histoire sans niveau ni objectif (99 missions n'ont pas de niveau).
- Les textes japonais, français, etc. ont été retirés volontairement.

## Droits, à revoir avant tout partage

- La base vient d'un projet sous **GPL-3.0**. Partager le logiciel avec ces données peut obliger à respecter cette licence.
- Les noms, textes et images du jeu appartiennent à **Capcom**.
- Usage personnel pour l'instant : rien n'est publié.
