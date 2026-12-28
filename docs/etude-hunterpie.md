# Étude de HunterPie pour Wilds

Commit étudié : `1fa919b7706624dc1a956e9e6e113183b001ce1f` (3 décembre 2026).
Ce qui suit vient de la **lecture du code**. Les vérifications en jeu sont dans `docs/tests-en-jeu.md`.

| Donnée | Lue par HunterPie | En mémoire |
| --- | --- | --- |
| État, identifiant et temps de la quête | oui | en clair |
| Monstre : identifiant, rôle, niveau (tempered, arch-tempered) | oui | en clair |
| Monstre : mort (action 0) ou capture (action 10) | oui | en clair |
| **PV actuels et PV max** | oui | **chiffrés** |
| Endurance, rage, seuil de capture, taille, altérations, ciblage | oui | en clair |
| **Vie des parties du monstre** | oui | **chiffrée** |
| Type d'arme | oui | en clair |
| Nombre de joueurs | oui, via la liste du groupe | en clair |
| Armes exactes, armures, charm | non : un tableau `Gear` de 6 nombres est déclaré, mais jamais utilisé | sens inconnu |
| Jewels, skills et leurs niveaux | non | inconnu |
| Bonus Artian, Gogma Artian et charms aléatoires | non | inconnu |

Depuis, nous avons trouvé comment lire l'équipement nous-mêmes : voir `equipement.md`.

## Partie injectée

HunterPie n'injecte sa partie native que pour Rise et World. Son code pour Wilds ne l'utilise pas : aucune valeur dont nous avons besoin n'en dépend.

HunterPie ouvre toutefois le jeu avec tous les droits (`PROCESS_ALL_ACCESS`). Nous ouvrons avec les deux droits minimaux de lecture.

## PV chiffrés

Le jeu stocke les PV sous une forme brouillée (une étape d'AES). HunterPie lit deux clés dans la mémoire du jeu (`Encryption::Key` et `Encryption::Round`), puis refait le calcul inverse de son côté, sans rien modifier dans le jeu.

La règle de sécurité n° 4 interdit de contourner un chiffrement. L'utilisateur a accordé une exception le 28 décembre 2026, **limitée aux PV actuels et max des monstres**, en lecture seule, puis l'a étendue le même jour à la vie de leurs parties. Les clés et le calcul sont les mêmes. Le calcul est dans `crates/game-reader/src/crypto.rs`. Il est testé avec des valeurs simulées et lors d'une première chasse (voir `docs/tests-en-jeu.md`).

Autre source examinée : les dégâts infligés sont lus en clair, mais ils ne remplacent pas les PV. Les PV max restent chiffrés, et les dégâts des compagnons ou de l'environnement manqueraient.

## Codes de fin de quête selon HunterPie (à vérifier en jeu)

- Résultat : 0 aucun, 1 quitté, 2 réussi, 3 et 4 échoué
- Cause : 0 aucune, 1 temps écoulé, 2 trop de K.O., 3 cible tuée
