// The account: sign in with Discord, then the profile, made from the runs of every device.
import { ago, count, h, icon, time } from './format.js';
import { monsterNames, playersText } from './list.js';

const { invoke } = window.__TAURI__.core;

/** PBs shown before “Show all”: as tall as the column on the right. */
const FIRST = 8;

let deviceName = null;

function syncText(account) {
  if (account.error) return account.error;
  if (account.syncing && (account.waiting_runs > 0 || !account.last_sync_ms)) {
    return account.waiting_runs > 0 ? `Sending ${count(account.waiting_runs, 'run')}…` : 'Syncing…';
  }
  return account.last_sync_ms ? `Synced ${ago(account.last_sync_ms)}` : 'Not synced yet';
}

/** Discord picture, or the first letter of the name. */
export function portrait(user, className) {
  const letter = h('span', { class: 'letter' }, [...user.name][0]?.toUpperCase());
  const image = user.avatar && h('img', { src: user.avatar, alt: '', draggable: 'false', onerror: () => image.replaceWith(letter) });
  return h('span', { class: `avatar ${className}`, 'aria-hidden': 'true' }, h('span', { class: 'avatar-cut' }, image || letter));
}

/** The button at the bottom left. */
export function accountButton(account, open) {
  const { user } = account;
  return h('button', { type: 'button', class: 'account-button', onclick: open },
    user
      ? portrait(user, 'small-avatar')
      : h('span', { class: 'avatar small-avatar', 'aria-hidden': 'true' }, h('span', { class: 'avatar-cut' }, h('span', { class: 'nobody' }))),
    h('span', { class: 'account-lines' },
      h('b', {}, user ? user.name : 'Sign in'),
      h('span', { class: account.error ? 'small behind' : 'small muted' },
        user ? (account.error ? 'Not synced' : syncText(account)) : 'Find your runs on every device')));
}

/** The same run on a screen and on a handheld: what the account is for, shown with a real time. */
function devicesPicture(runs) {
  const best = runs.filter((run) => run.pb === 'current').sort((a, b) => b.started_at_ms - a.started_at_ms)[0];
  const screen = () => (best
    ? [icon(best.monsters[0]?.icon, 'device-monster'), h('b', {}, time(best.final_ms))]
    : h('img', { src: 'logo.svg', alt: '' }));
  return h('div', { class: 'devices-picture', 'aria-hidden': 'true' },
    h('div', { class: 'monitor' }, h('div', { class: 'screen' }, screen())),
    h('div', { class: 'handheld' }, h('i'), h('div', { class: 'screen' }, screen()), h('i')));
}

function signInPage(account, runs, showError) {
  const start = (event) => {
    event.preventDefault();
    invoke('sign_in', { device: deviceName ?? account.device }).catch(showError);
  };
  const form = account.signing_in
    ? h('div', { class: 'sign-in' },
      h('p', { class: 'strong', role: 'status' }, 'Continue in your web browser.'),
      h('p', { class: 'muted' }, 'This page changes by itself when you are signed in.'),
      h('button', { type: 'button', class: 'button', onclick: () => invoke('cancel_sign_in').catch(showError) }, 'Cancel'))
    : h('form', { class: 'sign-in', onsubmit: start },
      h('label', { class: 'field' }, 'Name of this device',
        h('input', { type: 'text', maxlength: 40, spellcheck: 'false', value: deviceName ?? account.device, oninput: ({ target }) => { deviceName = target.value; } })),
      h('button', { type: 'submit', class: 'button primary large', disabled: !account.available }, 'Sign in with Discord'),
      !account.available && h('p', { class: 'muted' }, 'Accounts are not open yet.'));
  return [
    h('header', { class: 'hero sign-in-hero' },
      h('div', { class: 'hero-text' },
        h('h1', {}, 'Your runs on every device'),
        h('p', { class: 'lead' }, runs.length > 0
          ? `Sign in and the ${count(runs.length, 'run')} on this device join your account. Do the same on your other device: times, PBs and notes are there.`
          : 'Sign in on each device. Times, PBs and notes are the same everywhere.'),
        account.error && h('p', { class: 'warning', role: 'alert' }, account.error),
        form),
      devicesPicture(runs)),
    h('section', { class: 'kept' },
      h('h2', {}, 'What your account keeps'),
      h('ul', {},
        h('li', {}, 'Your runs, your notes, and the name and last sync of each device.'),
        h('li', {}, 'Your Discord name and picture. Not your email address or your password.'),
        h('li', {}, 'Nothing about other hunters, except how many players there were.'),
        h('li', {}, 'Only friends you accept can see your runs. Your notes and devices stay private.')),
      h('p', { class: 'muted' }, 'An account is optional. Without one, your runs stay on this device only.')),
  ];
}

/** Names seen most often first, with the number of runs. */
function ranking(entries) {
  const found = new Map();
  for (const [name, picture] of entries) {
    const entry = found.get(name) ?? { name, icon: picture, count: 0 };
    entry.count += 1;
    found.set(name, entry);
  }
  return [...found.values()].sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));
}

export const mostHunted = (runs) => ranking(runs.flatMap((run) => run.monsters.map((monster) => [monster.name, monster.icon])))[0];

function playedTime(runs) {
  const minutes = Math.floor(runs.reduce((sum, run) => sum + (run.final_ms ?? run.official_ms ?? 0), 0) / 60000);
  return minutes < 60 ? [minutes, 'min'] : [Math.floor(minutes / 60), 'h', String(minutes % 60).padStart(2, '0')];
}

export function figures(runs) {
  const cleared = runs.filter((run) => run.result === 'Cleared').length;
  const [amount, unit, rest] = playedTime(runs);
  const figure = (label, ...value) => h('div', {}, h('dt', {}, label), h('dd', {}, value));
  return h('dl', { class: 'figures' },
    figure('Runs', runs.length.toLocaleString('en-US')),
    figure('Cleared', cleared.toLocaleString('en-US'), runs.length > 0 && h('small', {}, `${Math.round(cleared / runs.length * 100)}%`)),
    figure('Personal bests', h('span', { class: 'gold' }, String(runs.filter((run) => run.pb === 'current').length))),
    figure('Time in quests', String(amount), h('small', { class: 'unit' }, unit), rest));
}

/** Runs one under the other, the first ones only until “Show all”. */
export function runLines(runs, open) {
  const line = (run) => h('li', {}, h('button', { type: 'button', class: 'pb-line', onclick: () => open(run.id) },
    icon(run.monsters[0]?.icon, 'pb-monster'),
    h('span', { class: 'pb-what' }, h('b', {}, monsterNames(run)), h('span', { class: 'small muted' }, run.quest)),
    h('span', { class: 'pb-weapon' }, icon(run.weapon_icon, 'weapon-icon'),
      h('span', { class: 'small' }, run.weapon, h('span', { class: 'muted' }, playersText(run.players)))),
    run.final_ms == null
      ? h('span', { class: 'pb-time none' }, run.result === 'Cleared' ? 'No time' : run.result)
      : h('span', { class: run.pb === 'current' ? 'pb-time' : 'pb-time slower' }, time(run.final_ms))));
  const list = h('ul', { class: 'pb-list' }, runs.slice(0, FIRST).map(line));
  const more = runs.length > FIRST && h('button', {
    type: 'button', class: 'button', onclick: () => { list.append(...runs.slice(FIRST).map(line)); more.remove(); },
  }, `Show all ${runs.length}`);
  return [list, more];
}

export function records(runs, open, nothing = 'Clear a quest and your first PB appears here.') {
  const best = runs.filter((run) => run.pb === 'current').sort((a, b) => b.started_at_ms - a.started_at_ms);
  return best.length > 0 ? runLines(best, open) : h('p', { class: 'empty' }, nothing);
}

export function weapons(runs) {
  const used = ranking(runs.filter((run) => run.weapon).map((run) => [run.weapon, run.weapon_icon])).slice(0, 5);
  return h('ul', { class: 'weapon-list' }, used.map((entry) => h('li', {},
    icon(entry.icon, 'weapon-icon'),
    h('span', { class: 'weapon-name' }, entry.name), h('span', { class: 'muted' }, String(entry.count)),
    h('span', { class: 'weapon-bar' }, h('span', { style: `width:${entry.count / used[0].count * 100}%` })))));
}

export function hunted(runs) {
  const monsters = ranking(runs.flatMap((run) => run.monsters.map((monster) => [monster.name, monster.icon]))).slice(0, 6);
  return h('ul', { class: 'hunted' }, monsters.map((entry) => h('li', {},
    icon(entry.icon, 'hunted-monster'), h('span', { class: 'hunted-name' }, entry.name), h('span', { class: 'small muted' }, count(entry.count, 'run')))));
}

/** Asks before doing something that cannot be undone. */
export function confirmBox(title, text, yes, action) {
  const status = h('p', { class: 'small behind', role: 'alert' });
  const confirm = h('button', { type: 'button', class: 'button danger', onclick: async () => {
    confirm.disabled = true;
    try {
      await action();
      box.close();
    } catch (error) {
      status.textContent = String(error);
      confirm.disabled = false;
    }
  } }, yes);
  const box = h('dialog', { 'aria-label': title, onclose: () => box.remove() },
    h('h2', {}, title), h('p', {}, text), status,
    h('div', { class: 'panel-buttons' }, confirm,
      h('button', { type: 'button', class: 'button', autofocus: true, onclick: () => box.close() }, 'Cancel')));
  document.body.append(box);
  box.showModal();
}

function devicesList(showError) {
  const list = h('ul', { class: 'device-list' }, h('li', { class: 'muted' }, 'Loading…'));
  const load = async () => {
    try {
      const { devices } = await invoke('profile');
      list.replaceChildren(...devices.map((device) => h('li', {},
        h('span', { class: 'device-name' }, device.name),
        h('span', { class: 'muted' }, device.current ? 'This device' : `Seen ${ago(device.last_seen)}`),
        !device.current && h('button', { type: 'button', class: 'button', onclick: async ({ target }) => {
          target.disabled = true;
          await invoke('sign_out_device', { id: device.id }).catch(showError);
          load();
        } }, 'Sign out'))));
    } catch (error) {
      list.replaceChildren(h('li', { class: 'muted' }, String(error)));
    }
  };
  load();
  return list;
}

function profilePage(account, runs, open, showError) {
  const { user } = account;
  const favorite = mostHunted(runs);
  const since = new Date(user.created_at).toLocaleDateString('en-US', { month: 'long', year: 'numeric' });
  const status = h('p', { class: 'sync-status', role: 'status' });
  const button = h('button', { type: 'button', class: 'button', onclick: () => {
    status.textContent = 'Syncing…';
    invoke('sync_now').catch(showError);
  } }, 'Sync now');
  const showSync = (next) => {
    status.textContent = syncText(next);
    status.classList.toggle('behind', Boolean(next.error));
  };
  showSync(account);
  const content = [
    h('header', { class: 'hero profile-hero' },
      portrait(user, 'big-avatar'),
      h('div', { class: 'hero-text' }, h('h1', {}, user.name), h('p', { class: 'hero-count' }, `Member since ${since}`)),
      favorite && h('div', { class: 'favorite' }, icon(favorite.icon, 'favorite-monster'),
        h('p', {}, h('span', { class: 'muted' }, 'Most hunted'), h('b', {}, favorite.name)))),
    h('div', { class: 'profile' },
      figures(runs),
      h('section', { class: 'profile-pbs' }, h('h2', {}, 'Personal bests'), records(runs, open)),
      h('section', { class: 'profile-side' },
        runs.length > 0 && [h('h2', {}, 'Weapons'), weapons(runs), h('h2', {}, 'Monsters'), hunted(runs)]),
      h('section', { class: 'profile-devices' },
        h('div', { class: 'section-head' }, h('h2', {}, 'Devices'), h('div', { class: 'sync' }, status, button)),
        devicesList(showError),
        h('div', { class: 'account-actions' },
          h('button', { type: 'button', class: 'button', onclick: () => invoke('sign_out').catch(showError) }, 'Sign out'),
          h('button', { type: 'button', class: 'button quiet', onclick: () => confirmBox('Delete your account?',
            'Your profile, runs, notes and friends are erased from the server, and every device is signed out. This cannot be undone. The runs saved on each device stay there.',
            'Delete account', () => invoke('delete_account')) }, 'Delete account')))),
  ];
  return { content, showSync };
}

/** `update` follows the account without redrawing the page when nothing important changed. */
export function accountPage(account, runs, open, showError) {
  const root = h('div', { class: 'account-page' });
  const kind = (value) => JSON.stringify([value.user, value.signing_in, value.user ? null : value.error]);
  let shown = null;
  let showSync = null;
  const draw = (next, nextRuns) => {
    shown = kind(next);
    showSync = null;
    let content;
    if (next.user) ({ content, showSync } = profilePage(next, nextRuns, open, showError));
    else content = signInPage(next, nextRuns, showError);
    root.replaceChildren(...content);
  };
  draw(account, runs);
  root.update = (next, nextRuns, runsChanged) => {
    if (runsChanged || kind(next) !== shown) draw(next, nextRuns);
    else showSync?.(next);
  };
  return root;
}
