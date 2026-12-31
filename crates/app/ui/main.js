import { accountButton, accountPage } from './account.js';
import { showBrand } from './brand.js';
import { h } from './format.js';
import { friendPage, friendsPage } from './friends.js';
import { homePage } from './home.js';
import { leaderboardPage } from './leaderboard.js';
import { library, listPage } from './list.js';
import { setupNotices } from './notices.js';
import { opening } from './opening.js';
import { runPage } from './run.js';
import { setupOverlays } from './options.js';
import { setupUpdates } from './update.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const page = $('page');

let runs = [];
let account = null;
let status = { text: '', recording: false };
/** The page behind an open run: home, list, account, leaderboard, friends or friend. */
let place = 'home';
/** Where these pages go back to. The others are in the menu. */
const before = { account: 'home', friend: 'friends' };
let openRun = null;
/** The friend whose profile is shown. */
let friendId = null;
const scroll = {};
const SHARED = ['leaderboard', 'friends', 'friend'];

export function showError(error) {
  $('error').textContent = String(error);
  $('error').hidden = false;
}

const canGoBack = () => openRun || place in before;

function show(content, position) {
  $('back').hidden = !canGoBack();
  for (const name of ['home', 'leaderboard', 'friends']) $(name).setAttribute('aria-pressed', String(place === name || (name === 'friends' && place === 'friend')));
  document.body.dataset.place = place;
  page.replaceChildren(content);
  page.scrollTop = position;
}

function drawLibrary() {
  $('library').replaceChildren(...library(runs, () => go('list')));
}

async function pageContent() {
  if (place === 'account') return accountPage(account = await invoke('account'), runs, showRun, showError);
  if (place === 'friends') return friendsPage(await invoke('friends'), showFriend, () => go('account'), showError);
  if (place === 'friend') return friendPage(await invoke('friend_profile', { id: friendId }), (id) => showRun(id, friendId), () => go('friends'));
  if (place === 'leaderboard') return leaderboardPage(await invoke('leaderboard'), showRun, () => go('account'), () => go('friends'));
  if (place === 'list') return listPage(runs, showRun, () => go('list'));
  const newest = runs.reduce((last, run) => (last && last.started_at_ms > run.started_at_ms ? last : run), null);
  const [home, latest] = await Promise.all([invoke('home_page'), newest && invoke('run_details', { id: newest.id })]);
  return homePage({ home, latest, runs, status, open: showRun });
}

/** Shows the current page again, with fresh runs. */
async function draw() {
  const wanted = place;
  try {
    runs = await invoke('list_runs');
    drawLibrary();
    const content = await pageContent();
    if (!openRun && place === wanted) show(content, scroll[place] ?? 0);
  } catch (error) {
    // The friend was removed, here or on their side.
    if (place === 'friend') return go('friends');
    showError(error);
  }
}

const keepScroll = () => { if (!openRun) scroll[place] = page.scrollTop; };

/** Opens a page from its top, after saving a note being written. */
async function go(next) {
  await page.firstElementChild?.leave?.();
  keepScroll();
  // Never a page that would come back here.
  if (next === 'account' && !(place in before)) before.account = place;
  if (next === 'friend' && !(place in before)) before.friend = place;
  openRun = null;
  place = next;
  scroll[next] = 0;
  await draw();
  if (SHARED.includes(next)) invoke('refresh_friends').catch(showError);
}

function showFriend(id) {
  friendId = id;
  return go('friend');
}

/** From a run to the page behind it, or from the account to the page before. */
async function back() {
  await page.firstElementChild?.leave?.();
  if (openRun) openRun = null;
  else place = before[place];
  await draw();
}

function followAccount(next) {
  account = next;
  showBrand(account.user);
  $('account').replaceChildren(accountButton(account, () => go('account')));
  if (place === 'account' && !openRun) page.firstElementChild?.update?.(account, runs);
}

/** `friend`: whose run it is, or nothing for one's own. */
async function showRun(id, friend = null) {
  keepScroll();
  openRun = id;
  // A run can be compared with one of another hunter: `whose` is null for one's own.
  const load = (run, whose = friend) => (whose ? invoke('friend_run_details', { friend: whose, id: run }) : invoke('run_details', { id: run }));
  try {
    const [details, owner] = await Promise.all([load(id), friend && invoke('friends').then(({ friends }) => friends.find((other) => other.id === friend)?.name)]);
    if (openRun !== id) return;
    show(runPage(details, {
      load,
      owner,
      share: () => invoke('share_run', { id }),
      saveNote: (text, previous) => invoke('save_note', { id, text, previous }),
    }), 0);
    page.focus();
  } catch (error) {
    openRun = null;
    showError(error);
  }
}

page.addEventListener('scroll', () => document.body.classList.toggle('scrolled', page.scrollTop > 8));
$('back').addEventListener('click', back);
for (const name of ['home', 'leaderboard', 'friends']) $(name).addEventListener('click', () => go(name));
// Escape, Alt+Left and the back button of the mouse also go back.
addEventListener('keydown', (event) => {
  if (!canGoBack() || document.querySelector('dialog[open]') || document.querySelector('.panel:not([hidden])')) return;
  // Escape first closes an open menu.
  if (CSS.supports('selector(:open)') && document.querySelector('select:open')) return;
  if (event.key === 'Escape' || (event.altKey && event.key === 'ArrowLeft')) {
    event.preventDefault();
    back();
  }
});
addEventListener('mouseup', (event) => { if (canGoBack() && event.button === 3) back(); });

const appWindow = window.__TAURI__.window.getCurrentWindow();
$('minimize').addEventListener('click', () => appWindow.minimize());
$('maximize').addEventListener('click', () => appWindow.toggleMaximize());
$('close').addEventListener('click', () => appWindow.close());

$('launch').addEventListener('click', async () => {
  const button = $('launch');
  button.disabled = true;
  button.textContent = 'Starting…';
  await invoke('launch_game').catch(showError);
  // Steam can take a while. The button leaves by itself once the game is there.
  setTimeout(() => {
    button.disabled = false;
    button.textContent = 'Launch Wilds';
  }, 10000);
});

function showStatus(next) {
  status = next;
  const { text, recording, error } = next;
  if (place === 'home' && !openRun) page.firstElementChild?.setStatus?.(next);
  // Without the game, one click starts it.
  $('launch').hidden = !next.game_closed;
  $('status').replaceChildren(h('span', { class: recording ? 'dot on' : 'dot' }), text);
  if (error) showError(error);
}

listen('status', ({ payload }) => showStatus(payload));
// An open run is left as it is, so a note being written is never lost.
listen('runs-changed', async () => {
  keepScroll();
  if (!openRun) return draw();
  runs = await invoke('list_runs');
  drawLibrary();
});
async function followFriends() {
  const view = await invoke('friends');
  $('requests').textContent = String(view.received.length);
  $('requests').hidden = view.received.length === 0;
  $('requests').title = `Friend requests: ${view.received.length}`;
  if (openRun || !SHARED.includes(place)) return;
  if (place === 'friends' && page.firstElementChild?.update?.(view)) return;
  keepScroll();
  await draw();
}

listen('friends', () => followFriends().catch(showError));
followFriends().catch(showError);
listen('account', ({ payload }) => followAccount(payload));
const signedIn = invoke('account');
signedIn.then(followAccount, showError);
invoke('current_status').then(showStatus, showError);
setupOverlays(showError);
setupNotices(async (id, friend) => { await page.firstElementChild?.leave?.(); return showRun(id, friend); }, showError);
setupUpdates(opening(signedIn.then(({ user }) => user, () => null)));
draw();
