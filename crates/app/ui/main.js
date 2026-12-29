import { accountButton, accountPage } from './account.js';
import { h } from './format.js';
import { homePage } from './home.js';
import { library, listPage } from './list.js';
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
/** The page behind an open run: home, list or account. */
let place = 'home';
/** Where the account page goes back to. */
let before = 'home';
let openRun = null;
const scroll = { home: 0, list: 0, account: 0 };

export function showError(error) {
  $('error').textContent = String(error);
  $('error').hidden = false;
}

function show(content, position) {
  $('back').hidden = !openRun && place !== 'account';
  $('home').setAttribute('aria-pressed', String(place === 'home'));
  document.body.dataset.place = place;
  page.replaceChildren(content);
  page.scrollTop = position;
}

function drawLibrary() {
  $('library').replaceChildren(...library(runs, () => go('list')));
}

async function pageContent() {
  if (place === 'account') return accountPage(account = await invoke('account'), runs, showRun, showError);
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
    if (!openRun && place === wanted) show(content, scroll[place]);
  } catch (error) {
    showError(error);
  }
}

const keepScroll = () => { if (!openRun) scroll[place] = page.scrollTop; };

/** Opens a page from its top, after saving a note being written. */
async function go(next) {
  await page.firstElementChild?.leave?.();
  keepScroll();
  if (next === 'account' && place !== 'account') before = place;
  openRun = null;
  place = next;
  scroll[next] = 0;
  await draw();
}

/** From a run to the page behind it, or from the account to the page before. */
async function back() {
  await page.firstElementChild?.leave?.();
  if (openRun) openRun = null;
  else place = before;
  await draw();
}

function followAccount(next) {
  account = next;
  $('account').replaceChildren(accountButton(account, () => go('account')));
  if (place === 'account' && !openRun) page.firstElementChild?.update?.(account, runs);
}

async function showRun(id) {
  keepScroll();
  openRun = id;
  try {
    const details = await invoke('run_details', { id });
    if (openRun !== id) return;
    show(runPage(details, {
      load: (other) => invoke('run_details', { id: other }),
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
$('home').addEventListener('click', () => go('home'));
const canGoBack = () => openRun || place === 'account';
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

function showStatus(next) {
  status = next;
  const { text, recording, error } = next;
  if (place === 'home' && !openRun) page.firstElementChild?.setStatus?.(next);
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
listen('account', ({ payload }) => followAccount(payload));
invoke('account').then(followAccount, showError);
invoke('current_status').then(showStatus, showError);
setupOverlays(showError);
setupUpdates(opening());
draw();
