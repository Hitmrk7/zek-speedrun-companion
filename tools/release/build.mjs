// Fabrique l'installateur signé et `latest.json`, le fichier lu par les mises à jour.
// Usage : node tools/release/build.mjs [configuration supplémentaire en JSON]
// La clé privée reste hors du projet : sans elle, plus aucune mise à jour n'est possible.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..');
const app = path.join(root, 'crates/app');
const target = process.env.CARGO_TARGET_DIR ?? path.join(root, 'target');
const key = process.env.ZEK_SIGNING_KEY ?? path.join(os.homedir(), '.tauri/zek-speedrun-companion.key');
const version = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8').match(/^version = "(.+)"$/m)[1];
const repository = 'https://github.com/Hitmrk7/zek-speedrun-companion';

const icons = fs.existsSync(path.join(root, 'data/icons')) ? fs.readdirSync(path.join(root, 'data/icons')).length : 0;
if (icons < 398) throw new Error(`${icons} icônes sur 398 : lancer tools/icons/make_icons.py`);

const extra = process.argv[2] ? ['--config', process.argv[2]] : [];
const override = process.env.ZEK_TEST_VERSION ? ['--config', JSON.stringify({ version: process.env.ZEK_TEST_VERSION })] : [];
execFileSync(process.execPath, [
  path.join(root, 'tools/release/node_modules/@tauri-apps/cli/tauri.js'), 'build', '--ci',
  '--config', 'tauri.release.conf.json', ...extra, ...override,
], {
  cwd: app,
  stdio: 'inherit',
  env: {
    ...process.env,
    CARGO_TARGET_DIR: target,
    TAURI_SIGNING_PRIVATE_KEY: fs.readFileSync(key, 'utf8').trim(),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: '',
    // Le nom de l'utilisateur Windows ne doit pas rester dans le programme publié.
    CARGO_ENCODED_RUSTFLAGS: [`--remap-path-prefix=${root}=zek`, `--remap-path-prefix=${os.homedir()}=~`].join('\x1f'),
  },
});

const built = process.env.ZEK_TEST_VERSION ?? version;
const bundle = path.join(target, 'release/bundle/nsis');
const original = path.join(bundle, `Zek Speedrun Companion_${built}_x64-setup.exe`);
// Sans espaces : GitHub les remplacerait par des points.
const name = `Zek-Speedrun-Companion-${built}-setup.exe`;
const output = process.env.ZEK_OUTPUT ?? path.join(root, 'dist');
fs.mkdirSync(output, { recursive: true });
fs.copyFileSync(original, path.join(output, name));
const base = process.env.ZEK_TEST_URL ?? `${repository}/releases/download/v${built}`;
fs.writeFileSync(path.join(output, 'latest.json'), JSON.stringify({
  version: built,
  pub_date: new Date().toISOString(),
  platforms: { 'windows-x86_64': { signature: fs.readFileSync(`${original}.sig`, 'utf8'), url: `${base}/${name}` } },
}, null, 2));
console.log(`Prêt : ${path.join(output, name)}`);
