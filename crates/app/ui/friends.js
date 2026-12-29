// Friends: the code to share, the requests, and the profile of each friend.
import { confirmBox, figures, hunted, mostHunted, portrait, records, runLines, weapons } from './account.js';
import { ago, count, h, icon } from './format.js';

const { invoke } = window.__TAURI__.core;

// Kept while the program is open, so a new request arriving never erases what is being typed.
let typed = '';

const shownCode = (code) => `${code.slice(0, 4)}-${code.slice(4)}`;

/** Shown instead of the friends or the leaderboard without an account. */
export function signedOut(title, text, signIn) {
  return h('div', {}, h('header', { class: 'hero' }, h('div', { class: 'hero-text' },
    h('h1', {}, title), h('p', { class: 'lead' }, text),
    h('div', { class: 'sign-in' }, h('button', { type: 'button', class: 'button primary large', onclick: signIn }, 'Sign in')))));
}

function codeBox(code) {
  const value = h('output', { class: 'friend-code' }, code ? shownCode(code) : '····-····');
  const copy = h('button', { type: 'button', class: 'button', disabled: !code, onclick: async () => {
    try {
      await navigator.clipboard.writeText(shownCode(code));
      copy.textContent = 'Copied';
      setTimeout(() => { copy.textContent = 'Copy'; }, 2000);
    } catch {
      // Without access to the clipboard, the code is selected: Ctrl+C is enough.
      getSelection().selectAllChildren(value);
    }
  } }, 'Copy');
  return h('div', { class: 'code-box' }, h('p', {}, 'Your friend code'), h('div', { class: 'code-line' }, value, copy));
}

function addForm() {
  const status = h('p', { class: 'small', role: 'status' });
  const say = (text, failed) => {
    status.textContent = text;
    status.className = failed ? 'small behind' : 'small ahead';
  };
  const input = h('input', {
    type: 'text', maxlength: 20, spellcheck: 'false', autocomplete: 'off', placeholder: 'ABCD-2345', value: typed,
    oninput: () => { typed = input.value; status.textContent = ''; },
  });
  const button = h('button', { type: 'submit', class: 'button primary' }, 'Send request');
  return h('form', { class: 'add-friend', onsubmit: async (event) => {
    event.preventDefault();
    if (!input.value.trim()) return input.focus();
    button.disabled = true;
    try {
      const { name, accepted } = await invoke('add_friend', { code: input.value });
      typed = '';
      input.value = '';
      say(accepted ? `You and ${name} are now friends.` : `Request sent to ${name}.`);
    } catch (error) {
      say(String(error), true);
    }
    button.disabled = false;
  } },
  h('label', { class: 'field' }, 'Code of a friend', input), button, status);
}

export function removeBox(friend, done) {
  confirmBox(`Remove ${friend.name}?`,
    'You will no longer see each other’s profile and times. You can add each other again later.',
    'Remove friend', async () => {
      await invoke('remove_friend', { id: friend.id });
      done?.();
    });
}

function lists(view, open, showError) {
  const act = (command, id) => async ({ target }) => {
    target.disabled = true;
    await invoke(command, { id }).catch(showError);
    target.disabled = false;
  };
  const waiting = (person, text, ...buttons) => h('li', { class: 'friend-line' },
    portrait(person, 'small-avatar'),
    h('span', { class: 'friend-name' }, h('b', {}, person.name), h('span', { class: 'small muted' }, text)), buttons);
  const button = (label, kind, onclick) => h('button', { type: 'button', class: `button ${kind}`, onclick }, label);
  const friend = (person) => h('li', { class: 'friend-line' },
    h('button', { type: 'button', class: 'friend-open', onclick: () => open(person.id) },
      portrait(person, 'small-avatar'),
      h('span', { class: 'friend-name' }, h('b', {}, person.name),
        h('span', { class: 'small muted' }, person.runs > 0 ? `${count(person.runs, 'run')}, last one ${ago(person.last_run_ms)}` : 'No runs yet'))),
    button('Remove', 'quiet', () => removeBox(person)));
  return [
    view.error && h('p', { class: 'warning', role: 'alert' }, view.error),
    view.received.length > 0 && h('section', {}, h('h2', {}, 'Friend requests'),
      h('ul', {}, view.received.map((person) => waiting(person, 'Wants to see your runs and share theirs',
        button('Accept', 'primary', act('accept_friend', person.id)), button('Decline', 'quiet', act('remove_friend', person.id)))))),
    h('section', {}, h('h2', {}, 'Your friends'),
      view.friends.length > 0
        ? h('ul', {}, view.friends.map(friend))
        : h('p', { class: 'muted' }, 'No friends yet. Send your code to someone, or type theirs above.')),
    view.sent.length > 0 && h('section', {}, h('h2', {}, 'Requests sent'),
      h('ul', {}, view.sent.map((person) => waiting(person, 'Waiting for an answer',
        button('Cancel', 'quiet', act('remove_friend', person.id)))))),
  ].filter(Boolean);
}

/** `update` changes the lists only: the code being typed keeps the focus. */
export function friendsPage(view, open, signIn, showError) {
  if (!view.signed_in) {
    return signedOut('Hunt with your friends', 'Sign in to get your friend code. You and your friends then see each other’s profile, and share a leaderboard.', signIn);
  }
  const code = h('div', {}, codeBox(view.code));
  const body = h('div', { class: 'friends' }, lists(view, open, showError));
  const root = h('div', {},
    h('header', { class: 'hero friends-hero' },
      h('div', { class: 'hero-text' }, h('h1', {}, 'Friends'),
        h('p', { class: 'lead' }, 'Friends see your runs, times, damage and equipment. Your notes and devices stay private.')),
      h('div', { class: 'friend-tools' }, code, addForm())),
    body);
  let shownFor = view.code;
  root.update = (next) => {
    if (!next.signed_in) return false;
    if (next.code !== shownFor) code.replaceChildren(codeBox(next.code));
    shownFor = next.code;
    body.replaceChildren(...lists(next, open, showError));
    return true;
  };
  return root;
}

/** The same profile as one's own, without anything about devices. */
export function friendPage({ person, runs }, open, left) {
  const favorite = mostHunted(runs);
  const latest = [...runs].reverse();
  return h('div', { class: 'account-page' },
    h('header', { class: 'hero profile-hero' },
      portrait(person, 'big-avatar'),
      h('div', { class: 'hero-text' }, h('h1', {}, person.name),
        h('p', { class: 'hero-count' }, latest.length > 0 ? `Last run ${ago(latest[0].started_at_ms)}` : 'No runs yet')),
      favorite && h('div', { class: 'favorite' }, icon(favorite.icon, 'favorite-monster'),
        h('p', {}, h('span', { class: 'muted' }, 'Most hunted'), h('b', {}, favorite.name)))),
    h('div', { class: 'profile' },
      figures(runs),
      h('section', { class: 'profile-pbs' }, h('h2', {}, 'Personal bests'),
        records(runs, open, `No quest cleared yet. The PBs of ${person.name} appear here.`),
        latest.length > 0 && [h('h2', { class: 'next-title' }, 'Latest runs'), runLines(latest, open)]),
      h('section', { class: 'profile-side' },
        runs.length > 0 && [h('h2', {}, 'Weapons'), weapons(runs), h('h2', {}, 'Monsters'), hunted(runs)]),
      h('section', { class: 'profile-devices' },
        h('button', { type: 'button', class: 'button', onclick: () => removeBox(person, left) }, 'Remove friend'))));
}
