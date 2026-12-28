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

// The app decides the size and place on the screen, in screen pixels. Windows may stretch the
// window over the whole screen, as on handhelds: the content must not grow with it.
let layout = null;
function fit() {
  if (!layout) return;
  const ratio = window.devicePixelRatio;
  const zoom = layout.width / 436 / ratio;
  document.documentElement.style.zoom = zoom;
  document.body.style.translate = `${layout.x / ratio / zoom}px ${layout.y / ratio / zoom}px`;
}
function applyLayout(next) {
  layout = next;
  fit();
}
window.addEventListener('resize', fit);

// A mouse moves the window itself. A finger, or a stretched window, moves the content.
let drag = null;
document.addEventListener('mousedown', () => { if (moving && !layout?.stretched) invoke('drag_overlay'); });
document.addEventListener('pointerdown', (event) => {
  if (!moving || (!layout?.stretched && event.pointerType === 'mouse')) return;
  event.preventDefault();
  document.body.setPointerCapture(event.pointerId);
  drag = { x: event.screenX, y: event.screenY };
});
document.addEventListener('pointermove', (event) => {
  if (!drag) return;
  const ratio = window.devicePixelRatio;
  const dx = Math.round((event.screenX - drag.x) * ratio);
  const dy = Math.round((event.screenY - drag.y) * ratio);
  if (!dx && !dy) return;
  drag = { x: drag.x + dx / ratio, y: drag.y + dy / ratio };
  invoke('shift_overlay', { dx, dy });
});
for (const name of ['pointerup', 'pointercancel']) {
  document.addEventListener(name, () => {
    if (!drag) return;
    drag = null;
    // Stretched, the overlay hides the Done button: letting go is enough.
    if (layout?.stretched) invoke('move_overlay', { moving: false });
  });
}
listen('overlay', ({ payload }) => { view = payload; draw(); });
listen('layout', ({ payload }) => applyLayout(payload));
listen('settings', ({ payload }) => applySettings(payload));
listen('moving', ({ payload }) => { moving = payload; draw(); });
invoke('current_settings').then(applySettings);
invoke('overlay_layout').then((first) => { if (first && !layout) applyLayout(first); });
