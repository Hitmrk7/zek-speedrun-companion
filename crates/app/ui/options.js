// The Options panel, and the settings of each overlay: shown or not, size, opacity, place.
import { h } from './format.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

// `shown`, `scale`, `opacity` and the first word of `extra` are the names used in the settings file.
export const OVERLAYS = {
  timer: { title: 'Speedrun timer', shown: 'overlay', scale: 'scale', opacity: 'opacity', extra: ['compact', 'Compact, timer only'] },
  monsters: { title: 'Monster HP bar', shown: 'monsters', scale: 'monsters_scale', opacity: 'monsters_opacity', extra: ['monsters_parts', 'Show monster parts'] },
  meter: { title: 'DPS meter', shown: 'meter', scale: 'meter_scale', opacity: 'meter_opacity' },
  hitzones: { title: 'Hitzones', shown: 'hitzones', scale: 'hitzones_scale', opacity: 'hitzones_opacity' },
  drops: { title: 'Drops', shown: 'drops', scale: 'drops_scale', opacity: 'drops_opacity' },
};

let settings = null;
let moving = null;
let showError = console.error;
const call = (command, options) => invoke(command, options).catch(showError);

function save(change) {
  // Not loaded yet: saving now would replace the user's settings with default ones.
  if (!settings) return;
  settings = { ...settings, ...change };
  call('change_settings', { settings });
}

/** Hides everything at once. Each overlay keeps its own checkbox for later, and runs are still saved. */
export function allSwitch() {
  return h('label', { class: 'check all-overlays', title: 'Runs are saved even when nothing is shown' },
    h('input', { type: 'checkbox', 'data-all-overlays': '', checked: settings?.overlays !== false, onchange: ({ target }) => save({ overlays: target.checked }) }), 'Show overlays on the game');
}

/** The checkbox of an overlay. It can be in several places: all of them follow the settings. */
export function overlaySwitch(name) {
  const { title, shown } = OVERLAYS[name];
  return h('label', { class: 'check' },
    h('input', { type: 'checkbox', 'data-overlay': name, checked: Boolean(settings?.[shown]), disabled: settings?.overlays === false, onchange: ({ target }) => save({ [shown]: target.checked }) }), title);
}

function slider(kind, name, label, setting, least, most) {
  return h('label', { class: 'range' }, h('span', {}, label),
    h('input', { id: `${kind}-${name}`, type: 'range', min: least, max: most, step: 0.05, oninput: ({ target }) => save({ [setting]: Number(target.value) }) }),
    h('output', { id: `${kind}-value-${name}` }));
}

function build([name, { scale, opacity, extra }]) {
  return h('section', { class: 'overlay-options' },
    h('div', { class: 'overlay-head' },
      overlaySwitch(name),
      h('div', { id: `place-${name}`, class: 'place-buttons' },
        h('button', { id: `move-${name}`, type: 'button', class: 'button', onclick: () => call('move_overlay', { moving: moving === name ? null : name }) }, 'Move'),
        h('button', { type: 'button', class: 'button', title: 'Back to its first place', onclick: () => call('reset_overlay_position', { overlay: name }) }, 'Reset'))),
    h('div', { id: `more-${name}`, class: 'more' },
      slider('scale', name, 'Size', scale, 0.5, 2),
      slider('opacity', name, 'Opacity', opacity, 0.2, 1),
      extra && h('label', { class: 'check' },
        h('input', { id: `set-${extra[0]}`, type: 'checkbox', onchange: ({ target }) => save({ [extra[0]]: target.checked }) }), extra[1])));
}

/** Settings that belong to no overlay. */
const OTHERS = ['notices', 'discord', 'with_game'];

function showSettings(next) {
  settings = next;
  for (const name of OTHERS) $(`set-${name}`).checked = settings[name];
  for (const box of document.querySelectorAll('[data-all-overlays]')) box.checked = settings.overlays;
  for (const [name, { shown, scale, opacity, extra }] of Object.entries(OVERLAYS)) {
    const visible = settings.overlays && settings[shown];
    for (const box of document.querySelectorAll(`[data-overlay=${name}]`)) {
      box.checked = settings[shown];
      box.disabled = !settings.overlays;
    }
    for (const part of ['more', 'place']) $(`${part}-${name}`).hidden = !visible;
    for (const [kind, setting] of [['scale', scale], ['opacity', opacity]]) {
      $(`${kind}-${name}`).value = settings[setting];
      $(`${kind}-value-${name}`).textContent = `${Math.round(settings[setting] * 100)}%`;
    }
    if (extra) $(`set-${extra[0]}`).checked = settings[extra[0]];
    // An overlay that is turned off must not stay on screen as an example.
    if (moving === name && !visible) call('move_overlay', { moving: null });
  }
}

function showMoving(value) {
  moving = value;
  for (const name of Object.keys(OVERLAYS)) {
    $(`move-${name}`).textContent = moving === name ? 'Done' : 'Move';
    $(`move-${name}`).classList.toggle('primary', moving === name);
  }
  $('move-help').hidden = !moving;
}

export function openOptions() {
  $('options-panel').hidden = false;
  $('options-button').setAttribute('aria-expanded', 'true');
}

export function closeOptions() {
  $('options-panel').hidden = true;
  $('options-button').setAttribute('aria-expanded', 'false');
  if (moving) call('move_overlay', { moving: null });
}

export function setupOverlays(onError) {
  showError = onError;
  $('overlays').append(allSwitch(), ...Object.entries(OVERLAYS).map(build));
  $('options-button').addEventListener('click', () => ($('options-panel').hidden ? openOptions() : closeOptions()));
  for (const name of OTHERS) $(`set-${name}`).addEventListener('change', ({ target }) => save({ [name]: target.checked }));
  listen('settings', ({ payload }) => showSettings(payload));
  listen('moving', ({ payload }) => showMoving(payload));
  invoke('current_settings').then(showSettings, showError);
}
