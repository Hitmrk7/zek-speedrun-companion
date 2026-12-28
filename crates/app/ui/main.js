import { h } from './format.js';
import { library, listPage } from './list.js';
import { opening } from './opening.js';
import { runPage } from './run.js';
import { closeOptions, setupUpdates } from './update.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const page = $('page');

let runs = [];
let openRun = null;
let listScroll = 0;

export function showError(error) {
  $('error').textContent = String(error);
  $('error').hidden = false;
}

function show(content, scroll) {
  $('back').hidden = !openRun;
  page.replaceChildren(content);
  page.scrollTop = scroll;
}

function drawLibrary() {
  $('library').replaceChildren(...library(runs, () => { listScroll = 0; leave(); }));
}

async function showList() {
  openRun = null;
  try {
    runs = await invoke('list_runs');
    drawLibrary();
    if (!openRun) show(listPage(runs, showRun, () => { listScroll = 0; showList(); }), listScroll);
  } catch (error) {
    showError(error);
  }
}

/** Back to the list, after saving a note being written. */
async function leave() {
  await page.firstElementChild?.leave?.();
  await showList();
}

async function showRun(id) {
  if (!openRun) listScroll = page.scrollTop;
  openRun = id;
  try {
    const details = await invoke('run_details', { id });
    if (openRun !== id) return;
    show(runPage(details, {
      load: (other) => invoke('run_details', { id: other }),
      saveNote: (text) => invoke('save_note', { id, text }),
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
  if (!openRun || $('update-dialog').open || document.querySelector('.panel:not([hidden])')) return;
  // Escape first closes an open menu.
  if (CSS.supports('selector(:open)') && document.querySelector('select:open')) return;
  if (event.key === 'Escape' || (event.altKey && event.key === 'ArrowLeft')) {
    event.preventDefault();
    leave();
  }
});
addEventListener('mouseup', (event) => { if (openRun && event.button === 3) leave(); });

const appWindow = window.__TAURI__.window.getCurrentWindow();
$('minimize').addEventListener('click', () => appWindow.minimize());
$('maximize').addEventListener('click', () => appWindow.toggleMaximize());
$('close').addEventListener('click', () => appWindow.close());

function showStatus({ text, recording, error }) {
  $('status').replaceChildren(h('span', { class: recording ? 'dot on' : 'dot' }), text);
  if (error) showError(error);
}

// Overlay settings
let moving = null;
const MOVE = { timer: ['move', 'Move timer'], monsters: ['move-monsters', 'Move bar'] };

function showSettings(settings) {
  $('set-overlay').checked = settings.overlay;
  $('set-compact').checked = settings.compact;
  $('set-scale').value = settings.scale;
  $('scale-value').textContent = `${Math.round(settings.scale * 100)}%`;
  $('set-monsters').checked = settings.monsters;
  $('set-monsters-scale').value = settings.monsters_scale;
  $('monsters-scale-value').textContent = `${Math.round(settings.monsters_scale * 100)}%`;
}

function saveSettings() {
  invoke('change_settings', {
    overlay: $('set-overlay').checked,
    compact: $('set-compact').checked,
    scale: Number($('set-scale').value),
    monsters: $('set-monsters').checked,
    monstersScale: Number($('set-monsters-scale').value),
  }).catch(showError);
}

function showMoving(value) {
  moving = value;
  for (const [name, [id, label]] of Object.entries(MOVE)) {
    $(id).textContent = moving === name ? 'Done' : label;
    $(id).classList.toggle('primary', moving === name);
  }
  $('move-help').hidden = !moving;
}

$('overlay-button').addEventListener('click', () => {
  closeOptions();
  const panel = $('overlay-panel');
  panel.hidden = !panel.hidden;
  $('overlay-button').setAttribute('aria-expanded', String(!panel.hidden));
  if (panel.hidden && moving) invoke('move_overlay', { moving: null }).catch(showError);
});
$('set-overlay').addEventListener('change', saveSettings);
$('set-compact').addEventListener('change', saveSettings);
$('set-scale').addEventListener('input', saveSettings);
$('set-monsters').addEventListener('change', saveSettings);
$('set-monsters-scale').addEventListener('input', saveSettings);
for (const [name, [id]] of Object.entries(MOVE)) {
  $(id).addEventListener('click', () => invoke('move_overlay', { moving: moving === name ? null : name }).catch(showError));
}
$('reset').addEventListener('click', () => invoke('reset_overlay_position', { overlay: 'timer' }).catch(showError));
$('reset-monsters').addEventListener('click', () => invoke('reset_overlay_position', { overlay: 'monsters' }).catch(showError));

listen('status', ({ payload }) => showStatus(payload));
listen('settings', ({ payload }) => showSettings(payload));
listen('moving', ({ payload }) => showMoving(payload));
// An open run is left as it is, so a note being written is never lost.
listen('runs-changed', async () => {
  if (!openRun) return showList();
  runs = await invoke('list_runs');
  drawLibrary();
});
invoke('current_status').then(showStatus, showError);
invoke('current_settings').then(showSettings, showError);
setupUpdates(() => { if (!$('overlay-panel').hidden) $('overlay-button').click(); }, opening());
showList();
