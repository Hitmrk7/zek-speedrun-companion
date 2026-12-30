# Le serveur des comptes

**État : en ligne depuis le 30 décembre 2026**, sur le compte Cloudflare de l'utilisateur (zekk9). `https://zek-companion.hunting-companion.workers.dev`

Vérifié en ligne le même jour : vraie connexion Discord avec la version d'essai 1.1.1, et 16 runs reçues. Pas encore vérifié : deux appareils, les amis et un vrai message de record sur ce serveur.

## Ancien serveur

`https://zek-companion.galadeuxfois.workers.dev`, chez un ami de l'utilisateur, sert aux versions 1.1.0 et plus anciennes. Il doit rester en marche jusqu'à ce que tout le monde soit passé à la 1.1.1.

Les deux serveurs ne se parlent pas. Après la mise à jour, il faut se reconnecter une fois : le logiciel renvoie alors les runs et les notes de l'appareil. Les amis sont à rajouter, avec de nouveaux codes.

## Fichiers

- `server/worker.js` : tout le serveur, sans dépendance
- `server/schema.sql` : les tables
- `server/local.mjs` : le même serveur sur ce PC, avec un faux Discord
- `server/test.mjs` : les tests

## Mise en place, une seule fois

Les noms des boutons peuvent avoir changé. L'utilisateur crée les deux comptes lui-même.

1. **Cloudflare**, https://dash.cloudflare.com : créer un compte gratuit.
2. **Base** : « D1 SQL database », « Create Database », nom `zek-companion`. Dans « Console », coller `server/schema.sql` et exécuter.
3. **Serveur** : « Workers & Pages », « Create application », « Start with Hello World », nom `zek-companion`. Remplacer le code par `server/worker.js` et déployer. Noter l'adresse en `workers.dev`.
4. **Discord**, https://discord.com/developers/applications : créer une application « Hunting Companion ». Dans « OAuth2 », ajouter l'adresse de retour : l'adresse du serveur suivie de `/callback`.
5. **Réglages du serveur** chez Cloudflare :
   - liaison D1 nommée `DB` vers la base (le nom ne se modifie pas ensuite : il faut la supprimer et la refaire) ;
   - variable `DISCORD_CLIENT_ID` : l'identifiant de l'application Discord ;
   - secret `DISCORD_CLIENT_SECRET` : son secret. L'utilisateur le colle lui-même chez Cloudflare, jamais ailleurs.
6. **Logiciel** : mettre l'adresse du serveur, sans barre à la fin, dans `SERVER` (`crates/app/src/account.rs`).
7. Tester sur deux vrais appareils avant de publier.

## Mettre à jour

1. Si `server/schema.sql` a changé : dans « Console » de la base D1, le recoller et exécuter, **sans les commentaires**. La console met tout sur une ligne, et le premier `--` annule la suite. Les tables qui existent ne sont pas touchées.
2. Remplacer le code du serveur par `server/worker.js` et déployer.

L'éditeur de Cloudflare signale une erreur de type sur `URLSearchParams` : elle n'empêche rien.

## Annoncer les records et les runs sur Discord

**Réglé en ligne le 30 décembre 2026**, pas encore vu avec un vrai record. Pour le refaire, dans cet ordre :

1. **Lien du salon** (webhook), par quelqu'un qui gère le serveur Discord : réglages du salon, « Intégrations », « Webhooks », « Nouveau webhook », puis « Copier l'URL du webhook ». Ce lien permet d'écrire dans le salon : il ne va que chez Cloudflare, jamais dans le projet.
2. **Base** : dans « Console » de la base D1, exécuter cette ligne :
   ```sql
   CREATE TABLE IF NOT EXISTS records (user_id TEXT NOT NULL, run_id TEXT NOT NULL, quest TEXT NOT NULL, players INTEGER NOT NULL, final_ms INTEGER NOT NULL, posted_at INTEGER NOT NULL, PRIMARY KEY (user_id, run_id));
   ```
3. **Code** : remplacer celui du serveur par `server/worker.js` et déployer. Toujours après l'étape 2 : sans la table, « Delete account » ne marche plus.
4. **Réglages du serveur** :
   - secret `DISCORD_WEBHOOK` : le lien de l'étape 1 ;
   - variable `RECORDS_GROUP` : le code ami d'une personne du groupe. Seuls elle et ses amis acceptés sont annoncés, pas les autres utilisateurs du logiciel.

Pour changer de salon, remplacer le secret. Pour arrêter, l'effacer. Sans ces réglages, tout le reste marche normalement.

**Run postée à la main** (« Post on Discord », depuis la 1.2.0) : mêmes réglages et même groupe, 30 par jour et par compte, une minute entre deux envois de la même run. Elle utilise la table `records`, avec `shared:` devant l'identifiant : aucun changement de base. Un serveur plus ancien répond « Not found. » : il faut y remettre `server/worker.js`.

**Forme du message** : tout est écrit par `server/worker.js`, donc la changer ne demande pas de nouvelle version du logiciel. Le temps en grand, la photo Discord de la personne, puis l'arme, l'équipe et l'ancien record ou le DPS. Une run postée à la main montre aussi ses paliers en barres. Or pour un record ou un PB, rouge pour une réussite, gris pour un échec.

Le serveur n'annonce pas deux fois la même chasse, ni plus de 30 records par jour et par compte. Il garde chaque annonce 2 jours. Chaque message tague la personne qui a fait la run et, pour un record, l'ami qui le détenait. Eux seuls sont prévenus : jamais `@everyone`, ni un nom écrit dans une quête. Si une personne taguée n'est pas sur ce serveur Discord, son tag peut s'afficher mal ; son nom reste écrit dans le cadre.

## Limites

- Offre gratuite de Cloudflare, vérifiée le 29 décembre 2026 : 100 000 demandes et 100 000 lignes écrites par jour, 500 Mo par base. Un logiciel ouvert fait environ 30 demandes par heure.
- Par compte : 30 Mo de runs compressées. Les runs de plus restent sur l'appareil, et le logiciel le dit.
- Changer le secret Discord annule seulement les connexions en cours dans un navigateur.

## Sécurité

- Les runs d'un compte ne sont données à un autre que si l'amitié est acceptée, vérifié à chaque demande.
- Le serveur garde l'empreinte de la clé de connexion, pas la clé. À part les amis acceptés, chaque demande ne voit que les données de son propre compte.
- Discord renvoie toujours le navigateur vers l'appareil qui a commencé la connexion (`127.0.0.1`), avec un code de 2 minutes inutilisable sans le secret resté dans le logiciel.
- L'accès donné par Discord sert une fois, pour lire identifiant, pseudo et photo, puis il est oublié.

## Essayer sur le PC

`node server/local.mjs` (avec `GROUP`, un code ami, il affiche aussi les messages destinés à Discord), puis lancer la version d'essai avec `ZEK_SERVER=http://127.0.0.1:8787` et un dossier d'essai dans `ZEK_LOGS`.
