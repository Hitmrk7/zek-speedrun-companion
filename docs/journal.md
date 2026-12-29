# Journal des chasses

`logs/` contient aussi `notes.json` et `settings.json`, écrits par le logiciel.

Chaque run crée un fichier dans `logs/`, nommé avec la date, l'heure et la quête. Une ligne = un événement, au format JSON.

- `run_started`, `state`, `weapon`, `players`, `equipment`, `target_found`, `health`, `split` : ce qui se passe pendant la chasse
- `run_finished` : le résumé complet, toujours en dernière ligne. C'est lui qui sert au calcul du PB.

Tous les temps viennent du chrono du jeu, en millisecondes. Le jeu est lu environ toutes les 20 ms.

## Choix faits

- **Temps final** (`final_ms`) : la mort ou la capture (`kill_ms`). Le chrono de fin de quête (`official_ms`) est noté à part, et ne sert que si la mort n'a pas été vue.
- **Palier** : confirmé par deux lectures de suite, mais daté de la première.
- **Palier manqué** : s'il est franchi sans être observé (programme lancé en cours de chasse, plus d'une seconde sans lecture), il reste vide au lieu d'être approximatif.
- **Gogmazios** : le début des phases 2 et 3 est dans `phases`, avec les dégâts à ces instants. Les paliers 75, 50 et 25 % restent aussi dans le fichier, pour les versions d'avant. Un journal sans `phases` est complété à la lecture avec ses lignes `health`, sans modifier le fichier.
- **Mort non signalée** : si la quête est réussie et que les PV sont à zéro, le monstre est compté mort à la dernière lecture.
- **Capture** : un palier jamais atteint reste vide.
- **Changement d'arme** : l'arme en main au départ compte pour le PB. Toutes les armes utilisées sont notées.
- **Joueurs** : le plus grand nombre vu pendant la run.
- **Plusieurs monstres** : chaque monstre garde ses paliers. Le temps final est celui du dernier.
- **« Proof of a Hero »** (579) : en plus, `first_hit` garde l'instant du premier coup reçu par chaque monstre, et les dégâts du joueur à cet instant. Il reste vide si le monstre était déjà blessé quand il a été vu. Un journal sans `first_hit` est complété à la lecture avec ses lignes `health`.
- **Équipement** : celui du départ est enregistré avec les identifiants bruts du jeu (voir `equipement.md`). Un changement en cours de run est noté dans le journal.
- **Enquêtes** : reconnues par leur origine (4). Le monstre, sa variante, les étoiles (`quest_level`) et l'agressivité (`quest_strength`, les losanges violets de la fiche) remplacent l'identifiant de quête. S'il manque les étoiles ou l'agressivité, l'enquête est enregistrée mais n'est comparée à aucun PB : c'est le cas de celles enregistrées avant cet ajout.
