// Serveur des comptes : connexion avec Discord, runs et notes de chaque utilisateur.
// Fait pour l'offre gratuite de Cloudflare (Workers + D1). Aucune dépendance.
// Réglages attendus : DB (base D1), DISCORD_CLIENT_ID, DISCORD_CLIENT_SECRET.
// Pour poster les records et les runs : DISCORD_WEBHOOK (secret) et RECORDS_GROUP, le code ami d'une personne.
// Seuls elle et ses amis peuvent y poster.

const MINUTE = 60_000;
const PAGE = 20;
const MAX_RUN = 400_000;
const MAX_NOTE = 20_000;
const MAX_BODY = 500_000;
/** Par compte, pour qu'une seule personne ne remplisse pas les 500 Mo gratuits. */
const MAX_ACCOUNT = 30_000_000;
const RUN_ID = /^[\w-]{1,100}$/;
/** Amis et demandes envoyées, par compte. */
const MAX_FRIENDS = 100;
/** Records annoncés par jour et par compte. */
const MAX_RECORDS = 30;
/** Runs postées à la main, par jour et par compte. */
const MAX_SHARED = 30;
/** Devant l'identifiant d'une run postée à la main, dans la table des records. Interdit dans RUN_ID. */
const SHARED = 'shared:';
const DAY = 24 * 60 * MINUTE;
/** 32 signes, sans 0, 1, I ni O, faciles à confondre. */
const CODE_LETTERS = '23456789ABCDEFGHJKLMNPQRSTUVWXYZ';

class Refused extends Error {
  constructor(status, message) {
    super(message);
    this.status = status;
  }
}

const encoder = new TextEncoder();
const toBase64Url = (bytes) => btoa(String.fromCharCode(...new Uint8Array(bytes)))
  .replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '');
const fromBase64Url = (text) => Uint8Array.from(atob(text.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));
const random = () => toBase64Url(crypto.getRandomValues(new Uint8Array(32)));
const sha256 = async (text) => toBase64Url(await crypto.subtle.digest('SHA-256', encoder.encode(text)));

const signingKey = (env, usage) => crypto.subtle.importKey('raw', encoder.encode(env.DISCORD_CLIENT_SECRET),
  { name: 'HMAC', hash: 'SHA-256' }, false, [usage]);

/** Un texte signé et daté : rien à garder dans la base pendant la connexion. */
async function sign(env, kind, data, lifetime) {
  const text = toBase64Url(encoder.encode(JSON.stringify({ ...data, kind, expires: Date.now() + lifetime })));
  const signature = await crypto.subtle.sign('HMAC', await signingKey(env, 'sign'), encoder.encode(text));
  return `${text}.${toBase64Url(signature)}`;
}

async function unsign(env, kind, signed) {
  try {
    const [text, signature] = String(signed).split('.');
    const valid = await crypto.subtle.verify('HMAC', await signingKey(env, 'verify'), fromBase64Url(signature), encoder.encode(text));
    const data = valid && JSON.parse(new TextDecoder().decode(fromBase64Url(text)));
    if (data && data.kind === kind && data.expires > Date.now()) return data;
  } catch { /* même réponse que pour une signature fausse */ }
  throw new Refused(400, 'This sign-in has expired. Start again from the app.');
}

const json = (data, status = 200) => Response.json(data, { status, headers: { 'Cache-Control': 'no-store' } });
const redirect = (url) => new Response(null, { status: 302, headers: { Location: String(url), 'Cache-Control': 'no-store', 'Referrer-Policy': 'no-referrer' } });

function page(title, body, status = 200) {
  const html = `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>${title}</title><style>body{max-width:620px;margin:12vh auto;padding:0 24px;background:#0b0e12;color:#f6f5f1;font:18px/1.5 'Segoe UI',sans-serif}h1{line-height:1.15}li{margin:6px 0}</style>
<h1>${title}</h1>${body}</html>`;
  return new Response(html, { status, headers: { 'Content-Type': 'text/html; charset=utf-8', 'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'" } });
}

const PRIVACY = `<p>Your account keeps only what is needed to find your runs on your devices:</p>
<ul><li>your Discord ID, name and picture. Not your email address, and never your password;</li>
<li>your own runs and the notes you write;</li>
<li>the name you give to each device, and when it last synced.</li></ul>
<p>Nothing about the other hunters is sent, except how many players there were.</p>
<p>Only the friends you accepted can see your name, your picture and your runs, with their times, damage and equipment. They never see your notes or your devices. When you remove a friend, neither of you can see the other any more.</p>
<p>When you beat a record of your group of friends, your name, your picture, the quest, your weapon and your time can be posted on the Discord channel of that group. The message tags you, and the friend whose record you beat. You can turn this off in the options of the app. A run is also posted there when you ask for it with its button.</p>
<p>To erase everything from the server, open your account in the app and choose “Delete account”.</p>`;

async function readJson(request) {
  if (Number(request.headers.get('Content-Length')) > MAX_BODY) throw new Refused(413, 'This is too large.');
  const text = await request.text();
  if (text.length > MAX_BODY) throw new Refused(413, 'This is too large.');
  try {
    const data = JSON.parse(text);
    if (data && typeof data === 'object') return data;
  } catch { /* refusé juste après */ }
  throw new Refused(400, 'Invalid request.');
}

function text(value, longest, shortest = 1) {
  if (typeof value !== 'string' || value.length < shortest || value.length > longest) throw new Refused(400, 'Invalid request.');
  return value;
}

const discord = (env) => env.DISCORD_URL ?? 'https://discord.com';

/** Le logiciel ouvre cette adresse dans le navigateur. La réponse reviendra au logiciel, sur le même appareil. */
async function login(url, env) {
  const port = Number(url.searchParams.get('port'));
  const challenge = url.searchParams.get('challenge') ?? '';
  const state = url.searchParams.get('state') ?? '';
  if (!Number.isInteger(port) || port < 1024 || port > 65535 || !/^[\w-]{43}$/.test(challenge) || !/^[\w-]{20,64}$/.test(state)) {
    throw new Refused(400, 'Start signing in from the app.');
  }
  const target = new URL('/oauth2/authorize', discord(env));
  target.search = new URLSearchParams({
    client_id: env.DISCORD_CLIENT_ID,
    response_type: 'code',
    scope: 'identify',
    redirect_uri: `${url.origin}/callback`,
    state: await sign(env, 'login', { port, challenge, state }, 10 * MINUTE),
  });
  return redirect(target);
}

async function discordUser(env, code, redirectUri) {
  const headers = { 'User-Agent': 'DiscordBot (https://github.com/Hitmrk7/zek-speedrun-companion, 1)' };
  const answer = await fetch(`${discord(env)}/api/v10/oauth2/token`, {
    method: 'POST',
    headers,
    body: new URLSearchParams({
      client_id: env.DISCORD_CLIENT_ID,
      client_secret: env.DISCORD_CLIENT_SECRET,
      grant_type: 'authorization_code',
      code,
      redirect_uri: redirectUri,
    }),
  });
  if (!answer.ok) throw new Refused(502, 'Discord refused the sign-in. Try again from the app.');
  const { access_token: token } = await answer.json();
  const profile = await fetch(`${discord(env)}/api/v10/users/@me`, { headers: { ...headers, Authorization: `Bearer ${token}` } });
  if (!profile.ok) throw new Refused(502, 'Discord did not answer. Try again from the app.');
  return profile.json();
}

async function callback(url, env) {
  const { port, challenge, state } = await unsign(env, 'login', url.searchParams.get('state'));
  const back = new URL(`http://127.0.0.1:${port}/`);
  back.searchParams.set('state', state);
  const code = url.searchParams.get('code');
  if (!code) {
    back.searchParams.set('error', 'cancelled');
    return redirect(back);
  }
  const profile = await discordUser(env, code, `${url.origin}/callback`);
  const user = await env.DB.prepare(`INSERT INTO users (id, discord_id, name, avatar, created_at) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT (discord_id) DO UPDATE SET name = excluded.name, avatar = excluded.avatar RETURNING id`)
    .bind(random(), String(profile.id), String(profile.global_name || profile.username).slice(0, 64), profile.avatar ?? null, Date.now()).first();
  // Inutilisable sans le secret resté dans le logiciel qui a commencé la connexion.
  back.searchParams.set('code', await sign(env, 'code', { user: user.id, challenge }, 2 * MINUTE));
  return redirect(back);
}

async function token(request, env) {
  const body = await readJson(request);
  const { user, challenge } = await unsign(env, 'code', body.code);
  if (await sha256(text(body.verifier, 100)) !== challenge) throw new Refused(400, 'This sign-in was started by another app.');
  const deviceId = text(body.device_id, 64, 16);
  const device = text(body.device, 40);
  const value = random();
  await env.DB.prepare(`INSERT INTO sessions (token_hash, user_id, device_id, device, created_at, last_seen) VALUES (?1, ?2, ?3, ?4, ?5, ?5)
    ON CONFLICT (user_id, device_id) DO UPDATE SET token_hash = ?1, device = ?4, created_at = ?5, last_seen = ?5`)
    .bind(await sha256(value), user, deviceId, device, Date.now()).run();
  return json({ token: value, user: await profile(env, user) });
}

async function profile(env, id) {
  const user = await env.DB.prepare('SELECT id, discord_id, name, avatar, created_at FROM users WHERE id = ?').bind(id).first();
  if (!user) throw new Refused(401, 'This account no longer exists.');
  return { ...user, avatar: picture(user) };
}

const picture = ({ discord_id: discordId, avatar }) => (avatar && /^\w+$/.test(avatar)
  ? `https://cdn.discordapp.com/avatars/${discordId}/${avatar}.png?size=128` : null);

async function session(request, env) {
  const value = request.headers.get('Authorization')?.match(/^Bearer ([\w-]{43})$/)?.[1];
  const found = value && await env.DB.prepare('SELECT * FROM sessions WHERE token_hash = ?').bind(await sha256(value)).first();
  if (!found) throw new Refused(401, 'You were signed out on this device.');
  if (Date.now() - found.last_seen > 10 * MINUTE) {
    await env.DB.prepare('UPDATE sessions SET last_seen = ? WHERE token_hash = ?').bind(Date.now(), found.token_hash).run();
  }
  return found;
}

const next = (env, user) => env.DB.prepare('UPDATE users SET seq = seq + 1 WHERE id = ?').bind(user);

async function account(env, { user_id: user, device_id: current }) {
  const { results } = await env.DB.prepare('SELECT device_id, device, last_seen FROM sessions WHERE user_id = ? ORDER BY created_at').bind(user).all();
  const { count } = await env.DB.prepare('SELECT COUNT(*) AS count FROM runs WHERE user_id = ?').bind(user).first();
  return json({
    user: await profile(env, user),
    runs: count,
    devices: results.map((row) => ({ id: row.device_id, name: row.device, last_seen: row.last_seen, current: row.device_id === current })),
  });
}

/** Tout ce qui a changé depuis la dernière fois, par petites pages. */
async function changes(url, env, { user_id: user }) {
  const since = Number(url.searchParams.get('since') ?? 0);
  if (!Number.isSafeInteger(since) || since < 0) throw new Refused(400, 'Invalid request.');
  const read = (query) => env.DB.prepare(query).bind(user, since, PAGE + 1);
  const [runs, notes] = (await env.DB.batch([
    read('SELECT seq, id, device, data FROM runs WHERE user_id = ? AND seq > ? ORDER BY seq LIMIT ?'),
    read('SELECT seq, run_id, text FROM notes WHERE user_id = ? AND seq > ? ORDER BY seq LIMIT ?'),
  ])).map(({ results }) => results);
  // Chaque changement a son propre numéro : on s'arrête au dernier numéro dont tout ce qui précède est connu.
  const all = [...runs, ...notes].sort((a, b) => a.seq - b.seq);
  const more = all.length > PAGE;
  const last = all.slice(0, PAGE).at(-1)?.seq ?? since;
  const upTo = (rows) => rows.filter((row) => row.seq <= last);
  return json({ seq: last, more, runs: upTo(runs), notes: upTo(notes) });
}

async function addRun(request, env, id, { user_id: user, device }) {
  const data = text((await readJson(request)).data, MAX_RUN);
  if (!/^[A-Za-z0-9+/]+=*$/.test(data)) throw new Refused(400, 'Invalid request.');
  if (await env.DB.prepare('SELECT 1 FROM runs WHERE user_id = ? AND id = ?').bind(user, id).first()) return json({});
  const { size } = await env.DB.prepare('SELECT COALESCE(SUM(LENGTH(data)), 0) AS size FROM runs WHERE user_id = ?').bind(user).first();
  if (size + data.length > MAX_ACCOUNT) throw new Refused(507, 'Your account is full. New runs stay on this device.');
  // Une run enregistrée ne change jamais : la première copie reçue est gardée.
  await env.DB.batch([next(env, user), env.DB.prepare(`INSERT INTO runs (user_id, id, seq, device, data)
    SELECT id, ?2, seq, ?3, ?4 FROM users WHERE id = ?1 ON CONFLICT DO NOTHING`).bind(user, id, device, data)]);
  return json({});
}

/** `base` : le numéro de la note que l'appareil connaissait. S'il a changé, un autre appareil a écrit entre-temps. */
async function saveNote(request, env, run, { user_id: user }) {
  const body = await readJson(request);
  const value = text(body.text, MAX_NOTE, 0);
  if (!Number.isSafeInteger(body.base)) throw new Refused(400, 'Invalid request.');
  const { results } = (await env.DB.batch([next(env, user), env.DB.prepare(`INSERT INTO notes (user_id, run_id, seq, text)
    SELECT id, ?2, seq, ?3 FROM users WHERE id = ?1 AND (?4 = 0 OR EXISTS (SELECT 1 FROM notes WHERE user_id = ?1 AND run_id = ?2))
    ON CONFLICT DO UPDATE SET seq = excluded.seq, text = excluded.text WHERE notes.seq = ?4 RETURNING seq`)
    .bind(user, run, value, body.base)]))[1];
  if (!results.length) throw new Refused(409, 'This note was changed on another device.');
  return json({ seq: results[0].seq });
}

/** Le code de cette personne, créé la première fois. */
async function friendCode(env, user) {
  for (let attempt = 0; attempt < 5; attempt += 1) {
    const found = await env.DB.prepare('SELECT code FROM friend_codes WHERE user_id = ?').bind(user).first();
    if (found) return found.code;
    const code = Array.from(crypto.getRandomValues(new Uint8Array(8)), (byte) => CODE_LETTERS[byte % 32]).join('');
    // Rien n'est écrit si le code est déjà pris, ou si un autre appareil vient d'en créer un.
    await env.DB.prepare('INSERT INTO friend_codes (user_id, code) VALUES (?, ?) ON CONFLICT DO NOTHING').bind(user, code).run();
  }
  throw new Error('No free friend code');
}

/** `seq` : numéro de la dernière run de chaque ami, pour ne demander que ce qui est nouveau. */
async function friends(env, { user_id: user }) {
  const { results } = await env.DB.prepare(`SELECT users.id, discord_id, name, avatar, accepted, friends.user_id = ?1 AS mine,
      (SELECT COALESCE(MAX(runs.seq), 0) FROM runs WHERE runs.user_id = users.id AND accepted) AS seq
    FROM friends JOIN users ON users.id = CASE friends.user_id WHEN ?1 THEN friends.friend_id ELSE friends.user_id END
    WHERE friends.user_id = ?1 OR friends.friend_id = ?1 ORDER BY friends.created_at`).bind(user).all();
  const person = (row) => ({ id: row.id, name: row.name, avatar: picture(row) });
  return json({
    code: await friendCode(env, user),
    friends: results.filter((row) => row.accepted).map((row) => ({ ...person(row), seq: row.seq })),
    received: results.filter((row) => !row.accepted && !row.mine).map(person),
    sent: results.filter((row) => !row.accepted && row.mine).map(person),
  });
}

/** Demande à quelqu'un, avec son code. S'il avait déjà demandé, les deux sont d'accord. */
async function askFriend(request, env, { user_id: user }) {
  const code = cleanCode(text((await readJson(request)).code, 40));
  const friend = await env.DB.prepare('SELECT users.id, name FROM friend_codes JOIN users ON users.id = user_id WHERE code = ?').bind(code).first();
  if (!friend) throw new Refused(404, 'Nobody has this code. Check it with your friend.');
  if (friend.id === user) throw new Refused(400, 'This is your own code. Give it to a friend.');
  const { size } = await env.DB.prepare('SELECT COUNT(*) AS size FROM friends WHERE user_id = ?1 OR (friend_id = ?1 AND accepted)').bind(user).first();
  if (size >= MAX_FRIENDS) throw new Refused(400, `You can have ${MAX_FRIENDS} friends at most.`);
  // Ensemble : deux demandes croisées au même moment ne laissent jamais deux lignes.
  await env.DB.batch([
    env.DB.prepare('UPDATE friends SET accepted = 1 WHERE user_id = ?2 AND friend_id = ?1').bind(user, friend.id),
    env.DB.prepare(`INSERT INTO friends (user_id, friend_id, created_at) SELECT ?1, ?2, ?3
      WHERE NOT EXISTS (SELECT 1 FROM friends WHERE user_id = ?2 AND friend_id = ?1) ON CONFLICT DO NOTHING`).bind(user, friend.id, Date.now()),
  ]);
  return json({ name: friend.name, accepted: await areFriends(env, user, friend.id) });
}

const areFriends = async (env, user, friend) => Boolean(await env.DB.prepare(`SELECT 1 FROM friends
  WHERE accepted AND ((user_id = ?1 AND friend_id = ?2) OR (user_id = ?2 AND friend_id = ?1))`).bind(user, friend).first());

async function acceptFriend(env, { user_id: user }, friend) {
  await env.DB.prepare('UPDATE friends SET accepted = 1 WHERE user_id = ?2 AND friend_id = ?1').bind(user, friend).run();
  if (!await areFriends(env, user, friend)) throw new Refused(404, 'This request was cancelled.');
  return json({});
}

/** Retire un ami, refuse une demande ou annule la sienne. */
async function removeFriend(env, { user_id: user }, friend) {
  await env.DB.prepare('DELETE FROM friends WHERE (user_id = ?1 AND friend_id = ?2) OR (user_id = ?2 AND friend_id = ?1)').bind(user, friend).run();
  return json({});
}

/** Les runs d'un ami, par petites pages. Ni ses notes, ni le nom de ses appareils. */
async function friendRuns(url, env, { user_id: user }, friend) {
  const since = Number(url.searchParams.get('since') ?? 0);
  if (!Number.isSafeInteger(since) || since < 0) throw new Refused(400, 'Invalid request.');
  if (!await areFriends(env, user, friend)) throw new Refused(403, 'You are not friends any more.');
  const { results } = await env.DB.prepare('SELECT seq, id, data FROM runs WHERE user_id = ? AND seq > ? ORDER BY seq LIMIT ?').bind(friend, since, PAGE + 1).all();
  const runs = results.slice(0, PAGE);
  return json({ seq: runs.at(-1)?.seq ?? since, more: results.length > PAGE, runs: runs.map(({ id, data }) => ({ id, data })) });
}

const cleanCode = (value) => String(value ?? '').toUpperCase().replace(/[^A-Z0-9]/g, '');

/** La personne qui a donné son code pour le salon, ou un de ses amis. */
async function inGroup(env, user) {
  const code = cleanCode(env.RECORDS_GROUP);
  const owner = code && await env.DB.prepare('SELECT user_id FROM friend_codes WHERE code = ?').bind(code).first();
  return Boolean(owner) && (owner.user_id === user || areFriends(env, user, owner.user_id));
}

/** Comme le chrono du jeu : tronqué, jamais arrondi. */
function clock(ms) {
  const tenths = Math.floor(ms / 100);
  const seconds = Math.floor(tenths / 10);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}.${tenths % 10}`;
}

/** Sous une minute, « 4.2 s » se lit mieux que « 0:04.2 ». */
const gain = (ms) => (ms < MINUTE ? `${Math.floor(ms / 100) / 10} s` : clock(ms));

/** Un nom ne doit ni mettre en forme le message, ni y ajouter un lien. */
const plain = (value) => value.replace(/[\\*_~`|<>[\]()#@:-]/g, '\\$&');

function whole(value, least, most) {
  if (!Number.isInteger(value) || value < least || value > most) throw new Refused(400, 'Invalid request.');
  return value;
}

const tag = (person) => `<@${person.discord_id}>`;

/**
 * Écrit sur le salon Discord et renvoie son code de réponse, ou 0 sans réponse.
 * `content` est au-dessus du cadre : Discord ne prévient pas pour un tag dans le cadre. Seules les personnes de `tagged` sont prévenues.
 */
async function announce(env, content, tagged, embed) {
  try {
    const { status } = await fetch(env.DISCORD_WEBHOOK, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'User-Agent': 'DiscordBot (https://github.com/Hitmrk7/zek-speedrun-companion, 1)' },
      body: JSON.stringify({ username: 'Hunting Companion', content, allowed_mentions: { parse: [], users: tagged.map((person) => person.discord_id) }, embeds: [embed] }),
    });
    return status;
  } catch (error) {
    console.error(error);
    return 0;
  }
}

/** Le message n'est pas parti : la place réservée est rendue, et la raison donnée. */
async function notPosted(env, user, id, status) {
  await env.DB.prepare('DELETE FROM records WHERE user_id = ? AND run_id = ?').bind(user, id).run();
  // Le lien a été supprimé dans Discord : réessayer ne servirait à rien.
  if (status >= 400 && status < 500 && status !== 429) throw new Refused(502, 'Discord refused the message.');
  throw new Error(`Discord answered ${status}`);
}

const hasRun = (env, user, run) => env.DB.prepare('SELECT 1 FROM runs WHERE user_id = ? AND id = ?').bind(user, run).first();
const playersText = (players) => (players === 1 ? 'Solo' : `${players} players`);

const GOLD = 0xffcf5c;
const RED = 0xff513b;
const GREY = 0x66707c;

/** La personne en haut du message, sa photo à droite. */
const signature = (me, words) => ({ author: { name: `${me.name} ${words}` }, ...(me.avatar && { thumbnail: { url: me.avatar } }) });

/** Des cases côte à côte sous le message, sans celles qui sont vides. */
const fields = (cells) => cells.filter(([, value]) => value).map(([name, value]) => ({ name, value, inline: true }));
const weaponText = (weapon) => weapon && `${/^Bow$|Bowgun/.test(weapon) ? '🏹' : '⚔️'} ${plain(weapon)}`;
const teamText = (players) => players && `${players === 1 ? '👤' : '👥'} ${playersText(players)}`;

const BAR = 10;
/** Un palier par ligne, avec une barre qui se remplit jusqu'à la fin. Assez étroit pour un téléphone. */
function splitTable(splits) {
  if (!splits.length) return null;
  const end = Math.max(1, ...splits.map(({ time }) => time));
  // Dans un bloc de code, seul l'accent grave compte.
  const names = splits.map(({ name }) => {
    const letters = [...name.replace(/[`\s]+/g, ' ').trim()];
    return letters.length > 14 ? `${letters.slice(0, 13).join('')}…` : letters.join('');
  });
  const width = Math.max(...names.map((name) => [...name].length));
  const lines = splits.map(({ time }, index) => {
    const full = Math.round((time / end) * BAR);
    const space = ' '.repeat(width - [...names[index]].length);
    return `${names[index]}${space} ${'█'.repeat(full)}${'░'.repeat(BAR - full)} ${clock(time).padStart(7)}`;
  });
  return `\`\`\`\n${lines.join('\n')}\n\`\`\``;
}

/** Annonce un record sur Discord. Des amis dans la même chasse ne l'annoncent qu'une fois. */
async function postRecord(request, env, run, { user_id: user }) {
  const body = await readJson(request);
  const quest = text(body.quest, 200);
  const weapon = body.weapon == null ? null : text(body.weapon, 40);
  const players = whole(body.players, 1, 8);
  const final = whole(body.final_ms, 1, DAY);
  const previous = whole(body.previous_ms, final + 1, DAY);
  if (!env.DISCORD_WEBHOOK || !await inGroup(env, user)) return json({ posted: false });
  if (!await hasRun(env, user, run)) throw new Refused(404, 'This run is not on the server.');
  const holder = body.holder == null ? null : text(body.holder, 100);
  if (holder != null && !await areFriends(env, user, holder)) throw new Refused(403, 'You are not friends any more.');
  const now = Date.now();
  // Réservé avant d'écrire : deux logiciels au même moment ne font qu'un message.
  const [, { results }] = await env.DB.batch([
    env.DB.prepare('DELETE FROM records WHERE posted_at < ?').bind(now - 2 * DAY),
    env.DB.prepare(`INSERT INTO records (user_id, run_id, quest, players, final_ms, posted_at) SELECT ?1, ?2, ?3, ?4, ?5, ?6
      WHERE NOT EXISTS (SELECT 1 FROM records WHERE ?4 > 1 AND quest = ?3 AND players = ?4 AND ABS(final_ms - ?5) <= 2000)
      AND (SELECT COUNT(*) FROM records WHERE user_id = ?1 AND run_id NOT LIKE '${SHARED}%' AND posted_at > ?6 - ${DAY}) < ${MAX_RECORDS}
      ON CONFLICT DO NOTHING RETURNING run_id`).bind(user, run, quest, players, final, now),
  ]);
  if (!results.length) return json({ posted: false });
  const [me, other] = [await profile(env, user), holder && await profile(env, holder)];
  const content = other ? `${tag(me)} just beat the record of ${tag(other)}!` : `${tag(me)} just beat their own record!`;
  const status = await announce(env, content, other ? [me, other] : [me], {
    color: GOLD,
    ...signature(me, 'beat the record'),
    title: `🏆 ${plain(quest)}`,
    description: `# ${clock(final)}\n**${gain(previous - final)} faster** than ${other ? plain(other.name) : 'before'}`,
    fields: fields([['Old record', `~~${clock(previous)}~~`], ['Weapon', weaponText(weapon)], ['Team', teamText(players)]]),
  });
  if (status >= 200 && status < 300) return json({ posted: true });
  return notPosted(env, user, run, status);
}

/** Poste une run à la demande de son auteur, quel que soit son résultat. */
async function shareRun(request, env, run, { user_id: user }) {
  const body = await readJson(request);
  const optional = (value, read) => (value == null ? null : read(value));
  const quest = text(body.quest, 200);
  const monsters = optional(body.monsters || null, (value) => text(value, 200));
  const weapon = optional(body.weapon, (value) => text(value, 40));
  const players = optional(body.players, (value) => whole(value, 1, 8));
  const result = text(body.result, 20);
  const time = optional(body.time_ms, (value) => whole(value, 1, DAY));
  const dps = optional(body.dps, (value) => whole(value, 0, 1_000_000));
  if (!Array.isArray(body.splits) || body.splits.length > 12) throw new Refused(400, 'Invalid request.');
  const splits = body.splits.map((split) => ({ name: text(split?.name, 60), time: whole(split?.time_ms, 0, DAY) }));
  if (!env.DISCORD_WEBHOOK || !await inGroup(env, user)) throw new Refused(403, 'Only the group of the Discord channel can post there.');
  if (!await hasRun(env, user, run)) throw new Refused(404, 'This run is not on the server yet. Try again in a moment.');
  const now = Date.now();
  const id = SHARED + run;
  // Une minute entre deux envois de la même run : un double clic ne fait qu'un message.
  const [, { results }] = await env.DB.batch([
    env.DB.prepare('DELETE FROM records WHERE posted_at < ?').bind(now - 2 * DAY),
    env.DB.prepare(`INSERT INTO records (user_id, run_id, quest, players, final_ms, posted_at) SELECT ?1, ?2, ?3, 1, 0, ?4
      WHERE (SELECT COUNT(*) FROM records WHERE user_id = ?1 AND run_id LIKE '${SHARED}%' AND posted_at > ?4 - ${DAY}) < ${MAX_SHARED}
      ON CONFLICT DO UPDATE SET posted_at = ?4 WHERE posted_at < ?4 - ${MINUTE} RETURNING run_id`).bind(user, id, quest, now),
  ]);
  if (!results.length) throw new Refused(429, 'This run was just posted, or you posted too many runs today.');
  const cleared = result === 'Cleared';
  const best = cleared && body.is_pb === true;
  const shown = time == null ? null : clock(time);
  const me = await profile(env, user);
  const status = await announce(env, `${tag(me)} shared a run`, [me], {
    color: best ? GOLD : cleared ? RED : GREY,
    ...signature(me, 'shared a run'),
    title: `${best ? '🏅' : cleared ? '✅' : '💀'} ${plain(quest)}`,
    description: [
      `# ${cleared && shown ? shown : plain(result)}`,
      best && '**Personal best**',
      !cleared && shown && `after **${shown}**`,
      splitTable(splits),
    ].filter(Boolean).join('\n'),
    fields: fields([
      ['Monsters', monsters !== quest && monsters && plain(monsters)],
      ['Weapon', weaponText(weapon)],
      ['Team', teamText(players)],
      ['DPS', dps && `💥 ${dps.toLocaleString('en-US')}`],
    ]),
  });
  if (status >= 200 && status < 300) return json({ posted: true });
  return notPosted(env, user, id, status);
}

async function deleteAccount(env, { user_id: user }) {
  await env.DB.batch([...['runs', 'notes', 'sessions', 'friend_codes', 'records'].map((table) => env.DB.prepare(`DELETE FROM ${table} WHERE user_id = ?`).bind(user)),
    env.DB.prepare('DELETE FROM friends WHERE user_id = ?1 OR friend_id = ?1').bind(user),
    env.DB.prepare('DELETE FROM users WHERE id = ?').bind(user)]);
  return json({});
}

async function signOut(env, { user_id: user }, device) {
  await env.DB.prepare('DELETE FROM sessions WHERE user_id = ? AND device_id = ?').bind(user, device).run();
  return json({});
}

async function route(request, env) {
  const url = new URL(request.url);
  const [first = '', second] = url.pathname.split('/').slice(1).map(decodeURIComponent);
  const action = `${request.method} /${first}${second == null ? '' : '/:id'}`;
  switch (action) {
    case 'GET /': return page('Hunting Companion', '<p>This server keeps the accounts of the app. Sign in from the app itself.</p><p><a href="/privacy" style="color:inherit">What is kept</a></p>');
    case 'GET /privacy': return page('What your account keeps', PRIVACY);
    case 'GET /login': return login(url, env);
    case 'GET /callback': return callback(url, env);
    case 'POST /token': return token(request, env);
    default:
  }
  const user = await session(request, env);
  switch (action) {
    case 'GET /account': return account(env, user);
    case 'DELETE /account': return deleteAccount(env, user);
    case 'POST /logout': return signOut(env, user, user.device_id);
    case 'DELETE /devices/:id': return signOut(env, user, second);
    case 'GET /changes': return changes(url, env, user);
    case 'GET /friends': return friends(env, user);
    case 'POST /friends': return askFriend(request, env, user);
    default:
  }
  if (second != null && !RUN_ID.test(second)) throw new Refused(400, 'Invalid request.');
  if (action === 'GET /friends/:id') return friendRuns(url, env, user, second);
  if (action === 'PUT /friends/:id') return acceptFriend(env, user, second);
  if (action === 'DELETE /friends/:id') return removeFriend(env, user, second);
  if (action === 'PUT /runs/:id') return addRun(request, env, second, user);
  if (action === 'PUT /records/:id') return postRecord(request, env, second, user);
  if (action === 'POST /shared/:id') return shareRun(request, env, second, user);
  if (action === 'PUT /notes/:id') return saveNote(request, env, second, user);
  throw new Refused(404, 'Not found.');
}

export default {
  async fetch(request, env) {
    try {
      return await route(request, env);
    } catch (error) {
      const known = error instanceof Refused;
      if (!known) console.error(error);
      const [status, message] = known ? [error.status, error.message] : [500, 'The server had a problem. Try again later.'];
      // Pendant la connexion, c'est une personne qui lit la réponse dans son navigateur.
      const seen = ['/login', '/callback'].includes(new URL(request.url).pathname);
      return seen ? page('Sign-in did not work', `<p>${message}</p>`, status) : json({ error: message }, status);
    }
  },
};
