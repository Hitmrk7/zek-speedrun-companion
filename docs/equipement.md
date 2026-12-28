# Lecture de l'équipement

HunterPie ne lit pas l'équipement. Il est lu dans la sauvegarde du joueur local, chargée en mémoire par le jeu. Tout est **en clair**.

## Chemin

1. Sauvegarde active, puis son bloc d'équipement (`+0x90`).
2. Liste d'index : 8 emplacements, dans l'ordre arme 1, tête, torse, bras, taille, jambes, charm, arme 2.
3. Coffre d'équipement : 2400 cases. Chaque index donne la case de la pièce portée.

## Une pièce

| Place | Contenu |
| --- | --- |
| `+0x18` | 4 petits nombres : talents et emplacements d'un charm aléatoire |
| `+0x20` | 3 jewels, -1 si vide |
| `+0x28` | **inconnu** |
| `+0x2C` | bonus de fabrication Artian |
| `+0x30` à `+0x38` | trois valeurs selon la pièce : type et identifiant d'arme, ou série et partie d'armure, ou type de charm |
| `+0x3D` | catégorie : 0 ou 1 armure, 13 arme, 21 charm |

Charm aléatoire : 3002 se lit « talent 2, niveau 3 ».

## État

- **Testé en direct le 28 décembre 2026** : les 8 emplacements se lisent, et l'arme 1 correspond à l'arme en main (Dual Blades).
- **Confirmé par capture d'écran** : l'ordre des 8 emplacements, le nombre de jewels par pièce et les emplacements vides (voir le tableau ci-dessous).
- **Inconnu** : la valeur `+0x28` et la lecture directe des skills actifs. Les skills sont calculés à partir de l'équipement (voir `docs/base-de-donnees.md`).
- **Limite** : en quête d'arène, l'équipement prêté n'est pas dans la sauvegarde. Si l'arme en main ne fait pas partie de l'équipement lu, rien n'est enregistré.

## Numéros vérifiés avec les captures du 28 décembre 2026

| Pièce | Numéros lus | Nom affiché en jeu |
| --- | --- | --- |
| Arme 1 | type 2, n° 91 | Eternal Cusp |
| Arme 2 | type 11, n° 98 | Calamitous Angel |
| Tête | série 100 | G. Ebony Helm β |
| Torse | série 169 | Gogmazios Mail β |
| Bras | série 96 | G. Rathalos Vambraces β |
| Taille | série 168 | Gogmazios Coil α |
| Jambes | série 227 | Sororal Boots α |
| Charm | type 191 | Secret Charm |

| Jewel lu | Nom affiché en jeu |
| --- | --- |
| 8 | Critical Jewel III [3] |
| 12 | Mastery Jewel [3] |
| 68 | Physique Jewel [1] |
| 101 | Spread Jewel [3] |
| 126 | Tenderizer Jewel [3] |
| 167 | Counter Jewel [2] |
| 169 | Phoenix Jewel [2] |
| 190 | Sane Jewel [1] |
| 302 | Blaze/Handicraft Jwl [3] |
| 390 | Dragon/Bandolier Jwl [3] |

Les jewels portés plusieurs fois (126, 167, 190, 68) ont le même nom à chaque fois. Le charm lu a deux emplacements de niveau 1 (`1100`), comme en jeu.

Skills du charm aléatoire, confirmés par capture :

| Valeur lue | Sens | Affiché en jeu | Effet dans la base |
| --- | --- | --- | --- |
| 3002 | skill 2, niveau 3 | Critical Eye Lv 3 | Affinity +12% |
| 3069 | skill 69, niveau 3 | Divine Blessing Lv 3 | While active, reduces damage taken by 50%. |

## Lien avec la base mhdb-wilds-data

Base étudiée : commit `c15e8c5488a17b4bcd2c6d5efaacbce68303f8d0` (18 décembre 2026).

- **Trouvés par leur nom** : les 10 jewels, les 5 armures, les 2 armes, le charm, ses 2 skills, le monstre Ajarakan et la quête « Scorching Simian » (Optional, 2 étoiles).
- **Charms aléatoires** : la base en contient quatre (Unknown, Historical, Secret et Golden Age Charm), sans leurs skills, puisqu'ils changent d'un charm à l'autre. Leurs skills viennent donc toujours de la lecture en jeu.
- **Armes** : le numéro de la base semble être le numéro lu + 1. Supposé, avec deux exemples : 91 donne 92 et 98 donne 99, deux armes à 190 d'attaque.
- **Jewels, armures, charms, skills, monstres, quêtes** : la base utilise de longs identifiants, différents des petits numéros lus en mémoire. Il faut une table de correspondance. Elle n'est pas dans cette base.

## Armes Artian, complété le 28 décembre 2026

- **+0x2C, bonus de fabrication** : contient les bonus de set et de groupe, et trois bonus de fabrication (1, 2 ou 3 : attaque, affinité, élément selon ree-save-editor, **pas vérifié en jeu**).
- **+0x10, renforcements** : cinq numéros de trois chiffres. Pour l'arc en main : 16, 9, 16, 15, 12. Noms inconnus.
- **+0x28** : toujours inconnu.
