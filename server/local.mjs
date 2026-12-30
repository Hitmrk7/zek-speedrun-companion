// Le même serveur, mais sur ce PC, avec un faux Discord : pour les essais, sans compte ni Internet.
// node server/local.mjs [port] [fichier de la base]
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';
import worker from './worker.js';

/** Imite la base D1 de Cloudflare avec celle de Node. */
export function database(path = ':memory:') {
  const sqlite = new DatabaseSync(path);
  sqlite.exec(readFileSync(new URL('schema.sql', import.meta.url), 'utf8'));
  const prepare = (query, values = []) => {
    const all = () => ({ results: sqlite.prepare(query).all(...values).map((row) => ({ ...row })) });
    return { bind: (...next) => prepare(query, next), all: async () => all(), run: async () => all(), first: async () => all().results[0] ?? null, now: all };
  };
  return {
    prepare,
    async batch(statements) {
      sqlite.exec('BEGIN');
      try {
        const results = statements.map((statement) => statement.now());
        sqlite.exec('COMMIT');
        return results;
      } catch (error) {
        sqlite.exec('ROLLBACK');
        throw error;
      }
    },
  };
}

/** Accepte tout de suite. Le « code » est le nom de la personne. */
export function fakeDiscord(request, person = 'Tester', messages = []) {
  const url = new URL(request.url);
  if (url.pathname === '/webhook') {
    return request.json().then((message) => {
      messages.push(message);
      return new Response(null, { status: messages.status ?? 204 });
    });
  }
  if (url.pathname === '/oauth2/authorize') {
    const back = new URL(url.searchParams.get('redirect_uri'));
    back.search = new URLSearchParams({ code: person, state: url.searchParams.get('state') });
    return new Response(null, { status: 302, headers: { Location: back } });
  }
  if (url.pathname === '/api/v10/oauth2/token') return request.formData().then((form) => Response.json({ access_token: form.get('code') }));
  const name = request.headers.get('Authorization').slice('Bearer '.length);
  return Response.json({ id: `id-${name}`, username: name.toLowerCase(), global_name: name, avatar: null });
}

/** `settings` : réglages en plus. `messages` reçoit ce qui est écrit sur le faux salon. */
export function start(port, db, person, settings = {}, messages = []) {
  const origin = `http://127.0.0.1:${port}`;
  const env = { DB: db, DISCORD_CLIENT_ID: 'local', DISCORD_CLIENT_SECRET: 'local-test-only', DISCORD_URL: `${origin}/discord`, DISCORD_WEBHOOK: `${origin}/discord/webhook` };
  Object.assign(settings, { ...env, ...settings });
  // `new URL('/oauth2/…', base)` efface « /discord » : les deux adresses arrivent donc à la racine ou sous /discord.
  const isDiscord = (path) => path.startsWith('/discord/') || path.startsWith('/oauth2/');
  const server = createServer(async (incoming, outgoing) => {
    const chunks = [];
    for await (const chunk of incoming) chunks.push(chunk);
    const { pathname } = new URL(incoming.url, origin);
    const fake = isDiscord(pathname);
    const request = new Request(origin + (fake ? incoming.url.replace('/discord/', '/') : incoming.url), {
      method: incoming.method, headers: incoming.headers, body: chunks.length ? Buffer.concat(chunks) : undefined,
    });
    const response = await (fake ? fakeDiscord(request, person, messages) : worker.fetch(request, settings));
    outgoing.writeHead(response.status, Object.fromEntries(response.headers));
    outgoing.end(Buffer.from(await response.arrayBuffer()));
  });
  return new Promise((resolve) => { server.listen(port, '127.0.0.1', () => resolve(server)); });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const port = Number(process.argv[2] ?? 8787);
  const messages = { push: (message) => console.log(JSON.stringify(message)) };
  await start(port, database(process.argv[3]), process.env.PERSON, { RECORDS_GROUP: process.env.GROUP }, messages);
  console.log(`http://127.0.0.1:${port}`);
}
