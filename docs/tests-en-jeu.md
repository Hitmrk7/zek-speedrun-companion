# Tests en jeu

Version du jeu : 1.43.0.0.

## 28 décembre 2026, chasse 1 (quête 76, monstre 19)

**Testé**
- États : jeu fermé, chargement, aucune quête, en quête, quête réussie (codes 2/0).
- PV de la cible : 3840 / 3840 au départ, 0 / 3840 à la mort.
- Mort et quête réussie vues dans la même lecture, chrono à 01:15.929.
- Après la chasse, avec la version suivante du programme : arme « Dual Blades » et 1 joueur lus au camp.

**Pas encore confirmé**
- Comparaison des PV et du temps avec HunterPie.
- Temps officiel affiché par le jeu.
- Abandon, échec, capture, plusieurs monstres, plusieurs joueurs.
- Paliers en conditions réelles : testés seulement avec des données simulées.

**Inconnu**
- Comment reconnaître une enquête générée par le jeu. L'origine et le niveau bruts de la quête sont enregistrés pour le découvrir.

## 28 décembre 2026, chasse 2 (quête 93, monstre 26, Dual Blades, solo)

**Testé** (paliers recalculés à part, à partir des PV du journal)

| Palier | Temps | PV à cet instant | Lecture précédente |
| --- | --- | --- | --- |
| 75 % | 00:44.098 | 5400 (74,60 %) | 5451 (au-dessus du seuil) |
| 50 % | 01:17.995 | 3600 (49,74 %) | 3641 (au-dessus du seuil) |
| 25 % | 01:53.975 | 1789 (24,72 %) | 1818 (au-dessus du seuil) |
| End | 03:03.568 | 0 | 11 |

- PV max stables à 7238,4 pendant toute la chasse, 246 changements de PV, aucune lecture refusée.
- Le monstre a regagné 4 PV pendant la chasse, sans effet sur les paliers.
- Mort et fin de quête dans la même lecture. Run enregistrée et prise comme premier PB.
- Quête 93 : origine 2, niveau 2.

**Confirmé par l'utilisateur** : le monstre 26 est Ajarakan, l'arme était bien les Dual Blades, les PV étaient identiques à HunterPie. La quête 93 est l'« Optional Quest » 2 étoiles « Scorching Simian » (Hunt the Ajarakan). Le niveau 2 lu correspond donc aux étoiles, et l'origine 2 à une « Optional Quest » (un seul exemple).

**Pas encore confirmé** : temps comparé à HunterPie, temps officiel affiché par le jeu, comparaison à un PB existant, abandon, enquête.

## 28 décembre 2026, chasse 3 (même quête 93, même monstre, Dual Blades, solo)

**Testé** (paliers recalculés à part, à partir des PV du journal)

| Palier | Chasse 2 (PB) | Chasse 3 | Écart |
| --- | --- | --- | --- |
| 75 % | 00:44.098 | 01:15.201 | +31.1 |
| 50 % | 01:17.995 | 01:46.778 | +28.7 |
| 25 % | 01:53.975 | 02:38.508 | +44.5 |
| End | 03:03.568 | 04:04.035 | +60.4 |

- Les quatre temps sont enregistrés, aucune lecture refusée.
- L'équipement complet (8 pièces) est enregistré avec la run.
- La run est plus lente : le PB reste celui de la chasse 2.

## 28 décembre 2026, abandon (quête 93)

**Testé** : abandon à 00:05.7, noté « Abandoned » (codes 1/0), sans temps final. Le PB n'a pas changé.

## Constat : les PV max varient pour une même quête

Trois départs de la quête 93, même monstre et même variante, en solo : 7238,4, puis 7690,8, puis 7389,2 PV. L'écart va jusqu'à 6 %. Deux runs comparées n'ont donc pas toujours le même nombre de PV à enlever. La cause est inconnue. Les PV max sont enregistrés avec chaque run.

## 28 décembre 2026, investigation (quête 391, monstre 5, Switch Axe, solo)

**Testé** (paliers recalculés à part, à partir des PV du journal)

| Palier | Temps | PV à cet instant |
| --- | --- | --- |
| 75 % | 02:09.561 | 10317 (73,35 %), juste avant : 10556 |
| 50 % | 03:35.833 | 7021 (49,92 %), juste avant : 7094 |
| 25 % | 05:52.854 | 3502 (24,90 %), juste avant : 3519 |
| End | 06:59.191 | 0 |

- PV max : 14065. Aucune lecture refusée.
- Nouvel équipement lu : 8 pièces, dont deux Switch Axes.
- L'échange des deux armes à 00:06.7 est vu : le jeu inverse leurs places dans la liste. « Arme 1 » semble donc être toujours l'arme en main (un seul exemple).
- Troisième chasse solo complète avec quatre temps, après les deux de la quête 93.

**Reconnaître une investigation**
- Origine 4 et aucun niveau lisible, contre origine 2 et niveau 2 pour l'« Optional Quest » 93. Un seul exemple de chaque.
- La difficulté et le numéro 391 : voir l'investigation suivante.

## 28 décembre 2026, investigation abandonnée (quête 391, monstre 16, Bow, solo)

L'utilisateur indique : Alpha Doshaguma, 6 étoiles. L'investigation précédente était un Gypceros, 4 ou 5 étoiles (il n'est plus sûr).

**Testé**
- Même numéro 391 et même origine 4 pour deux monstres différents : le numéro ne permet pas de distinguer les investigations.
- Le Doshaguma a un rôle 1 et un niveau 1, contre 0 et 0 pour le Gypceros et l'Ajarakan. D'après HunterPie, le rôle 1 est « Alpha » pour ce monstre et le niveau 1 est « Tempered ».
- Abandon enregistré à 01:45.8, sans temps final.

**Supposé** (un seul exemple)
- Étoiles d'une investigation : octet à +0x7E du bloc pointé par +0x20 de la quête. Il valait 6, seule valeur 6 de ce bloc. Relevé par nous, absent de HunterPie.

**Pas encore testé** : la lecture des étoiles par notre programme pendant une investigation. L'utilisateur avait quitté la quête quand la nouvelle version a été prête. Il faut un autre exemple, avec un autre nombre d'étoiles.

**Précisé ensuite par l'utilisateur** : Alpha Doshaguma, 6 étoiles, agressivité 5. Gypceros, 4 étoiles, agressivité 4. Les étoiles du Gypceros n'ont pas été ajoutées à son journal.

**Agressivité : emplacement inconnu.** Dans la copie du Doshaguma, la structure qui contient le monstre, son rôle et son niveau est suivie d'un nombre. Il vaut 1 dans le bloc relié à la quête (+0x20, puis +0x10, puis +0x1C), et 5 dans deux blocs voisins que rien ne désigne. Un seul exemple ne permet pas de conclure.

## 28 décembre 2026, étoiles et agressivité des investigations

**Testé** avec les fiches du jeu (captures de l'utilisateur) :

| | Tempered Doshaguma | Gypceros |
| --- | --- | --- |
| Étoiles, fiche et lecture | 6 | 4 |
| Losanges violets, fiche et lecture | 5 | 4 |
| Multiplicateur de PV lu à côté | 4,75 | 3,22 |
| PV de base (mhdb-wilds-data) | 4800 | 4200 |
| PV max lus en solo | 23712 | 14064,96 |

- PV max = PV de base x multiplicateur x 1,04 pour les deux. L'origine du 1,04 est inconnue.
- Le programme a affiché « origin 4, level 4, strength 4 » en direct pour le Gypceros. Pour le Doshaguma, les étoiles sont dans le journal, et l'agressivité a été lue par l'outil de recherche, pas par le programme.
- Les PV d'une même investigation sont identiques d'un essai à l'autre (deux départs du Doshaguma, deux du Gypceros).
- Abandons du Doshaguma et du Gypceros enregistrés.

**Chemins, relevés par nous, absents de HunterPie**
- Étoiles : quête +0x20, puis octet à +0x7E.
- Agressivité : quête +0x20, +0x10, +0x88, puis entier à +0x88. Multiplicateur de PV : nombre à +0x78 du même bloc.

**Inconnu** : le nom anglais que le jeu donne à l'agressivité (« strength » est notre mot), et la lecture pour une investigation avec plusieurs monstres.

**Règle du PB** : les étoiles et l'agressivité séparent les PB des investigations, car elles changent les PV du monstre.

## Bilan de la phase 1 (28 décembre 2026)

**Confirmé par l'utilisateur** : le temps affiché par le jeu à la fin de la quête coïncide avec celui du programme. Il n'a pas précisé pour quelle chasse.

| Critère du cahier des charges | Résultat |
| --- | --- |
| 3 chasses solo complètes, avec 4 temps et sans faux palier | Rempli : deux fois la quête 93, une investigation |
| Monstre, arme et PV comme en jeu et dans HunterPie | Confirmé pour la chasse 2 (Ajarakan, Dual Blades) |
| Temps comme en jeu | Confirmé |
| Abandon noté comme abandon | Rempli : 3 abandons |

**Pas testé en jeu** : capture, échec, quête relancée, plusieurs monstres, plusieurs joueurs, temps comparé à HunterPie. Le nom Gypceros de la troisième chasse vient de l'utilisateur, ses PV n'ont pas été comparés à HunterPie.
