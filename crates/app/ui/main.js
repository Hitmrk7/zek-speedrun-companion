import { accountButton, accountPage } from './account.js';
import { h } from './format.js';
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
let openRun = null;
let account = null;
let accountOpen = false;
let listScroll = 0;

export function showError(error) {
  $('error').textContent = String(error);
  $('error').hidden = false;
}

function show(content, scroll) {
  $('back').hidden = !openRun && !accountOpen;
  document.body.classList.toggle('on-account', accountOpen);
  page.replaceChildren(content);
  page.scrollTop = scroll;
}

function drawLibrary() {
  $('library').replaceChildren(...library(runs, () => { listScroll = 0; accountOpen = false; leave(); }));
}

async function showList() {
  openRun = null;
  try {
    runs = await invoke('list_runs');
    drawLibrary();
    if (!openRun && !accountOpen) show(listPage(runs, showRun, () => { listScroll = 0; showList(); }), listScroll);
  } catch (error) {
    showError(error);
  }
}

/** Back to the list, after saving a note being written. */
async function leave() {
  await page.firstElementChild?.leave?.();
  // A run opened from the profile goes back to it.
  if (openRun && accountOpen) return showAccount();
  accountOpen = false;
  await showList();
}

async function showAccount() {
  if (!openRun && !accountOpen) listScroll = page.scrollTop;
  await page.firstElementChild?.leave?.();
  openRun = null;
  accountOpen = true;
  try {
    [account, runs] = await Promise.all([invoke('account'), invoke('list_runs')]);
    if (openRun || !accountOpen) return;
    drawLibrary();
    show(accountPage(account, runs, showRun, showError), 0);
    page.focus();
  } catch (error) {
    accountOpen = false;
    showError(error);
  }
}

function followAccount(next) {
  account = next;
  $('account').replaceChildren(accountButton(account, showAccount));
  if (accountOpen && !openRun) page.firstElementChild?.update?.(account, runs);
}

async function showRun(id) {
  if (!openRun && !accountOpen) listScroll = page.scrollTop;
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
$('back').addEventListener('click', leave);
// Escape, Alt+Left and the back button of the mouse also go back.
addEventListener('keydown', (event) => {
  if ((!openRun && !accountOpen) || document.querySelector('dialog[open]') || document.querySelector('.panel:not([hidden])')) return;
  // Escape first closes an open menu.
  if (CSS.supports('selector(:open)') && document.querySelector('select:open')) return;
  if (event.key === 'Escape' || (event.altKey && event.key === 'ArrowLeft')) {
    event.preventDefault();
    leave();
  }
});
addEventListener('mouseup', (event) => { if ((openRun || accountOpen) && event.button === 3) leave(); });

const appWindow = window.__TAURI__.window.getCurrentWindow();
$('minimize').addEventListener('click', () => appWindow.minimize());
$('maximize').addEventListener('click', () => appWindow.toggleMaximize());
$('close').addEventListener('click', () => appWindow.close());

function showStatus({ text, recording, error }) {
  $('status').replaceChildren(h('span', { class: recording ? 'dot on' : 'dot' }), text);
  if (error) showError(error);
}

listen('status', ({ payload }) => showStatus(payload));
// An open run is left as it is, so a note being written is never lost.
listen('runs-changed', async () => {
  if (!openRun && !accountOpen) {
    listScroll = page.scrollTop;
    return showList();
  }
  runs = await invoke('list_runs');
  drawLibrary();
  if (!openRun && account) page.firstElementChild?.update?.(account, runs, true);
});
listen('account', ({ payload }) => followAccount(payload));
invoke('account').then(followAccount, showError);
invoke('current_status').then(showStatus, showError);
setupOverlays(showError);
setupUpdates(opening());
showList();
