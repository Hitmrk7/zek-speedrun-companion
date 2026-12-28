import { DASH, diff, h, time } from './format.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const COLORS = { white: 'white', ahead: 'ahead', behind: 'behind', pb: 'gold' };

// Shown only while the overlay is being moved.
const SAMPLE = {
  title: 'Drag to move', status: 'Example', timer_ms: 151900, diff: -4200, color: 'ahead',
  rows: [
    { name: '75%', pb: 74000, time: 71300, diff: -2700, color: 'ahead', current: false },
    { name: '50%', pb: 148800, time: 144600, diff: -4200, color: 'ahead', current: false },
    { name: '25%', pb: 227500, time: null, diff: null, color: 'white', current: true },
    { name: 'End', pb: 308400, time: null, diff: null, color: 'white', current: false },
  ],
};

let view = null;
let compact = false;
let moving = false;
let previous = [];

function draw() {
  const shown = moving ? SAMPLE : view;
  document.body.classList.toggle('compact', compact);
  document.body.classList.toggle('moving', moving);
  if (!shown) return document.body.replaceChildren();
  const [whole, tenth] = time(shown.timer_ms).split('.');
  const color = COLORS[shown.color];
  const row = (entry, index) => h('div', {
    class: ['row', entry.current && 'current', entry.time == null && !entry.current && 'waiting',
      !moving && entry.time != null && previous[index] === null && 'flash'].filter(Boolean).join(' '),
  }, h('span', {}, entry.name), h('span', { class: 'pb' }, time(entry.pb)),
  h('span', { class: COLORS[entry.color] }, diff(entry.diff)),
  h('span', {}, entry.time == null ? (entry.current || shown.color !== 'white' ? '' : DASH) : time(entry.time)));

  const timer = h('div', { class: 'timer' },
    compact && shown.diff != null && h('span', { class: `gap ${color}` }, diff(shown.diff)),
    h('div', { class: `big ${color}` }, whole, h('span', {}, `.${tenth}`)));
  const box = document.querySelector('.box');
  const key = JSON.stringify([shown.title, shown.status, shown.rows, compact, moving]);
  // Only the timer changes most of the time: the rest is kept so its animation is not cut.
  if (box?.dataset.key === key) return box.lastElementChild.replaceWith(timer);
  const next = h('div', { class: 'box' },
    !compact && h('div', { class: 'head' }, h('img', { src: 'logo.svg#svgView(viewBox(0,0,520,555))', alt: '' }),
      h('span', {}, shown.title), h('span', {}, shown.status)),
    !compact && h('div', { class: 'rows' },
      h('div', { class: 'row labels' }, ['HP', 'PB', 'Diff', 'Time'].map((label) => h('span', {}, label))),
      shown.rows.map(row)),
    timer);
  next.dataset.key = key;
  document.body.replaceChildren(next);
  if (!moving) previous = shown.rows.map((entry) => entry.time);
}

function applySettings(settings) {
  compact = settings.compact;
  draw();
}

// The app sizes the window for the screen: the content follows its width.
function fit() {
  document.documentElement.style.zoom = window.innerWidth / 436;
}
window.addEventListener('resize', fit);
fit();

document.addEventListener('mousedown', () => { if (moving) invoke('drag_overlay'); });
listen('overlay', ({ payload }) => { view = payload; draw(); });
listen('settings', ({ payload }) => applySettings(payload));
listen('moving', ({ payload }) => { moving = payload; draw(); });
invoke('current_settings').then(applySettings);
