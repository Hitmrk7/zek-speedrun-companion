// Monster HP bar, drawn like the user's own HunterPie theme ("Mon Thème DPS").
import { h, icon } from './format.js';
import { placeOverlay } from './place.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// Shown only while the bar is being moved.
const SAMPLE = {
  cards: [],
  target: {
    icon: 'monster-26', name: 'Drag to move', tempered: false, arch_tempered: false, frenzied: false,
    crown: 'gold', types: ['Example'], weaknesses: ['Ice'], enraged: true,
    health: 14820, max_health: 26000, stamina: 0.62, capture: 0.2, capturable: false,
    ailments: [{ name: 'Poison', color: 'poison', count: 0, share: 0.7, seconds: null }],
    parts: [
      { name: 'Head', kind: 'breakable', count: 0, done: false, current: 320, max: 800, flinch: 0.375, damage: 0.4 },
      { name: 'Tail', kind: 'severable', count: 0, done: false, current: 900, max: 2000, flinch: 0.57, damage: 0.45 },
    ],
  },
};

const number = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });
const percent = (share) => `${Math.round(share * 100)}%`;
const clock = (seconds) => [Math.floor(seconds / 60), seconds % 60].map((part) => String(part).padStart(2, '0')).join(':');
const fill = (className, share) => h('i', { class: className, style: `width:max(1px, ${share * 100}%)` });

// Pictures are kept from one drawing to the next, so they never blink.
let kept = new Map();
let next = new Map();
function keep(key, build) {
  const element = next.get(key) ?? kept.get(key) ?? build();
  next.set(key, element);
  return element;
}

const crown = (monster) => monster.crown && h('img', { class: 'crown', src: `monsters/crown-${monster.crown}.svg`, alt: '' });
function portrait(monster) {
  const variant = [monster.arch_tempered ? 'arch' : monster.tempered && 'tempered', monster.frenzied && 'frenzied'];
  return h('div', { class: 'portrait' }, h('b', { class: variant.filter(Boolean).join(' ') }), icon(monster.icon));
}
function life(monster) {
  const share = Math.min(1, monster.health / monster.max_health);
  return { share, tone: share <= 0.3 ? 'low' : share <= 0.5 ? 'mid' : 'high' };
}

function ailment({ name, color, count, share, seconds }) {
  return h('div', { class: `pill ${color} ${seconds == null ? '' : 'active'}` },
    h('span', {}, name), count > 0 && h('em', {}, `×${count}`),
    h('div', { class: 'gauge' }, fill('', share)),
    h('span', { class: 'value' }, seconds == null ? percent(share) : clock(seconds)));
}

const DONE = { breakable: 'broken', severable: 'severed' };
function part({ name, kind, count, done, current, max, flinch, damage }) {
  return h('div', { class: done ? `part ${kind} done` : `part ${kind}` },
    h('div', {}, h('span', {}, name), count > 0 && h('small', {}, `×${count}`), done && h('em', {}, '✓'),
      h('small', { class: 'left' }, done ? DONE[kind] : `${number.format(current)}/${number.format(max)}`)),
    h('div', { class: 'thin' }, fill('', flinch)),
    damage != null && h('div', { class: 'thin damage' }, fill('', done ? 1 : damage)));
}

function panel(monster) {
  const { share, tone } = life(monster);
  const { types, weaknesses, enraged, capture, capturable } = monster;
  const head = JSON.stringify(['head', monster.icon, monster.name, monster.tempered, monster.arch_tempered, monster.frenzied, monster.crown, types, weaknesses, enraged]);
  return h('section', { class: 'panel' },
    h('header', {},
      keep(head, () => h('div', { class: 'title' }, portrait(monster), h('div', {},
        h('div', { class: 'name' }, crown(monster), h('span', {}, monster.name)),
        h('div', { class: 'tags' },
          types.map((type) => h('span', { class: 'type' }, type)),
          weaknesses.map((element) => h('span', { class: element.toLowerCase() },
            h('img', { src: `monsters/element-${element.toLowerCase()}.svg`, alt: '' }), element)),
          enraged && h('span', { class: 'rage' }, 'ENRAGED'))))),
      h('div', { class: 'percent' }, Math.floor(share * 100), h('small', {}, '%'))),
    h('div', { class: `hp ${tone}` }, fill('fill', share), h('div', { class: 'ticks' }, Array.from({ length: 10 }, () => h('s'))),
      capture != null && h('div', { class: capturable ? 'capture ready' : 'capture', style: `left:${capture * 100}%` },
        h('span', {}, capturable ? 'capturable!' : 'capture'))),
    monster.stamina != null && h('div', { class: 'stamina' }, fill('', monster.stamina)),
    h('div', { class: 'numbers' },
      h('span', {}, h('b', {}, number.format(monster.health)), ` / ${number.format(monster.max_health)}`),
      monster.stamina != null && h('span', {}, 'Stamina ', h('b', {}, percent(monster.stamina)))),
    h('div', { class: 'ailments' }, monster.ailments.map(ailment)),
    showParts && h('div', { class: 'parts' }, monster.parts.map(part)));
}

function card(monster, index) {
  const { share, tone } = life(monster);
  const picture = JSON.stringify([index, monster.icon, monster.tempered, monster.arch_tempered, monster.frenzied, monster.crown]);
  return h('div', { class: 'card' },
    keep(picture, () => h('div', {}, h('div', { class: 'crown-line' }, crown(monster)), portrait(monster))),
    h('p', {}, monster.name),
    h('div', { class: `mini ${tone}` }, fill('', share)),
    h('small', {}, `${Math.floor(share * 100)}%`));
}

let view = null;
let moving = false;
let showParts = true;
function draw() {
  const shown = moving ? SAMPLE : view;
  document.body.classList.toggle('moving', moving);
  if (!shown) return document.body.replaceChildren();
  next = new Map();
  document.body.replaceChildren(shown.target ? panel(shown.target) : h('div', { class: 'cards' }, shown.cards.map(card)));
  kept = next;
}

function applySettings(settings) {
  showParts = settings.monsters_parts;
  draw();
}

listen('settings', ({ payload }) => applySettings(payload));
invoke('current_settings').then(applySettings);
listen('monsters', ({ payload }) => { view = payload; draw(); });
placeOverlay('monsters', 632, (value) => { moving = value; draw(); });
