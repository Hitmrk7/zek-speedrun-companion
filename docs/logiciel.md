# Le logiciel

## Ouvrir

Le logiciel s'installe avec `Hunting-Companion-…-setup.exe` et s'ouvre depuis le bureau ou le menu Démarrer. Laisse-le ouvert pendant que tu joues : il enregistre les runs tout seul. Fermer sa fenêtre ferme aussi l'overlay et arrête l'enregistrement.

- **Avec le jeu** : quand Wilds se lance, le logiciel s'ouvre réduit dans la barre des tâches, sans prendre le clavier. S'il est déjà ouvert, rien ne bouge. Si tu le fermes pendant que tu joues, il reste fermé jusqu'au prochain lancement du jeu.
- **« Launch Wilds »**, au-dessus de « Options » : lance le jeu avec Steam. Caché quand le jeu est ouvert.

- Un seul programme enregistre à la fois : ferme `read-test` avant.
- L'animation d'ouverture se passe avec un clic, Échap ou Espace.

### Comment il s'ouvre avec le jeu

Dans `launch.rs`. Un veilleur, le même programme avec `--watch` et sans fenêtre, démarre avec Windows (clé `Run` de l'utilisateur, au nom de « Hunting Companion »). Il cherche `MonsterHunterWilds.exe` dans la liste des programmes toutes les 2 secondes, sans ouvrir le jeu, et lance le logiciel avec `--with-game`.

- La case « Open the app when Wilds starts » (cochée au départ) enlève la clé : le veilleur le voit et s'arrête.
- L'installateur et le désinstalleur enlèvent aussi la clé et attendent 3 secondes, sinon le veilleur bloquerait le remplacement du programme (`installer.nsh`).
- Une version d'essai ne s'inscrit jamais : il faut un `uninstall.exe` à côté du programme.

## Mises à jour

- Une recherche à chaque ouverture. S'il y a une nouvelle version, une fenêtre le dit : « Update now » télécharge, installe et rouvre le logiciel, « Not now » laisse pour plus tard. Sans Internet, le logiciel s'ouvre normalement.
- « Options » permet de vérifier et d'installer plus tard. Pendant une quête, l'installation est refusée pour ne pas perdre la run.
- Chaque installateur est signé, numéro de version compris. Le logiciel refuse un fichier dont la signature est fausse.

## Fenêtre principale

- **Accueil** : la page d'ouverture, et le bouton « Home » en haut à gauche. Côté logiciel : `home.rs` et `ui/home.js`.
  - *Last run* : la dernière run, comparée au PB.
  - *PBs to beat* : jusqu'à trois PB, ceux où refaire ses meilleurs segments ferait gagner le plus, avec le segment à travailler. Un gain de moins d'une seconde n'est pas proposé.
  - *Progress* : les 40 dernières runs réussies de la catégorie la plus jouée. En or, celles qui étaient un nouveau PB.
  - *Last 7 days* : runs, nouveaux PB et temps en quête, aujourd'hui compris. Une première run réussie compte comme un nouveau PB.
  - *Show overlays on the game* : les mêmes cases que dans « Options ».
- **Liste** : à gauche, les monstres ou les quêtes déjà joués. En haut, les filtres par arme, nombre de joueurs et résultat. Au démarrage, seules les runs réussies sont montrées (« Cleared ») ; « All results » montre aussi les autres. Un clic sur un titre de colonne trie, un second clic inverse.
- **Fiche** : un clic sur une run montre le temps et les paliers au milieu, puis la liste de l'équipement avec les jewels, et une note enregistrée automatiquement. En haut à droite, « Your average DPS » et les dégâts totaux ; dans le tableau des paliers, « Segment DPS ». L'effet d'un jewel ou les skills d'une pièce s'affichent au passage de la souris. L'écart par segment et les skills actifs sont dans deux parties à déplier.
- **Compare to** : ses propres runs de la même catégorie, puis « Your friends » (depuis la 1.4.0) : la meilleure run réussie de chaque ami, une par arme, sur la même quête, avec les mêmes monstres et le même nombre de joueurs. Une chasse faite ensemble n'y est pas, les temps sont les mêmes. Le PB reste choisi à l'ouverture ; sans autre run à soi, c'est l'ami le plus rapide. L'écart par segment et « Show changes » (équipement et skills) suivent ce choix. Sur la page d'un ami, l'utilisateur est aussi dans la liste. Règle dans `rivals`, `crates/app/src/view.rs`.
- **Post on Discord** : sous le temps, sur ses propres runs, quel que soit le résultat. Poste la run sur le salon du groupe : temps, paliers, monstres, arme, nombre de joueurs et DPS. Il faut un compte, faire partie du groupe du salon, et que la run soit déjà sur le serveur. La même run peut être repostée après une minute.
- **Your average DPS** : seulement le joueur local, du premier coup à la mort ou la capture du dernier monstre. Le DPS meter compte aussi l'écran de fin : son chiffre peut finir un peu plus bas. Lu même si le DPS meter est décoché. Les runs d'avant cet ajout n'en ont pas.
- **Your uptime** (depuis la 1.3.0) : part du temps passée à taper, du premier coup à la mort ou la capture du dernier monstre. Un coup se voit à la hausse des dégâts, lus toutes les 0,1 seconde ; après lui, le joueur reste « actif » 3 secondes, puis l'uptime baisse jusqu'au coup suivant. La colonne « Uptime » donne le même chiffre par segment. Seulement sur ses propres runs, pas sur la page d'un ami. Vide pour les runs d'avant, ou si le logiciel a été lancé après le premier coup. Une quête de terrain part d'un coup donné au monstre : il compte comme le premier. Un poison ou une explosion compte si le jeu l'ajoute aux dégâts du joueur. Règle et délai dans `crates/game-reader/src/activity.rs`.
- **Segment DPS** : dégâts par seconde depuis le palier d'avant, donc 100 à 75 % sur la première ligne, comptés depuis le premier coup. Un tiret si le segment dure moins d'une seconde ou si les dégâts n'ont pas pu être lus autour du palier. Avec plusieurs monstres, tous les dégâts du moment comptent, pas seulement ceux sur ce monstre.
- **Emplacements vides** : non affichés. La lecture ne fait pas la différence entre un emplacement vide et une pièce qui n'en a pas.
- **Gogmazios** : trois segments, un par phase, au lieu de 75, 50 et 25 %. Phase 2 à 87 % (356 700 PV), phase 3 à 46,5 % (190 650 PV). Les PV sont les mêmes seul ou à quatre. Pour les runs d'avant ce changement, les temps sont retrouvés dans les PV du journal ; le DPS d'un segment reste vide si les dégâts n'ont pas été lus à ce moment.
- **Proof of a Hero** : un seul chrono, celui de la quête, et un palier à la mort de chaque monstre. Le monstre suivant arrive avant la mort du précédent (vers 20 % de PV dans la chasse du 29 décembre 2026) : ça ne change rien aux temps. Le DPS d'une ligne compte tous les dégâts du joueur depuis la mort d'avant. Si deux monstres meurent dans l'autre sens, les lignes suivent l'ordre des morts, et la deuxième mort se compare à la deuxième du PB.
- **Best possible time** : somme du meilleur temps de chaque segment, toutes runs comparables confondues. Ce n'est pas la colonne PB, qui vient toujours d'une seule run.

## Nom et logo

Le logiciel s'appelle « Hunting Companion » depuis la 0.8.0 (avant : « Zek Speedrun Companion »).

- **À côté du logo**, dans la fenêtre et dans l'animation d'ouverture : le pseudo du compte. Sans compte : « Hunting Companion ». Un pseudo long est écrit plus petit, puis coupé. Côté logiciel : `ui/brand.js` et `ui/intro.js`.
- **Gardent l'ancien nom exprès** : l'identifiant `perso.zek-speedrun-companion` (il décide du dossier des runs), le dépôt GitHub (adresse des mises à jour), l'adresse du serveur, la clé de signature et le nom du programme. Les changer ferait perdre des données ou les mises à jour.
- **Mise à jour depuis l'ancien nom** : `crates/app/installer.nsh` enlève l'ancienne installation et renomme ses raccourcis. Les runs restent. Testé le 29 décembre 2026 avec un installateur d'essai lancé comme une mise à jour, sur une 0.7.0 installée.

## Compte et profil

En bas à gauche de la fenêtre. Facultatif : sans compte, aucune run ne quitte l'appareil.

- **Connexion** : « Sign in with Discord » ouvre le navigateur. Le logiciel ne voit jamais le mot de passe et ne demande pas l'adresse mail.
- **Synchronisation** : à l'ouverture, après chaque run ou note (3 secondes d'attente), puis toutes les 2 minutes. Jamais pendant une quête. Seules les runs terminées partent. Après une run, laisse le logiciel ouvert quelques secondes ; sinon elle partira à la prochaine ouverture.
- **Sans Internet** : tout reste sur l'appareil et part plus tard.
- **Note écrite sur deux appareils en même temps** : les deux textes sont gardés, l'un sous l'autre.
- **Profil** : calculé sur l'appareil à partir des runs. « Time in quests » additionne la durée de toutes les runs, même abandonnées.
- **Une seule personne par appareil** : si une autre personne se connecte, le logiciel refuse, pour ne pas mélanger les runs. « Delete account » libère l'appareil.
- **« Delete account »** efface tout du serveur. Les runs restent sur les appareils.

Le serveur est dans `server/`, sa mise en place dans `docs/serveur.md`. Côté logiciel : `account.rs` et `sync.rs`.

## Amis et classement

Il faut un compte. Les amis sont liés au profil, pas à l'appareil : on les retrouve partout où on se connecte.

- **Code ami** : 8 caractères, un par compte, affiché dans « Friends ». L'autre personne reçoit une demande et doit l'accepter. Si chacun a demandé l'autre, c'est accepté d'office.
- **Ce qu'un ami voit** : pseudo, photo, runs, temps, dégâts et équipement. Jamais les notes ni les appareils.
- **Profil d'un ami** : un clic sur son nom, puis sur une run pour sa fiche.
- **Retirer un ami** : effet immédiat des deux côtés sur le serveur. Ses runs s'effacent de l'appareil à l'échange suivant.
- **Podiums**, en haut du Leaderboard : « Freedom from Solitude », « Proof of a Hero » au milieu, et Gogmazios toutes quêtes confondues. Les trois meilleurs, une seule place par personne, avec leur temps et leur DPS moyen. Armes et nombres de joueurs sont mélangés, et les filtres n'y changent rien. Un clic ouvre la run.
- **Leaderboard** : le meilleur temps de chacun, pour la même quête, les mêmes monstres et le même nombre de joueurs. « First places » ne compte que les chasses faites par au moins deux personnes. Filtres par monstre, arme et nombre de joueurs.
- **Mise à jour** : à l'ouverture d'une de ces pages, puis avec la synchronisation. Jamais pendant une quête. Sans Internet, les dernières données reçues restent affichées.

Côté logiciel : `friends.rs`, `ui/friends.js` et `ui/leaderboard.js`.

## Records du groupe

Le groupe, c'est l'utilisateur et ses amis.

- **Record** : une réussite plus rapide que toutes les autres du groupe, pour la même quête, les mêmes monstres et le même nombre de joueurs, toutes armes confondues. Il faut un temps à battre : une première réussite n'est pas annoncée.
- **Même chasse à plusieurs** : des membres du groupe dans la même quête ne se battent pas l'un l'autre, et il n'y a qu'une notification.
- **Dans le logiciel** : une carte en bas à droite, jusqu'à ce qu'on la ferme. Un clic ouvre la run.
- **Sur le jeu** : 8 secondes à la place du chrono, avec sa taille et sa position, même s'il est décoché, sauf si tous les éléments sont cachés. Jamais pendant une quête ni pendant l'affichage du résultat, et rien si le jeu est fermé.
- **Délai** : les runs des amis arrivent toutes les 2 minutes. Un record de plus de 7 jours n'est plus annoncé, ni les anciennes runs d'un nouvel ami.
- **Discord** : le logiciel qui a fait le record prévient le serveur, qui écrit sur le salon (réglages dans `serveur.md`). Sans Internet, il réessaie pendant 24 heures.
- **Options** : « Show new group records » et « Post my records on Discord ».

Dans `records.rs` et `ui/notices.js`. Le bouton « Post on Discord » d'une run est au même endroit, et n'a pas besoin d'un record.

## Overlay

- C'est une fenêtre Windows posée au-dessus du jeu. Rien n'est ajouté dans le jeu.
- Il apparaît au départ d'une quête et reste 30 secondes après la fin.
- « Options » contient une case par élément : chrono, barre de vie, DPS meter, hitzones et drops. Chacun a sa taille, son opacité (20 à 100 %) et sa position. Décoché, il ne s'affiche jamais. Le mode compact du chrono est au même endroit.
- **« Show overlays on the game »** : décochée, rien ne s'affiche sur le jeu, notifications de records comprises. Chaque élément garde sa case pour plus tard, et les runs s'enregistrent comme d'habitude.
- En vert ou rouge : l'écart au dernier palier. Si le PB aurait déjà franchi le palier suivant, le retard s'affiche sans attendre.
- Plusieurs monstres : les paliers sont ceux du premier encore vivant.
- « Proof of a Hero » : une ligne par monstre, avec le chrono de la quête à sa mort et le DPS du joueur depuis la mort d'avant. Les monstres présents sont en rouge.
- Si le jeu est en plein écran exclusif, Windows peut le cacher : il faut alors le mode fenêtré sans bordure.

## Barre de vie des monstres

Reprise du thème HunterPie de l'utilisateur (« Mon Thème DPS ») : mêmes tailles, couleurs, police et règles d'affichage. Les textes sont en anglais.

- **Monstre verrouillé avec la caméra** : grande barre. **Sans verrouillage** : une petite carte par monstre vivant, comme dans HunterPie.
- **Capture** : repère blanc « capture » au seuil, puis vert « capturable! » quand le monstre passe dessous. Pas de repère pour un monstre qui ne se capture jamais.
- La barre est orange sous 50 % et rouge sombre sous 30 %.
- Une altération disparaît 15 secondes après son dernier changement. Celles dont HunterPie ne connaît pas le nom ne sont pas montrées.
- Elle s'affiche dès qu'un grand monstre est présent, même hors quête. Taille, position et affichage se règlent dans « Options », à part du chrono.
- **Parties** : barre bleue = avant le prochain vacillement, orange = avant la casse, rouge = avant la coupe. « ×2 » compte les casses, ou les vacillements. Toutes les parties s'affichent 15 secondes à l'arrivée du monstre, puis seulement celles qui viennent d'être touchées.
- Les parties que HunterPie ne sait pas nommer ne sont pas montrées.
- **Sans les parties** : décocher « Show monster parts » dans « Options ». Restent la barre de vie, l'endurance, la rage et les altérations.

Endurance, rage, capture, taille, altérations et ciblage sont lus en clair (`crates/game-reader/src/details.rs`). La vie des parties est chiffrée comme les PV, et lue avec l'accord de l'utilisateur (`parts.rs`). Faiblesses, types, tailles des couronnes et noms des parties viennent de HunterPie : `tools/monster-bar/make.py`.

## DPS meter

Même thème HunterPie que la barre de vie, et mêmes réglages : 360 pixels de large en 1440p, à droite de l'écran, les autres chasseurs à moitié transparents pour te mettre en avant.

- **Une ligne par chasseur**, triée par dégâts : arme, attaque, élément, affinité, nom, rang, dégâts par seconde, dégâts, part du groupe. En haut, le temps et les morts de la quête.
- **Dégâts par seconde** : comptés depuis le premier coup de chacun, recalculés toutes les demi-secondes. La flèche dit si le chiffre monte ou descend.
- **Uptime**, au milieu en haut : celui de l'utilisateur seulement, avec la même règle que sur la fiche d'une run. Comme le DPS, il compte aussi l'écran de fin et peut finir plus bas que sur la fiche.
- **Après la quête**, le résultat reste affiché jusqu'au changement de zone. Hors quête, il compte aussi dans les zones de chasse, jamais au camp ni au village.
- **Chasseurs de soutien** : sans statistiques ni rang, car le jeu ne les donne pas. HunterPie affiche un rang 100 inventé, il n'est pas repris.
- **Autres joueurs** : pseudo, rang, arme, dégâts et statistiques sont lus avec l'accord de l'utilisateur, seulement pour l'affichage. Rien sur eux n'est enregistré, et rien n'est lu si la case est décochée.

Lecture dans `crates/game-reader/src/party.rs`, calculs dans `crates/app/src/meter.rs`.

## Hitzones et drops

Deux éléments à cocher soi-même. Les chiffres viennent de la base (`base-de-donnees.md`), pas du jeu.

- **Quel monstre** : celui verrouillé avec la caméra. Sans verrouillage, le dernier montré tant qu'il est vivant, sinon une cible de la quête. Hors quête, il faut verrouiller.
- **Hitzones** : de la partie la plus fragile à la plus résistante. Le classement suit les dégâts bruts de l'arme en main (`Slash`, `Blunt` pour marteau et corne de chasse, `Pierce` pour arc et fusarbalètes), puis le meilleur élément. En orange : 45 et plus, là où « Weakness Exploit » marche. En couleur : le meilleur élément de chaque partie.
- **« Unnamed part »** : le jeu ne donne pas de nom à cette partie. Elle n'est montrée que si elle est plus fragile que toutes les autres (Gogmazios et Lagiacrus).
- **Drops** : l'objet le plus rare en premier. `Reward` : fin de quête, `Carve` : dépeçage, `Severed` : queue ou membre coupé, `Wound` : plaie détruite, `Break` : partie cassée.
- **Une fourchette, comme 3–7 %** : la fin de quête fait plusieurs tirages avec des taux différents, que la source ne sépare pas. Un tirage garanti à 100 % n'est pas montré quand il y en a d'autres.
- **Rang** : supérieur à partir de 4 étoiles, pour un monstre tempéré, ou sans quête. Les objets des plaies tempérées ne s'affichent que pour un monstre tempéré.
- **Pas montrés** : les restes trouvés sur la carte et les récompenses propres à une quête, comme les tickets.

Dans `crates/app/src/guide.rs`, `ui/hitzones.js` et `ui/drops.js`.

## Écrans

Le visuel vient du logo et de l'animation d'ouverture : encre noire, blanc cassé, une touche de rouge, formes en biais. Sur la fiche d'une run, « Back », la touche Échap ou le bouton retour de la souris ramènent à la liste.

Les éléments posés sur le jeu et la fenêtre principale s'adaptent au 1080p, au 1440p et au 4K. Le réglage de taille s'ajoute à cette adaptation.

Sur une console portable (MSI Claw et autres), Windows peut étirer toutes les fenêtres sur l'écran entier. Les éléments posés sur le jeu gardent alors leur taille et leur place, le reste de leur fenêtre est transparent. Pour les déplacer : « Move » dans « Options », puis glisse à la souris ou au doigt ; quand sa fenêtre est étirée, le lâcher termine le déplacement.

## Où sont les données

- Logiciel installé : `%APPDATA%\perso.zek-speedrun-companion\logs\`. Une mise à jour ou une désinstallation ne les efface pas, sauf si on coche la case qui le demande.
- Version d'essai et `read-test` : `logs/` dans le projet, ignoré par Git.

Il y a un fichier par run, plus `notes.json` et `settings.json`. Avec un compte : `account.json` (la clé de connexion, chiffrée par Windows) `sync.json` (ce que le serveur a déjà), `friends.json` et le dossier `friends/` (les amis et leurs runs, effacés à la déconnexion).

## Fabriquer une nouvelle version

1. Une seule fois : `npm install` dans `tools/release/`, et `python tools/icons/make_icons.py` pour les icônes (voir `icones.md`).
2. Augmenter `version` dans `Cargo.toml`.
3. `node tools/release/build.mjs` : l'installateur et `latest.json` arrivent dans `dist/`.
4. Publier ces deux fichiers sur GitHub dans une version nommée `v` suivi du numéro.

**Clé de signature :** `zek-speedrun-companion.key`, dans le dossier `.tauri` de l'utilisateur Windows. Elle ne doit jamais être publiée. Si elle est perdue, les logiciels déjà installés ne pourront plus se mettre à jour : il faut en garder une copie.

La version d'essai (`cargo run -p zek-speedrun-companion`) accepte `ZEK_LOGS` (autre dossier de runs) et `ZEK_SIMULATE=1` (fausse chasse, `gogmazios` pour un monstre à phases, ou `hero` pour quatre monstres dont deux à la fois). Toujours les utiliser ensemble, pour ne pas ajouter une fausse run aux vraies. Avec `ZEK_LOGS`, elle peut s'ouvrir à côté du logiciel installé, à condition de donner aussi un autre dossier dans `WEBVIEW2_USER_DATA_FOLDER`.

## État au 31 décembre 2026 (1.4.0)

- **Vérifié avec de vraies chasses** : 10 runs enregistrées, seul et à quatre, réussies, échouées, abandonnées et interrompues, dont deux « Proof of a Hero », une ratée et une réussie à quatre avec les quatre monstres. Pour Gogmazios, les temps par phase et la fin manquante ont été retrouvés dans ces journaux.
- **Testé avec une fausse chasse** : liste, filtres, tri, fiche, comparaison, note, overlay dans ses quatre couleurs, mode compact, déplacement, réouverture. L'overlay laisse passer la souris et ne prend pas le clavier.
- **Barre de vie** : comparée à un aperçu dessiné par le vrai HunterPie avec le même thème, et testée avec une fausse chasse, avec et sans les parties. **Pas encore testée en jeu** : endurance, rage, capture, taille, altérations, parties et ciblage sont lus comme HunterPie, mais n'ont pas été comparés à lui.
- **Records du groupe** : testés avec un serveur local, un faux Discord et une fausse chasse. Pas encore avec le vrai salon, ni par-dessus le jeu.
- **Comparaison avec les amis (1.4.0)** : testée avec un serveur local et deux faux amis, pas encore avec les vraies runs du groupe.
- **Uptime (1.3.0)** : testé avec une fausse chasse. **Pas encore vérifié en jeu** : le délai de 3 secondes est à ajuster après quelques vraies chasses.
- **Nouveautés de la 1.2.0** : opacités, case générale, hitzones, drops et « Post on Discord » testés avec une fausse chasse, un serveur local et un faux Discord. Ouverture avec le jeu testée avec un faux programme du même nom. Serveur mis à jour en ligne le même jour. **Confirmé par l'utilisateur** après installation : tout fonctionne. Les hitzones et les taux n'ont pas été comparés au guide du chasseur.
- **Pas encore vérifié en jeu** : l'overlay au-dessus du jeu, dont les phases de Gogmazios en direct ; les paliers et le DPS de « Proof of a Hero » dans l'overlay (recalculés après coup sur la vraie chasse) ; le DPS par segment, à comparer au DPS meter.
