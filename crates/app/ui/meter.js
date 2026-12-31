// DPS meter, drawn like the user's own HunterPie theme ("Mon Thème DPS").
import { h } from './format.js';
import { placeOverlay } from './place.js';

const { listen } = window.__TAURI__.event;

// Shown only while the meter is being moved.
const row = (name, rank, color, weapon, attack, element, affinity, damage, dps, percent, share) =>
  ({ name, rank, color, weapon, attack, element, affinity, damage, dps, percent, share, is_self: color === 'self', increasing: true });
const SAMPLE = {
  seconds: 606, deaths: [0, 3], uptime: 82,
  rows: [
    row('Drag to move', 95, 'self', 'weapon-long-sword', 230, 408, 30, 503700, 831, 57, 1),
    row('Example', 64, 'second', 'weapon-bow', 182, 520, 40, 297000, 490, 34, 0.59),
    row('Support', null, 'support', 'weapon-hammer', null, null, null, 81000, 133, 9, 0.16),
  ],
};

const two = (value) => String(value).padStart(2, '0');
const clock = (seconds) => [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60].map(two).join(':');
const capped = (value) => (value > 9999 ? '9,999+' : value.toLocaleString('en-US'));
const thousands = (value) => (value < 1000 ? value : value < 1e6 ? `${(value / 1000).toFixed(1)}K` : `${(value / 1e6).toFixed(1)}M`);

// Pictures are kept from one drawing to the next, so they never blink.
const pictures = new Map();
function picture(key, name) {
  const id = `${key} ${name}`;
  if (!pictures.has(id)) pictures.set(id, h('img', { src: `meter/${name}.svg`, alt: '' }));
  return pictures.get(id);
}

function stats({ attack, element, affinity }) {
  if (attack == null && element == null && affinity == null) return null;
  return h('div', { class: 'stats' },
    h('span', {}, capped(attack ?? 0)),
    // The empty place is kept, so the columns stay aligned.
    h('span', { class: 'element' }, element ? capped(element) : ''),
    h('span', { class: 'affinity' }, affinity == null ? '' : `${affinity}%`));
}

function line(member, index) {
  const { name, rank, color, weapon, damage, dps, percent, share, increasing } = member;
  return h('div', { class: `row ${color} ${member.is_self ? '' : 'other'}` },
    damage > 0 && h('div', { class: 'bar', style: `width:max(1px, ${share * 100}%)` }),
    h('div', { class: 'line' },
      h('b', { class: 'place' }, `${index + 1}.`),
      h('span', { class: 'weapon' }, weapon && picture(index, weapon)),
      stats(member),
      h('span', { class: 'name' }, name, rank != null && [' ', h('small', {}, 'Lv.'), h('b', {}, rank)]),
      h('span', { class: 'damage' },
        h('b', { class: increasing ? 'up' : '' }, dps), h('span', {}, thousands(damage)), h('i', {}, `(${percent}%)`))));
}

let view = null;
let moving = false;
function draw() {
  const shown = moving ? SAMPLE : view;
  document.body.classList.toggle('moving', moving);
  if (!shown) return document.body.replaceChildren();
  document.body.replaceChildren(h('section', { class: 'meter' },
    h('header', {},
      h('span', {}, picture('', 'stopwatch'), clock(shown.seconds)),
      // The user's own uptime, never the others'.
      shown.uptime != null && h('span', { class: 'uptime' }, 'Uptime', h('b', {}, `${shown.uptime}%`)),
      shown.deaths && h('span', {}, picture('', 'skull'), shown.deaths.join('/'))),
    h('div', { class: 'rows' }, shown.rows.map(line))));
}

listen('meter', ({ payload }) => { view = payload; draw(); });
placeOverlay('meter', 392, (value) => { moving = value; draw(); });
