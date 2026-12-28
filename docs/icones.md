# Icônes du jeu

Échantillon extrait le 28 décembre 2026, version du jeu 1.43.0.0. Page à regarder : `docs/apercu-icones.html` (17 icônes). Elle contient des images de Capcom, donc elle est ignorée par Git, comme `data/icons/` et `data/extracted/`.

## Où sont les icônes

- Les images sont dans les archives `re_chunk_000.pak.sub_000.pak` et leurs patchs. Les règles de découpage et la palette sont dans `re_chunk_000.pak` et ses patchs. Pour chaque fichier, le patch le plus récent gagne.
- **Monstres** : une grande image par monstre, `tex_EmIcon_<code>_IMLM4`, déjà en couleur. Le code (`EM0159_00_0`) correspond au numéro lu en mémoire (26 = Ajarakan).
- **Armes, armures, charm, jewels** : regroupés dans de grandes planches, `tex000201_0`, `_1` et `_2`. Chaque case fait 100 × 100 pixels. Le découpage est donné par `uvs000201.uvs.8` :
  - première série : objets. Les n° 56 à 59 sont les montures de jewels, tailles 1 à 4 ;
  - deuxième série : équipement. Les n° 0 à 4 sont head, chest, arms, waist, legs ; le n° 5 est le charm ; les n° 6 à 19 sont les armes.

## Couleurs

Les icônes d'équipement et de jewels sont blanches : le jeu les colore. Pour obtenir la couleur, on multiplie l'image par une couleur de `colorPreset.gcp.2` :

- **jewels** : positions 1 à 21, selon la couleur notée dans notre base ;
- **équipement** : positions 22 à 33, raretés 1 à 12.

## Ce qui est sûr et ce qui ne l'est pas

- **Validé par l'utilisateur le 28 décembre 2026** : les 17 icônes de l'échantillon, formes et couleurs.
- **Testé** : les 46 images extraites se décodent sans erreur. Les 12 noms de rareté et 17 des 21 noms de couleurs (`RARE_01`, `I_WHITE`…) correspondent à la bonne position dans la palette.
- **Supposé** : les 4 autres couleurs (sage-green, moss-green, blue-purple, dark-purple) suivent le même ordre. La multiplication donne des couleurs validées à l'œil, mais le calcul exact du jeu n'est pas connu.
- **Reconnu à l'œil** : le type d'arme de chaque icône.

## Jeu complet

Après validation de l'échantillon, `python tools/icons/make_icons.py` fabrique 398 images dans `data/icons/` : monstres, types d'arme, armures, charm et jewels, déjà colorés.

- 54 des 55 monstres de la base ont un portrait : les 34 grands et 20 petits. La Ceratonoth femelle et le Dalthydon d'élevage prennent celui de leur espèce. **Guardian Seikret n'a pas d'image à son nom.**
- Le numéro de chaque monstre et le code de son image sont dans `tools/icons/monsters.json`, tiré de `enumsmhwilds.json`.

## Refaire l'échantillon

Il faut Node.js, Python avec Pillow, et ree-pak-cli. L'outil déchiffre la table des matières des archives, en lecture seule, avec l'accord de l'utilisateur du 28 décembre 2026.

1. Extraire les fichiers de `tools/icons/sample.list` et `tools/icons/monsters.list` depuis `re_chunk_000.pak`, `re_chunk_000.pak.sub_000.pak` et leurs patchs, vers `data/extracted/`, avec un sous-dossier par archive (environ 31 Mo).
2. Lancer `python tools/icons/make_sample.py`.
