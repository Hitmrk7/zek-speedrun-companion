// Drops of the monster being fought, the rarest first.
import { h } from './format.js';
import { guideOverlay } from './guide.js';

const drop = (name, reward, carve, severed, wound, broken) => ({ name, reward, carve, severed, wound, tempered_wound: null, broken: broken && { parts: broken, chance: [100, 100] } });
// Shown only while the overlay is being moved.
const SAMPLE = {
  icon: 'monster-26', name: 'Drag to move', rank: 'High rank',
  drops: [drop('Ajarakan Medulla', [3, 7], [5, 5], [7, 7]), drop('Ajarakan Ridge+', [11, 24], [13, 13], null, null, 'Back'), drop('Ajarakan Tail', [11, 24], [11, 11], [93, 93]), drop('Ajarakan Scale+', [22, 26], [30, 30], null, [45, 45])],
};

const rate = (range) => (range == null ? '' : range[0] === range[1] ? `${range[0]}%` : `${range[0]}–${range[1]}%`);

function table({ drops }) {
  return [
    h('div', { class: 'line labels' }, ['Item', 'Reward', 'Carve', 'Severed', 'Wound', 'Break'].map((label) => h('span', { class: label === 'Item' ? 'part' : '' }, label))),
    drops.map(({ name, reward, carve, severed, wound, tempered_wound: tempered, broken }) => h('div', { class: 'line' },
      h('span', { class: 'part' }, name),
      [reward, carve, severed, wound ?? tempered].map((range) => h('span', {}, rate(range))),
      h('span', { class: 'break' }, broken && [rate(broken.chance), broken.parts && h('small', {}, ` ${broken.parts}`)]))),
  ];
}

guideOverlay({ name: 'drops', width: 572, sample: SAMPLE, detail: ({ rank }) => rank, body: table });
