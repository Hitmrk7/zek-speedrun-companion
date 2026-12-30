// Hitzones of the monster being fought, from its weakest part to its toughest.
import { h } from './format.js';
import { guideOverlay } from './guide.js';

const RAW = { slash: 'Slash', blunt: 'Blunt', pierce: 'Pierce' };
const ELEMENTS = ['fire', 'water', 'thunder', 'ice', 'dragon'];
/** From 45, the skill Weakness Exploit works. */
const WEAK = 45;

// Shown only while the overlay is being moved.
const zone = (name, slash, blunt, pierce, fire, water, thunder, ice, dragon) => ({ name, slash, blunt, pierce, fire, water, thunder, ice, dragon });
const SAMPLE = {
  icon: 'monster-26', name: 'Drag to move', raw: 'slash',
  zones: [zone('Forelegs', 50, 50, 45, 0, 25, 5, 15, 10), zone('Head', 45, 45, 40, 0, 20, 5, 15, 10), zone('Back', 30, 30, 25, 0, 20, 5, 15, 10), zone('Hind Legs', 25, 25, 20, 0, 15, 5, 10, 5)],
};

function table({ raw, zones }) {
  const columns = [...Object.keys(RAW), ...ELEMENTS];
  const line = (part) => {
    const best = Math.max(...ELEMENTS.map((element) => part[element]));
    return h('div', { class: 'line' }, h('span', { class: part.name ? 'part' : 'part unnamed' }, part.name ?? 'Unnamed part'),
      columns.map((kind) => {
        const value = part[kind];
        const strong = kind in RAW ? value >= WEAK : value > 0 && value === best;
        return h('span', { class: [kind, kind === raw && 'sorted', strong && 'strong', value === 0 && 'none'].filter(Boolean).join(' ') }, value);
      }));
  };
  return [
    h('div', { class: 'line labels' }, h('span', { class: 'part' }, 'Part'),
      columns.map((kind) => h('span', { class: kind === raw ? 'sorted' : '' }, RAW[kind] ?? h('img', { src: `monsters/element-${kind}.svg`, alt: kind })))),
    zones.map(line),
  ];
}

guideOverlay({ name: 'hitzones', width: 452, sample: SAMPLE, detail: ({ raw }) => `Weakest first, ${RAW[raw].toLowerCase()}`, body: table });
