import { DASH, h, icon, time } from './format.js';

// Kept while the program is open, so coming back from a run changes nothing.
const state = {
  group: 'monster', selected: null, weapon: '', players: '', result: 'cleared',
  sort: 'date', descending: true,
};

const RESULTS = {
  '': ['All results', () => true],
  cleared: ['Cleared', (run) => run.result === 'Cleared'],
  pb: ['PBs only', (run) => run.pb === 'current'],
  other: ['Not cleared', (run) => run.result !== 'Cleared'],
};

export const monsterNames = (run) => run.monsters.map((monster) => monster.name).join(', ') || 'No target seen';
const questKey = (run) => (run.quest_kind === 'Investigation' ? 'Investigation' : run.quest);
export const questInfo = (run) => [
  run.quest_kind === 'Investigation' ? null : run.quest_kind,
  run.stars ? `★${run.stars}` : null,
  run.strength ? `Strength ${run.strength}` : null,
].filter(Boolean).join(', ');
export const playersText = (players) => (players == null ? DASH : players === 1 ? 'Solo' : `${players} players`);

/** Groups shown on the left: only monsters or quests that were really played. */
function groups(runs, group) {
  const found = new Map();
  for (const run of runs) {
    const entries = group === 'monster'
      ? new Map(run.monsters.map((monster) => [monster.name, monster.icon]))
      : new Map([[questKey(run), run.monsters[0]?.icon]]);
    for (const [name, picture] of entries) {
      const entry = found.get(name) ?? { name, icon: picture, count: 0 };
      entry.count += 1;
      entry.icon ??= picture;
      found.set(name, entry);
    }
  }
  return [...found.values()].sort((a, b) => a.name.localeCompare(b.name));
}

const inGroup = (run) => state.selected == null || (state.group === 'monster'
  ? run.monsters.some((monster) => monster.name === state.selected)
  : questKey(run) === state.selected);

// Runs without a final time always go last, whatever the direction.
const COLUMNS = [
  ['monster', 'Monster', monsterNames],
  ['quest', 'Quest', (run) => `${run.quest} ${questInfo(run)}`],
  ['weapon', 'Weapon', (run) => run.weapon],
  ['players', 'Players', (run) => run.players],
  ['time', 'Time', (run) => run.final_ms],
  ['date', 'Date', (run) => run.started_at_ms],
];

function sorted(runs) {
  const value = COLUMNS.find(([key]) => key === state.sort)[2];
  const direction = state.descending ? -1 : 1;
  return [...runs].sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    if (x == null || y == null) return (x == null) - (y == null) || b.started_at_ms - a.started_at_ms;
    const order = typeof x === 'string' ? x.localeCompare(y) : x - y;
    return order * direction || b.started_at_ms - a.started_at_ms;
  });
}

function timeCell(run) {
  if (run.final_ms == null) return h('span', { class: 'muted' }, run.result === 'Cleared' ? 'No time' : run.result);
  return [
    run.pb === 'current' && h('span', { class: 'badge' }, h('span', {}, 'PB')),
    h('span', { class: run.pb === 'current' ? 'time gold' : 'time' }, time(run.final_ms)),
  ];
}

/** The monsters or quests on the left. `changed` shows the list again. */
export function library(runs, changed) {
  const available = groups(runs, state.group);
  if (!available.some((entry) => entry.name === state.selected)) state.selected = null;
  const tab = (key, label) => h('button', {
    type: 'button', class: 'tab', 'aria-pressed': String(state.group === key),
    onclick: () => { state.group = key; state.selected = null; changed(); },
  }, h('span', {}, label));
  const entry = (name, label, picture, count) => h('button', {
    type: 'button', class: 'entry', 'aria-pressed': String(state.selected === name),
    onclick: () => { state.selected = name; changed(); },
  }, name != null && icon(picture, 'entry-icon'), h('span', { class: 'entry-name' }, label), h('span', { class: 'count' }, String(count)));
  return [
    h('div', { class: 'tabs' }, tab('monster', 'Monsters'), tab('quest', 'Quests')),
    h('div', { class: 'entries' }, entry(null, 'All runs', null, runs.length),
      available.map(({ name, icon: picture, count }) => entry(name, name, picture, count))),
  ];
}

/** Current PBs of the monster or quest shown, the most recent first. */
function records(runs, open) {
  const best = runs.filter((run) => run.pb === 'current').sort((a, b) => b.started_at_ms - a.started_at_ms).slice(0, 3);
  if (best.length === 0) return null;
  return h('div', { class: 'records' }, h('h2', {}, best.length > 1 ? 'Personal bests' : 'Personal best'),
    h('div', { class: 'record-row' }, best.map((run) => h('button', { type: 'button', class: 'record', onclick: () => open(run.id) },
      h('span', { class: 'record-time' }, time(run.final_ms)),
      h('span', { class: 'record-what' }, icon(run.weapon_icon, 'record-icon'),
        h('span', {}, h('b', {}, state.group === 'monster' && state.selected ? run.quest : monsterNames(run)),
          h('span', { class: 'muted' }, [run.weapon, playersText(run.players)].filter(Boolean).join(', '))))))));
}

function hero(runs, open) {
  const cleared = runs.filter((run) => run.result === 'Cleared').length;
  // The monster chosen, or the last ones hunted.
  const pictures = [...new Set([...runs].sort((a, b) => b.started_at_ms - a.started_at_ms)
    .flatMap((run) => run.monsters)
    .filter((monster) => state.group !== 'monster' || !state.selected || monster.name === state.selected)
    .map((monster) => monster.icon).filter((picture) => picture != null))].slice(0, 3);
  return h('header', { class: 'hero' },
    h('div', { class: 'hero-text' },
      h('h1', {}, state.selected ?? 'All runs'),
      h('p', { class: 'hero-count' }, `${runs.length} ${runs.length === 1 ? 'run' : 'runs'}, ${cleared} cleared`),
      records(runs, open)),
    h('div', { class: 'hero-monsters' }, pictures.map((picture) => icon(picture, 'hero-monster'))));
}

export function listPage(runs, open, changed) {
  const root = h('div', { class: 'list-page' });

  const draw = () => {
    const choose = (values, key, label, text = (value) => value) => {
      const options = [...new Set(runs.map((run) => run[key]).filter((value) => value != null))].sort();
      if (!options.some((value) => String(value) === state[key])) state[key] = '';
      return h('select', { 'aria-label': values, value: null, onchange: (event) => { state[key] = event.target.value; draw(); } },
        h('option', { value: '' }, label),
        options.map((value) => h('option', { value: String(value), selected: String(value) === state[key] }, text(value))));
    };
    const weapon = choose('Weapon', 'weapon', 'All weapons');
    const players = choose('Players', 'players', 'Any number of players', playersText);
    const result = h('select', { 'aria-label': 'Result', onchange: (event) => { state.result = event.target.value; draw(); } },
      Object.entries(RESULTS).map(([key, [label]]) => h('option', { value: key, selected: key === state.result }, label)));
    const shown = sorted(runs.filter((run) => inGroup(run)
      && (!state.weapon || run.weapon === state.weapon)
      && (!state.players || String(run.players) === state.players)
      && RESULTS[state.result][1](run)));
    const filtered = state.selected != null || state.weapon || state.players || state.result !== 'cleared';

    const heading = ([key, label]) => h('th', {
      scope: 'col', class: key === 'time' ? 'right' : null,
      'aria-sort': state.sort === key ? (state.descending ? 'descending' : 'ascending') : null,
    }, h('button', {
      type: 'button',
      onclick: () => {
        state.descending = state.sort === key ? !state.descending : key === 'date';
        state.sort = key;
        draw();
      },
    }, label, h('span', { class: 'arrow', 'aria-hidden': 'true' }, state.sort === key ? (state.descending ? '▼' : '▲') : '')));

    const line = (run) => h('tr', { onclick: () => open(run.id) },
      h('td', {}, h('div', { class: 'cell' }, icon(run.monsters[0]?.icon, 'row-icon'),
        h('button', { type: 'button', class: 'link', onclick: (event) => { event.stopPropagation(); open(run.id); } }, monsterNames(run)))),
      h('td', {}, h('div', {}, run.quest), h('div', { class: 'small muted' }, questInfo(run))),
      h('td', {}, h('div', { class: 'cell' }, icon(run.weapon_icon, 'weapon-icon'), run.weapon ?? DASH)),
      h('td', {}, playersText(run.players)),
      h('td', { class: 'right' }, timeCell(run)),
      h('td', {}, h('div', {}, new Date(run.started_at_ms).toLocaleDateString('en-US', { dateStyle: 'medium' })),
        h('div', { class: 'small muted' }, new Date(run.started_at_ms).toLocaleTimeString('en-US', { timeStyle: 'short' }),
          run.device && ` · ${run.device}`, run.has_note && ' · Note')));

    const grouped = runs.filter(inGroup);
    root.replaceChildren(
      ...(runs.length > 0 ? [hero(grouped, open)] : []),
      h('section', { class: 'runs' },
        h('div', { class: 'filters' }, weapon, players, result,
          filtered && h('button', {
            type: 'button', class: 'button quiet',
            onclick: () => { Object.assign(state, { selected: null, weapon: '', players: '', result: 'cleared' }); changed(); },
          }, 'Clear filters')),
        shown.length > 0
          ? h('table', { class: 'runs-table' }, h('thead', {}, h('tr', {}, COLUMNS.map(heading))), h('tbody', {}, shown.map(line)))
          : h('p', { class: 'empty' }, runs.length === 0
            ? 'No runs yet. Keep this program open and start a quest: the run is saved here when it ends.'
            : state.result === 'cleared' ? 'No cleared runs here. Choose “All results” to see the others.' : 'No runs match these filters.')));
  };
  draw();
  return root;
}
