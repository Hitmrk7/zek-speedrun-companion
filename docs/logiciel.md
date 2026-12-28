# Le logiciel

## Ouvrir

Le logiciel s'installe avec `Zek-Speedrun-Companion-…-setup.exe` et s'ouvre depuis le bureau ou le menu Démarrer. Laisse-le ouvert pendant que tu joues : il enregistre les runs tout seul. Fermer sa fenêtre ferme aussi l'overlay et arrête l'enregistrement.

- Un seul programme enregistre à la fois : ferme `read-test` avant.
- L'animation d'ouverture se passe avec un clic, Échap ou Espace.

## Mises à jour

- Une recherche à chaque ouverture. S'il y a une nouvelle version, le logiciel demande avant de l'installer.
- « Options » permet de vérifier et d'installer plus tard. Pendant une quête, l'installation est refusée pour ne pas perdre la run.
- Chaque installateur est signé, numéro de version compris. Le logiciel refuse un fichier dont la signature est fausse.

## Fenêtre principale

- **Liste** : à gauche, les monstres ou les quêtes déjà joués. En haut, les filtres par arme, nombre de joueurs et résultat. Un clic sur un titre de colonne trie, un second clic inverse.
- **Fiche** : un clic sur une run montre le temps et les paliers au milieu, puis la liste de l'équipement avec les jewels, et une note enregistrée automatiquement. L'effet d'un jewel ou les skills d'une pièce s'affichent au passage de la souris. L'écart par segment et les skills actifs sont dans deux parties à déplier.
- **Emplacements vides** : non affichés. La lecture ne fait pas la différence entre un emplacement vide et une pièce qui n'en a pas.
- **Best possible time** : somme du meilleur temps de chaque segment, toutes runs comparables confondues. Ce n'est pas la colonne PB, qui vient toujours d'une seule run.

## Overlay

- C'est une fenêtre Windows posée au-dessus du jeu. Rien n'est ajouté dans le jeu.
- Il apparaît au départ d'une quête et reste 30 secondes après la fin.
- Le bouton « Overlay » règle l'affichage, le mode compact, la taille et la position.
- En vert ou rouge : l'écart au dernier palier. Si le PB aurait déjà franchi le palier suivant, le retard s'affiche sans attendre.
- Plusieurs monstres : les paliers sont ceux du premier encore vivant.
- Si le jeu est en plein écran exclusif, Windows peut le cacher : il faut alors le mode fenêtré sans bordure.

## Écrans

Le visuel vient du logo et de l'animation d'ouverture : encre noire, blanc cassé, une touche de rouge, formes en biais. Sur la fiche d'une run, « Back », la touche Échap ou le bouton retour de la souris ramènent à la liste.

L'overlay et la fenêtre principale s'adaptent au 1080p, au 1440p et au 4K. Le réglage de taille de l'overlay s'ajoute à cette adaptation.

Sur une console portable (MSI Claw et autres), Windows peut étirer toutes les fenêtres sur l'écran entier. L'overlay garde alors sa taille et sa place, le reste de sa fenêtre est transparent. Pour le déplacer : « Move overlay », puis glisse-le à la souris ou au doigt ; quand sa fenêtre est étirée, le lâcher termine le déplacement.

## Où sont les données

- Logiciel installé : `%APPDATA%\perso.zek-speedrun-companion\logs\`. Une mise à jour ou une désinstallation ne les efface pas, sauf si on coche la case qui le demande.
- Version d'essai et `read-test` : `logs/` dans le projet, ignoré par Git.

Il y a un fichier par run, plus `notes.json` et `settings.json`.

## Fabriquer une nouvelle version

1. Une seule fois : `npm install` dans `tools/release/`, et `python tools/icons/make_icons.py` pour les icônes (voir `icones.md`).
2. Augmenter `version` dans `Cargo.toml`.
3. `node tools/release/build.mjs` : l'installateur et `latest.json` arrivent dans `dist/`.
4. Publier ces deux fichiers sur GitHub dans une version nommée `v` suivi du numéro.

**Clé de signature :** `zek-speedrun-companion.key`, dans le dossier `.tauri` de l'utilisateur Windows. Elle ne doit jamais être publiée. Si elle est perdue, les logiciels déjà installés ne pourront plus se mettre à jour : il faut en garder une copie.

La version d'essai (`cargo run -p zek-speedrun-companion`) accepte `ZEK_LOGS` (autre dossier de runs) et `ZEK_SIMULATE=1` (fausse chasse). Toujours les utiliser ensemble, pour ne pas ajouter une fausse run aux vraies.

## État au 28 décembre 2026

- **Testé avec une fausse chasse** : liste, filtres, tri, fiche, comparaison, note, overlay dans ses quatre couleurs, mode compact, déplacement, réouverture. L'overlay laisse passer la souris et ne prend pas le clavier.
- **Pas encore testé** : l'overlay au-dessus du jeu, une vraie chasse enregistrée par ce logiciel, une quête à plusieurs monstres.
