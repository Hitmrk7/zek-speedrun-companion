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

before(async () => {
  const db = database();
  // Le faux Discord répond avec la personne choisie par le test.
  server = await start(8799, db, { toString: () => person });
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
