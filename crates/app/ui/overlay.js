import { DASH, diff, h, icon, time } from './format.js';
import { noticeText } from './notices.js';
import { placeOverlay } from './place.js';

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
/** A record beaten by the group, shown between two quests. */
let notice = null;

function noticeCard() {
  const text = noticeText(notice);
  return h('div', { class: 'box notice' }, icon(notice.icon, 'notice-icon'),
    h('div', {}, h('b', {}, text.title), h('span', {}, notice.quest),
      h('span', {}, h('b', { class: 'gold' }, text.time), ' ', h('span', { class: 'ahead' }, text.gain))));
}

function draw() {
  const shown = moving ? SAMPLE : view;
  document.body.classList.toggle('compact', compact);
  document.body.classList.toggle('moving', moving);
  if (notice && !moving) return document.body.replaceChildren(noticeCard());
  if (!shown) return document.body.replaceChildren();
  const [whole, tenth] = time(shown.timer_ms).split('.');
  const color = COLORS[shown.color];
  const row = (entry, index) => h('div', {
    class: ['row', shown.by_monster && 'with-dps', entry.current && 'current', entry.time == null && !entry.current && 'waiting',
      !moving && entry.time != null && previous[index] === null && 'flash'].filter(Boolean).join(' '),
  }, h('span', {}, entry.name), h('span', { class: 'pb' }, time(entry.pb)),
  h('span', { class: COLORS[entry.color] }, diff(entry.diff)),
  h('span', {}, entry.time == null ? (entry.current || shown.color !== 'white' ? '' : DASH) : time(entry.time)),
  shown.by_monster && h('span', { class: 'dps' }, entry.dps?.toLocaleString('en-US') ?? ''));

  const timer = h('div', { class: 'timer' },
    compact && shown.diff != null && h('span', { class: `gap ${color}` }, diff(shown.diff)),
    h('div', { class: `big ${color}` }, whole, h('span', {}, `.${tenth}`)));
  const box = document.querySelector('.box');
  const key = JSON.stringify([shown.title, shown.status, shown.rows, compact, moving]);
  // Only the timer changes most of the time: the rest is kept so its animation is not cut.
  if (box?.dataset.key === key) return box.lastElementChild.replaceWith(timer);
  const next = h('div', { class: 'box' },
    !compact && h('div', { class: 'head' }, h('img', { src: 'logo.svg', alt: '' }),
      h('span', {}, shown.title), h('span', {}, shown.status)),
    !compact && h('div', { class: 'rows' },
      h('div', { class: shown.by_monster ? 'row labels with-dps' : 'row labels' }, [shown.by_monster ? 'Monster' : 'HP', 'PB', 'Diff', 'Time', shown.by_monster && 'DPS'].filter(Boolean).map((label) => h('span', {}, label))),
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

// The timer always comes first.
listen('overlay', ({ payload }) => { view = payload; notice = null; draw(); });
listen('notice', ({ payload }) => { notice = payload; draw(); });
listen('settings', ({ payload }) => applySettings(payload));
placeOverlay('timer', 436, (value) => { moving = value; draw(); });
invoke('current_settings').then(applySettings);
