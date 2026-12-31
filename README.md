# Hunting Companion

Chrono, paliers et journal de runs pour Monster Hunter Wilds, sous Windows. L'interface est en anglais.

- **Overlay** : temps à 75 %, 50 %, 25 % et à la fin (à chaque phase pour Gogmazios), comparés au record, avec l'avance ou le retard en direct.
- **Barre de vie des monstres** : PV, seuil de capture, endurance, rage, faiblesses, altérations et parties (les parties peuvent être masquées).
- **DPS meter** : dégâts, dégâts par seconde, pourcentage et statistiques de chaque chasseur du groupe, et uptime de l'utilisateur (temps passé à taper).
- **Hitzones** : les parties du monstre combattu, de la plus fragile à la plus résistante pour l'arme en main. À cocher.
- **Drops** : les objets du monstre combattu et leur taux, selon leur origine. À cocher.
- Chaque élément se coche, se déplace, se redimensionne et se rend plus ou moins transparent dans « Options ». Une seule case les cache tous ; les runs s'enregistrent quand même.
- **Accueil** : dernière run, PB à battre, progression et semaine en un coup d'œil.
- **Journal** : toutes les runs, filtrées par monstre, quête, arme, nombre de joueurs et résultat.
- **Fiche de run** : temps, DPS et uptime du joueur, moyens et par segment, équipement, jewels et skills, comparés à une autre run, à soi ou d'un ami.
- **Compte facultatif** : on se connecte avec Discord et on retrouve ses runs, ses PB et ses notes sur tous ses appareils, avec une page de profil.
- **Amis et classement** : on s'ajoute avec un code ami, on visite le profil de l'autre, et un classement compare les meilleurs temps sur les mêmes chasses.
- **Records du groupe** : une notification dans le logiciel et par-dessus le jeu quand quelqu'un bat le meilleur temps du groupe, et un message sur le salon Discord du groupe s'il est réglé. Un bouton y poste aussi n'importe laquelle de ses runs.
- **Avec le jeu** : le logiciel s'ouvre tout seul quand Wilds se lance, et un bouton « Launch Wilds » lance le jeu.

## Installer

1. Télécharge `Hunting-Companion-…-setup.exe` dans la [dernière version](https://github.com/Hitmrk7/zek-speedrun-companion/releases/latest).
2. Lance-le. Windows peut afficher « Windows a protégé votre ordinateur », car le programme n'a pas de certificat payant : « Informations complémentaires », puis « Exécuter quand même ».
3. Mets le jeu en fenêtré sans bordure pour voir l'overlay.

Le logiciel cherche les mises à jour à l'ouverture et demande avant d'installer. On peut aussi le faire dans « Options ».

Pour s'ouvrir avec le jeu, une petite partie du logiciel, sans fenêtre, démarre avec Windows. La case « Open the app when Wilds starts » dans « Options » l'enlève.

## Ce que fait le logiciel, et ce qu'il ne fait pas

- Il **lit** la mémoire du jeu, avec les droits minimaux de lecture. Il n'écrit rien, n'injecte rien et ne modifie aucun fichier du jeu.
- Il lit les PV des monstres et la vie de leurs parties, que le jeu garde chiffrés, comme le fait HunterPie.
- Pour le DPS meter, il lit comme HunterPie le pseudo, le rang, l'arme, les dégâts et les statistiques d'arme des joueurs du groupe, dont une partie est chiffrée. C'est seulement affiché : rien sur les autres joueurs n'est enregistré ni envoyé, ni même lu si le DPS meter est décoché.
- Pour s'ouvrir avec le jeu, il regarde toutes les 2 secondes la liste des programmes ouverts, sans toucher au jeu.
- Les dégâts du joueur lui-même sont toujours lus pendant une quête, et enregistrés avec sa run.
- Sans compte, il ne se connecte qu'à GitHub, pour les mises à jour, et les runs restent sur l'appareil.
- Avec un compte, il envoie au serveur du projet les runs et les notes de l'utilisateur, le nom de ses appareils, son identifiant, son pseudo et sa photo Discord. Rien sur les autres chasseurs, sauf leur nombre. Seuls les amis acceptés voient son pseudo, sa photo et ses runs, avec les temps, les dégâts et l'équipement, jamais ses notes ni ses appareils. Si un salon Discord est réglé pour son groupe, ses records y sont annoncés avec son pseudo, sa photo, la quête, l'arme et le temps ; une case dans « Options » l'empêche. Une run postée avec son bouton montre en plus les paliers, le DPS et le résultat. « Delete account » efface tout du serveur, mais pas les messages déjà écrits sur Discord.
- Il ne marche qu'avec les versions du jeu qu'il connaît. Après une mise à jour du jeu, il faut attendre une nouvelle version du logiciel.

Un outil qui lit la mémoire d'un jeu n'est pas approuvé par Capcom. Chacun l'utilise à ses propres risques.

## Fabriquer

Voir [docs/logiciel.md](docs/logiciel.md).

## Licence

Le code est sous [GPL-3.0](LICENSE). Les projets utilisés sont dans [THIRD_PARTY.md](THIRD_PARTY.md).

Projet de fan, sans lien avec Capcom. Monster Hunter Wilds et ses images appartiennent à Capcom et ne sont pas couverts par la licence du code.
