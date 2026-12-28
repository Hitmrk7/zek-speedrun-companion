# Bilan des tests (phases 0, 1 et 2)

28 décembre 2026, version du jeu 1.43.0.0.

**Conclusion : le projet est faisable, je recommande de continuer.** Tout ce qu'il faut pour chronométrer une chasse solo se lit, sans rien modifier dans le jeu. Le principal point faible est la dépendance aux mises à jour du jeu.

## Tableau

- **Fiabilité** : *bonne* = vérifiée en jeu, *moyenne* = vérifiée sur un ou deux exemples, *non testée* = codée mais jamais vue en jeu.
- **Risque après un patch** : c'est une estimation, aucun patch n'est sorti pendant les tests.

### Pendant la chasse

| Donnée | Statut | Fiabilité | Risque après un patch |
| --- | --- | --- | --- |
| État : en quête, réussie, abandonnée | lue | bonne | élevé |
| Quête échouée, quête relancée | partielle | non testée | élevé |
| Numéro de la quête | lue | bonne | élevé |
| Temps officiel | lue | bonne : identique au temps affiché par le jeu | élevé |
| Monstre et variante | lue | bonne pour les monstres vus ; Alpha et Tempered vus une fois | élevé |
| PV actuels et PV max | lue (déchiffrés, avec ton accord) | bonne : identiques à HunterPie sur une chasse | très élevé : dépend aussi du chiffrement |
| Mort du monstre | lue | bonne | élevé |
| Capture | partielle | non testée | élevé |
| Type d'arme | lue | bonne | élevé |
| Nombre de joueurs | lue | bonne en solo, non testée à plusieurs | élevé |
| Quête avec plusieurs monstres | partielle | non testée | élevé |
| Étoiles et agressivité d'une investigation | lue | moyenne : deux investigations | très élevé : emplacements trouvés par nous |

### Paliers et PB

| Donnée | Statut | Fiabilité | Risque après un patch |
| --- | --- | --- | --- |
| Paliers 75 %, 50 %, 25 %, End | lue (calculés) | bonne : 3 chasses recalculées à part, aucun faux palier | faible : suit les PV |
| Comparaison au PB | lue (calculée) | moyenne : une run plus lente vue en jeu, un PB battu testé seulement avec des données simulées | aucun |

### Équipement

| Donnée | Statut | Fiabilité | Risque après un patch |
| --- | --- | --- | --- |
| Deux armes, 5 armures, charm | lue | bonne : identiques aux captures | très élevé : emplacements trouvés par nous |
| Jewels | lue | bonne : identiques aux captures | très élevé |
| Skills d'un charm aléatoire | lue | moyenne : un charm confirmé par une capture de sa fiche | très élevé |
| Skills actifs et niveaux | partielle : calculés, pas lus dans le jeu | moyenne : un équipement, tout est identique au jeu | faible : suit l'équipement et la base |
| Bonus de set et de groupe d'une arme Artian | lue | moyenne : une arme | très élevé |
| Cinq renforcements d'une arme Artian | partielle : numéros lus, noms inconnus | non vérifiée | très élevé |
| Équipement prêté en arène | impossible pour l'instant | aucune : rien n'est enregistré | sans objet |

### Noms, effets et icônes

| Donnée | Statut | Fiabilité | Risque après un patch |
| --- | --- | --- | --- |
| Noms et effets anglais | lue (base locale) | bonne : 18 noms sur 18 retrouvés | moyen : le nouveau contenu manque jusqu'à la mise à jour de la base |
| Noms des quêtes | partielle : 97 sur 216 sans numéro | bonne pour les autres | moyen |
| Icônes | lue : échantillon de 17, validé par l'utilisateur | bonne | moyen : à réextraire pour le nouveau contenu |

## Critères demandés

**Phase 1**
- 3 chasses solo complètes, 4 temps à chaque fois, sans faux palier : **rempli**.
- Abandon noté comme abandon : **rempli**.
- Monstre, PV, arme et temps identiques au jeu et à HunterPie : **rempli en partie**. Les PV ont été comparés à HunterPie pour une chasse sur trois. Le temps a été comparé au jeu, pas à HunterPie.

**Phase 2**
- Chaque élément de l'équipement relié à son nom et à son effet : **rempli, sauf les cinq renforcements Artian**.
- Échantillon d'icônes validé : **rempli**.

Tests automatiques : 66 réussis, aucun échec.

## Ce qu'il faut savoir avant de décider

1. **Après chaque patch du jeu, l'outil s'arrête de lire.** C'est voulu : il refuse une version inconnue pour ne pas enregistrer de fausses données. Il faut attendre les adresses de HunterPie pour la nouvelle version. Si le patch déplace l'équipement ou les étoiles d'investigation, il faut les retrouver nous-mêmes.
2. **Les PV max varient pour une même quête** : 7238, 7389 et 7691 PV pour la quête 93, soit jusqu'à 6 % d'écart. La cause est inconnue. Deux temps ne sont donc pas toujours comparables à égalité.
3. **Partage** : la base est sous licence GPL-3.0 et les images sont à Capcom. Pour un usage personnel, rien à faire. Avant tout partage, il faudra revoir ces droits.

## Recommandation : on continue

- **Garder l'approche actuelle** : lecture seule, adresses de HunterPie, base locale en anglais.
- **Commencer par l'overlay en solo** : temps, PV, paliers et écart au PB. C'est la partie la mieux vérifiée.
- **Ajouter ensuite les fiches de run** avec l'équipement. Si sa lecture casse après un patch, le chrono doit continuer sans elle.
- **Afficher les PV max sur chaque run**, pour voir quand deux temps ne sont pas comparables.
- **Tester au fil de tes chasses** : une capture, un échec, une quête relancée, une quête à deux monstres, une chasse à plusieurs.
- **Laisser de côté pour l'instant** : les noms des renforcements Artian et l'équipement d'arène.
