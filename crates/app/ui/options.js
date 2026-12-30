// The Options panel, and the settings of each overlay: shown or not, size, place.
import { h } from './format.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

// `shown`, `scale` and the first word of `extra` are the names used in the settings file.
export const OVERLAYS = {
  timer: { title: 'Speedrun timer', shown: 'overlay', scale: 'scale', extra: ['compact', 'Compact, timer only'] },
  monsters: { title: 'Monster HP bar', shown: 'monsters', scale: 'monsters_scale', extra: ['monsters_parts', 'Show monster parts'] },
  meter: { title: 'DPS meter', shown: 'meter', scale: 'meter_scale' },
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

/** The checkbox of an overlay. It can be in several places: all of them follow the settings. */
export function overlaySwitch(name) {
  const { title, shown } = OVERLAYS[name];
  return h('label', { class: 'check' },
    h('input', { type: 'checkbox', 'data-overlay': name, checked: Boolean(settings?.[shown]), onchange: ({ target }) => save({ [shown]: target.checked }) }), title);
}

function build([name, { scale, extra }]) {
  return h('section', { class: 'overlay-options' },
    h('div', { class: 'overlay-head' },
      overlaySwitch(name),
      h('div', { id: `place-${name}`, class: 'place-buttons' },
        h('button', { id: `move-${name}`, type: 'button', class: 'button', onclick: () => call('move_overlay', { moving: moving === name ? null : name }) }, 'Move'),
        h('button', { type: 'button', class: 'button', title: 'Back to its first place', onclick: () => call('reset_overlay_position', { overlay: name }) }, 'Reset'))),
    h('div', { id: `more-${name}`, class: 'more' },
      h('label', { class: 'range' }, 'Size',
        h('input', { id: `scale-${name}`, type: 'range', min: 0.5, max: 2, step: 0.05, oninput: ({ target }) => save({ [scale]: Number(target.value) }) }),
        h('output', { id: `scale-value-${name}` })),
      extra && h('label', { class: 'check' },
        h('input', { id: `set-${extra[0]}`, type: 'checkbox', onchange: ({ target }) => save({ [extra[0]]: target.checked }) }), extra[1])));
}

/** Settings that belong to no overlay. */
const OTHERS = ['notices', 'discord'];

function showSettings(next) {
  settings = next;
  for (const name of OTHERS) $(`set-${name}`).checked = settings[name];
  for (const [name, { shown, scale, extra }] of Object.entries(OVERLAYS)) {
    for (const box of document.querySelectorAll(`[data-overlay=${name}]`)) box.checked = settings[shown];
    for (const part of ['more', 'place']) $(`${part}-${name}`).hidden = !settings[shown];
    $(`scale-${name}`).value = settings[scale];
    $(`scale-value-${name}`).textContent = `${Math.round(settings[scale] * 100)}%`;
    if (extra) $(`set-${extra[0]}`).checked = settings[extra[0]];
    // An overlay that is turned off must not stay on screen as an example.
    if (moving === name && !settings[shown]) call('move_overlay', { moving: null });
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
  $('overlays').append(...Object.entries(OVERLAYS).map(build));
  $('options-button').addEventListener('click', () => ($('options-panel').hidden ? openOptions() : closeOptions()));
  for (const name of OTHERS) $(`set-${name}`).addEventListener('change', ({ target }) => save({ [name]: target.checked }));
  listen('settings', ({ payload }) => showSettings(payload));
  listen('moving', ({ payload }) => showMoving(payload));
  invoke('current_settings').then(showSettings, showError);
}
