// node --test server/test.mjs
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { after, before, test } from 'node:test';
import { database, start } from './local.mjs';

const ORIGIN = 'http://127.0.0.1:8799';
const VERIFIER = 'v'.repeat(43);
const challenge = createHash('sha256').update(VERIFIER).digest('base64url');
let server;
let person = 'Alice';
const settings = {};
const messages = [];

before(async () => {
  const db = database();
  // Le faux Discord répond avec la personne choisie par le test.
  server = await start(8799, db, { toString: () => person }, settings, messages);
});
after(() => server.close());

const follow = (url) => fetch(url, { redirect: 'manual' });

async function browser() {
  const login = await follow(`${ORIGIN}/login?port=5555&challenge=${challenge}&state=${'s'.repeat(30)}`);
  const discord = await follow(login.headers.get('Location'));
  const callback = await follow(discord.headers.get('Location'));
  return new URL(callback.headers.get('Location'));
}

const post = (path, body) => fetch(ORIGIN + path, { method: 'POST', body: JSON.stringify(body) });

async function signIn(name, device) {
  person = name;
  const back = await browser();
  assert.equal(back.origin, 'http://127.0.0.1:5555');
  assert.equal(back.searchParams.get('state'), 's'.repeat(30));
  const answer = await post('/token', { code: back.searchParams.get('code'), verifier: VERIFIER, device_id: `${device}-0123456789abcdef`, device });
  assert.equal(answer.status, 200);
  const { token } = await answer.json();
  return async (method, path, body) => {
    const response = await fetch(ORIGIN + path, { method, headers: { Authorization: `Bearer ${token}` }, body: body && JSON.stringify(body) });
    return { status: response.status, ...await response.json() };
  };
}

test('a run and its note reach the other device, never another account', async () => {
  const pc = await signIn('Alice', 'PC');
  const claw = await signIn('Alice', 'Claw');
  const bob = await signIn('Bob', 'PC');
  assert.equal((await pc('PUT', '/runs/run-1', { data: 'AAAA' })).status, 200);
  // Renvoyée deux fois : la première copie reste.
  await claw('PUT', '/runs/run-1', { data: 'BBBB' });
  const note = await pc('PUT', '/notes/run-1', { text: 'Good start', base: 0 });
  const seen = await claw('GET', '/changes?since=0');
  assert.deepEqual(seen.runs.map(({ id, device, data }) => [id, device, data]), [['run-1', 'PC', 'AAAA']]);
  assert.deepEqual(seen.notes.map(({ run_id, text, seq }) => [run_id, text, seq]), [['run-1', 'Good start', note.seq]]);
  assert.equal(seen.more, false);
  assert.deepEqual((await claw('GET', `/changes?since=${seen.seq}`)).runs, []);
  assert.deepEqual((await bob('GET', '/changes?since=0')).runs, []);
  // Bob peut utiliser le même nom de run sans toucher à celle d'Alice.
  await bob('PUT', '/runs/run-1', { data: 'CCCC' });
  assert.equal((await claw('GET', '/changes?since=0')).runs[0].data, 'AAAA');

  // Une note changée ailleurs n'est jamais écrasée sans le savoir.
  assert.equal((await claw('PUT', '/notes/run-1', { text: 'Too slow', base: 0 })).status, 409);
  assert.equal((await claw('PUT', '/notes/run-1', { text: 'Both', base: note.seq })).status, 200);
  assert.equal((await claw('PUT', '/notes/run-9', { text: 'x', base: 7 })).status, 409);

  const account = await pc('GET', '/account');
  assert.equal(account.user.name, 'Alice');
  assert.deepEqual(account.devices.map(({ name, current }) => [name, current]), [['PC', true], ['Claw', false]]);

  // Déconnecter la Claw depuis le PC, puis tout effacer.
  await pc('DELETE', `/devices/${account.devices[1].id}`);
  assert.equal((await claw('GET', '/account')).status, 401);
  assert.equal((await pc('DELETE', '/account')).status, 200);
  assert.equal((await pc('GET', '/account')).status, 401);
  assert.equal((await bob('GET', '/changes?since=0')).runs.length, 1);
  assert.deepEqual((await (await signIn('Alice', 'PC'))('GET', '/changes?since=0')).runs, []);
});

test('many changes arrive in pages, each one once', async () => {
  const pc = await signIn('Carol', 'PC');
  for (let index = 0; index < 47; index += 1) {
    await pc('PUT', `/runs/run-${index}`, { data: 'AAAA' });
    if (index % 3 === 0) await pc('PUT', `/notes/run-${index}`, { text: `${index}`, base: 0 });
  }
  const seen = { runs: [], notes: [] };
  let answer = { seq: 0, more: true };
  while (answer.more) {
    answer = await pc('GET', `/changes?since=${answer.seq}`);
    seen.runs.push(...answer.runs.map((run) => run.id));
    seen.notes.push(...answer.notes.map((note) => note.run_id));
  }
  assert.equal(new Set(seen.runs).size, 47);
  assert.equal(seen.runs.length, 47);
  assert.equal(seen.notes.length, 16);
});

test('friends see each other only after both agreed', async () => {
  const [ann, ben, eve] = [await signIn('Ann', 'PC'), await signIn('Ben', 'PC'), await signIn('Eve', 'PC')];
  await ann('PUT', '/runs/run-1', { data: 'AAAA' });
  await ann('PUT', '/notes/run-1', { text: 'secret', base: 0 });
  const mine = async (who) => (await who('GET', '/account')).user.id;
  const [annId, benId] = [await mine(ann), await mine(ben)];
  const { code } = await ann('GET', '/friends');
  assert.match(code, /^[2-9A-HJ-NP-Z]{8}$/);
  // Le même code à chaque fois : il appartient au profil, pas à l'appareil.
  assert.equal((await (await signIn('Ann', 'Claw'))('GET', '/friends')).code, code);

  // Le code se tape comme on veut. Une demande ne montre encore aucune run.
  const typed = ` ${code.slice(0, 4).toLowerCase()}-${code.slice(4)} `;
  assert.deepEqual(await ben('POST', '/friends', { code: typed }), { status: 200, name: 'Ann', accepted: false });
  await ben('POST', '/friends', { code });
  const waiting = await ann('GET', '/friends');
  assert.deepEqual([waiting.friends, waiting.received, waiting.sent], [[], [{ id: benId, name: 'Ben', avatar: null }], []]);
  assert.deepEqual((await ben('GET', '/friends')).sent.map(({ name }) => name), ['Ann']);
  assert.equal((await ben('GET', `/friends/${annId}?since=0`)).status, 403);
  // Celui qui demande ne peut pas accepter à la place de l'autre.
  assert.equal((await ben('PUT', `/friends/${annId}`)).status, 404);
  assert.equal((await ben('GET', `/friends/${annId}?since=0`)).status, 403);

  assert.equal((await ann('PUT', `/friends/${benId}`)).status, 200);
  const [friend] = (await ben('GET', '/friends')).friends;
  assert.deepEqual(friend, { id: annId, name: 'Ann', avatar: null, seq: 1 });
  assert.deepEqual(await ben('GET', `/friends/${annId}?since=0`), { status: 200, seq: 1, more: false, runs: [{ id: 'run-1', data: 'AAAA' }] });
  assert.deepEqual((await ben('GET', `/friends/${annId}?since=1`)).runs, []);
  assert.equal((await eve('GET', `/friends/${annId}?since=0`)).status, 403);

  // Retirer un ami coupe l'accès des deux côtés.
  await ben('DELETE', `/friends/${annId}`);
  assert.equal((await ben('GET', `/friends/${annId}?since=0`)).status, 403);
  assert.equal((await ann('GET', `/friends/${benId}?since=0`)).status, 403);
  assert.deepEqual((await ann('GET', '/friends')).friends, []);
});

test('two people who ask each other become friends, and a deleted account leaves nothing', async () => {
  const [fay, gus] = [await signIn('Fay', 'PC'), await signIn('Gus', 'PC')];
  const codes = [(await fay('GET', '/friends')).code, (await gus('GET', '/friends')).code];
  assert.equal((await fay('POST', '/friends', { code: codes[1] })).accepted, false);
  assert.equal((await gus('POST', '/friends', { code: codes[0] })).accepted, true);
  assert.equal((await fay('GET', '/friends')).friends.length, 1);
  assert.equal((await gus('GET', '/friends')).friends.length, 1);
  assert.equal((await fay('POST', '/friends', { code: codes[0] })).status, 400);
  assert.equal((await fay('POST', '/friends', { code: 'ZZZZZZZZ' })).status, 404);
  assert.equal((await fay('POST', '/friends', { code: 5 })).status, 400);
  await gus('DELETE', '/account');
  assert.deepEqual((await fay('GET', '/friends')).friends, []);
  assert.equal((await fay('POST', '/friends', { code: codes[1] })).status, 404);
});

test('the runs of a friend arrive in pages, each one once', async () => {
  const [hal, ivy] = [await signIn('Hal', 'PC'), await signIn('Ivy', 'PC')];
  for (let index = 0; index < 43; index += 1) await hal('PUT', `/runs/run-${index}`, { data: 'AAAA' });
  await ivy('POST', '/friends', { code: (await hal('GET', '/friends')).code });
  await hal('PUT', `/friends/${(await hal('GET', '/friends')).received[0].id}`);
  const [friend] = (await ivy('GET', '/friends')).friends;
  const seen = [];
  let answer = { seq: 0, more: true };
  while (answer.more) {
    answer = await ivy('GET', `/friends/${friend.id}?since=${answer.seq}`);
    seen.push(...answer.runs.map((run) => run.id));
  }
  assert.equal(seen.length, 43);
  assert.equal(new Set(seen).size, 43);
  assert.equal(answer.seq, friend.seq);
});

test('a record is posted once, only for the group, and never twice for the same hunt', async () => {
  const [kim, leo, max] = [await signIn('Kim', 'PC'), await signIn('*Leo*', 'PC'), await signIn('Max', 'PC')];
  const { code } = await kim('GET', '/friends');
  await leo('POST', '/friends', { code });
  const [{ id: leoId }] = (await kim('GET', '/friends')).received;
  await kim('PUT', `/friends/${leoId}`);
  for (const who of [kim, leo, max]) for (const run of ['a', 'b', 'c']) await who('PUT', `/runs/${run}`, { data: 'AAAA' });
  const record = { quest: 'Proof of a Hero', weapon: 'Bow', players: 4, final_ms: 2_764_097, previous_ms: 2_836_400, holder: leoId };

  // Salon pas encore réglé, puis quelqu'un hors du groupe.
  assert.deepEqual(await kim('PUT', '/records/a', record), { status: 200, posted: false });
  settings.RECORDS_GROUP = ` ${code.toLowerCase()} `;
  assert.deepEqual(await max('PUT', '/records/a', { ...record, holder: null }), { status: 200, posted: false });
  assert.equal(messages.length, 0);

  assert.deepEqual(await kim('PUT', '/records/a', record), { status: 200, posted: true });
  const [{ content, embeds: [embed], allowed_mentions: mentions }] = messages;
  const cells = ({ fields }) => fields.map(({ name, value }) => `${name}: ${value}`);
  // Les deux personnes sont taguées, et personne d'autre ne peut être prévenu.
  const [kimTag, leoTag] = mentions.users;
  assert.deepEqual(mentions, { parse: [], users: [kimTag, leoTag] });
  assert.notEqual(kimTag, leoTag);
  assert.equal(content, `<@${kimTag}> just beat the record of <@${leoTag}>!`);
  assert.equal(embed.author.name, 'Kim beat the record');
  assert.equal(embed.title, '🏆 Proof of a Hero');
  assert.equal(embed.description, '# 46:04.0\n**1:12.3 faster** than \\*Leo\\*');
  assert.deepEqual(cells(embed), ['Old record: ~~47:16.4~~', 'Weapon: 🏹 Bow', 'Team: 👥 4 players']);
  // La même run, puis Leo dans la même chasse.
  assert.equal((await kim('PUT', '/records/a', record)).posted, false);
  assert.equal((await leo('PUT', '/records/a', { ...record, final_ms: 2_764_500, holder: null })).posted, false);
  assert.equal(messages.length, 1);

  // Discord en panne : à renvoyer plus tard. Lien supprimé : abandonné.
  const solo = { ...record, players: 1, holder: null };
  messages.status = 500;
  assert.equal((await leo('PUT', '/records/b', solo)).status, 500);
  messages.status = 404;
  assert.equal((await leo('PUT', '/records/b', solo)).status, 502);
  messages.status = 204;
  assert.equal((await leo('PUT', '/records/b', solo)).posted, true);
  assert.match(messages.at(-1).embeds[0].description, /faster\*\* than before$/);
  assert.equal(messages.at(-1).content, `<@${leoTag}> just beat their own record!`);
  assert.deepEqual(messages.at(-1).allowed_mentions.users, [leoTag]);
  await kim('PUT', '/records/b', { ...solo, final_ms: solo.previous_ms - 4_250 });
  assert.match(messages.at(-1).embeds[0].description, /\*\*4\.2 s faster/);

  assert.equal((await kim('PUT', '/records/z', record)).status, 404);
  assert.equal((await kim('PUT', '/records/c', { ...record, holder: 'nobody' })).status, 403);
  assert.equal((await kim('PUT', '/records/c', { ...record, previous_ms: 5 })).status, 400);
  assert.equal((await kim('PUT', '/records/c', { ...record, quest: '' })).status, 400);
});

test('a run is posted by hand, only by the group, and a double click posts it once', async () => {
  const [ana, bob] = [await signIn('Ana', 'PC'), await signIn('Bob', 'PC')];
  for (const who of [ana, bob]) await who('PUT', '/runs/a', { data: 'AAAA' });
  await ana('PUT', '/runs/b', { data: 'AAAA' });
  const splits = [{ name: '50%', time_ms: 60_000 }, { name: 'End', time_ms: 125_340 }];
  const run = { quest: 'Scorching [Simian]', monsters: 'Ajarakan', weapon: 'Bow', players: 1, result: 'Cleared', time_ms: 125_340, is_pb: true, dps: 1_234, splits };
  settings.RECORDS_GROUP = (await ana('GET', '/friends')).code;
  const before = messages.length;
  assert.equal((await bob('POST', '/shared/a', run)).status, 403);
  assert.equal((await ana('POST', '/shared/z', run)).status, 404);
  assert.equal((await ana('POST', '/shared/a', { ...run, splits: null })).status, 400);
  assert.equal(messages.length, before);

  const both = await Promise.all([ana('POST', '/shared/a', run), ana('POST', '/shared/a', run)]);
  assert.deepEqual(both.map(({ status }) => status).sort(), [200, 429]);
  assert.equal(messages.length, before + 1);
  const { content, embeds: [embed], allowed_mentions: mentions } = messages.at(-1);
  assert.equal(mentions.users.length, 1);
  assert.deepEqual(mentions.parse, []);
  assert.equal(content, `<@${mentions.users[0]}> shared a run`);
  assert.equal(embed.author.name, 'Ana shared a run');
  assert.equal(embed.title, '🏅 Scorching \\[Simian\\]');
  assert.equal(embed.description, '# 2:05.3\n**Personal best**\n```\n50% █████░░░░░  1:00.0\nEnd ██████████  2:05.3\n```');
  assert.deepEqual(embed.fields.map(({ name, value }) => `${name}: ${value}`), ['Monsters: Ajarakan', 'Weapon: 🏹 Bow', 'Team: 👤 Solo', 'DPS: 💥 1,234']);

  // Discord en panne : la place est rendue, on peut réessayer tout de suite.
  const failed = { ...run, result: 'Failed', is_pb: false, dps: null, players: null, splits: [] };
  messages.status = 500;
  assert.equal((await ana('POST', '/shared/b', failed)).status, 500);
  messages.status = 204;
  assert.equal((await ana('POST', '/shared/b', failed)).posted, true);
  assert.equal(messages.at(-1).embeds[0].description, '# Failed\nafter **2:05.3**');
  // Un nom ne peut pas sortir du tableau des paliers.
  await ana('PUT', '/runs/c', { data: 'AAAA' });
  await ana('POST', '/shared/c', { ...run, splits: [{ name: '```\n# Arch-tempered Rey Dau', time_ms: 0 }] });
  assert.match(messages.at(-1).embeds[0].description, /```\n# Arch-temper… ░{10}  0:00\.0\n```$/);
  // Une run postée à la main peut quand même être annoncée comme record.
  const record = { quest: run.quest, weapon: 'Bow', players: 1, final_ms: 125_340, previous_ms: 130_000, holder: null };
  assert.equal((await ana('PUT', '/records/a', record)).posted, true);
});

test('bad requests are refused', async () => {
  person = 'Dave';
  const code = (await browser()).searchParams.get('code');
  const device = { device_id: 'x'.repeat(20), device: 'PC' };
  assert.equal((await post('/token', { code, verifier: 'wrong', ...device })).status, 400);
  assert.equal((await post('/token', { code: `${code}x`, verifier: VERIFIER, ...device })).status, 400);
  assert.equal((await post('/token', { code: 'nothing', verifier: VERIFIER, ...device })).status, 400);
  assert.equal((await follow(`${ORIGIN}/login?port=80&challenge=${challenge}&state=${'s'.repeat(30)}`)).status, 400);
  assert.equal((await follow(`${ORIGIN}/callback?code=x&state=forged.forged`)).status, 400);
  assert.equal((await fetch(`${ORIGIN}/changes`)).status, 401);
  const dave = await signIn('Dave', 'PC');
  assert.equal((await dave('PUT', '/runs/..%2Fx', { data: 'AAAA' })).status, 400);
  assert.equal((await dave('PUT', '/runs/run-1', { data: '<script>' })).status, 400);
  assert.equal((await dave('PUT', '/runs/run-1', { data: 'A'.repeat(450_000) })).status, 400);
  assert.equal((await dave('PUT', '/runs/run-1', { data: 'A'.repeat(600_000) })).status, 413);
  assert.equal((await dave('PUT', '/notes/run-1', { text: 5, base: 0 })).status, 400);
  assert.equal((await dave('GET', '/nothing')).status, 404);
});
