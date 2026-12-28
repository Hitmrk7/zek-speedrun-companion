# Environnement (phase 0)

Relevé le 28 décembre 2026.

## Outils (testé)

| Outil | Version |
| --- | --- |
| Rust | 1.100.1, `x86_64-pc-windows-msvc` |
| Git | 2.55.0.windows.5 |
| Visual Studio Community 2022 | 17.14, avec les outils C++ |
| SDK Windows | 10.0.26100.0 |
| WebView2 (utile plus tard pour Tauri) | 159.0.4402.78 |

Espace libre : 80,3 Go sur C:, 222,3 Go sur D:.

## Jeu (testé)

- Dossier : `C:\Program Files (x86)\Steam\steamapps\common\MonsterHunterWilds`
- Steam : application 2246340, build 26623353
- Version de `MonsterHunterWilds.exe` : **1.43.0.0**
- SHA-256 de l'exe : `B79938C457B4E3E2485F7902E3B5BCB0328BD2A176637B0DEAB3CA2AF76CFE59`

Si la version change après un patch, les adresses mémoire sont à revérifier.

## Adresses HunterPie (testé)

Le fichier `HunterPie/Address/MonsterHunterWilds.1.43.0.0.map` existe dans le dépôt officiel (vérifié le 28 décembre 2026). Son contenu n'est pas encore étudié ni testé avec le jeu.
