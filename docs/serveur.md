# Le serveur des comptes

**État : en ligne depuis le 29 décembre 2026.** `https://zek-companion.galadeuxfois.workers.dev`

Vérifié en ligne : la page, la lecture de la base, le renvoi vers Discord, le refus d'une fausse clé. Vérifié par l'utilisateur le même jour, avec la version d'essai 0.5.0 : vraie connexion Discord et synchronisation entre son PC et sa MSI Claw.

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

## Mettre à jour pour les amis

**Fait en ligne le 29 décembre 2026**, par l'utilisateur. Vérifié : nouvelle page « What is kept », renvoi vers Discord, refus d'une fausse clé. La page d'accueil porte aussi le nom « Hunting Companion » depuis le même jour. Les étapes, dans cet ordre :

1. Dans « Console » de la base D1, recoller `server/schema.sql` et exécuter, **sans les commentaires** : la console met tout sur une ligne, et le premier `--` annule la suite. Il ajoute les tables `friend_codes` et `friends` sans toucher aux autres.
2. Remplacer le code du serveur par `server/worker.js` et déployer.

Les logiciels déjà installés continuent de marcher. Sans cette mise à jour, « Friends » et « Leaderboard » affichent une erreur.

## Annoncer les records sur Discord

**Pas encore fait en ligne.** Dans cet ordre :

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

Le serveur n'annonce pas deux fois la même chasse, ni plus de 30 records par jour et par compte. Il garde chaque annonce 2 jours. Les messages ne peuvent notifier personne.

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
