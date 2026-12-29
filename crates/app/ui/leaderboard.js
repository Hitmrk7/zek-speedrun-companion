// The leaderboard between the user and their friends: one ranking per hunt.
import { portrait } from './account.js';
import { signedOut } from './friends.js';
import { DASH, count, diff, h, icon, time } from './format.js';
import { monsterNames, playersText, questInfo } from './list.js';

/** Hunts shown before “Show more”. */
const FIRST = 12;

// Kept while the program is open, so coming back from a run changes nothing.
const state = { monster: '', weapon: '', players: '', shown: FIRST };

/** To the tenth, like the times on screen, so that a gap is always the difference that can be read. */
const tenths = (ms) => Math.floor(ms / 100) * 100;

/** The best time of each hunter, with the weapon chosen or with any. Entries arrive fastest first. */
function ranking(entries) {
  const seen = new Set();
  const lines = [];
  for (const entry of entries) {
    if ((state.weapon && entry.weapon !== state.weapon) || seen.has(entry.hunter)) continue;
    seen.add(entry.hunter);
    const before = lines.at(-1);
    // The same time shares the same place.
    const rank = before && before.final_ms === entry.final_ms ? before.rank : lines.length + 1;
    lines.push({ ...entry, rank });
  }
  return lines;
}

/** First places, counted only where at least two hunters have a time. */
function standings(boards, hunters) {
  const shared = boards.filter((board) => board.lines.length > 1);
  if (shared.length === 0) return null;
  const wins = hunters.map((hunter, index) => ({
    hunter, wins: shared.filter((board) => board.lines.some((line) => line.hunter === index && line.rank === 1)).length,
  })).sort((a, b) => b.wins - a.wins).slice(0, 5);
  return h('div', { class: 'standings' }, h('h2', {}, 'First places'),
    h('ol', {}, wins.map(({ hunter, wins: number }) => h('li', {}, portrait(hunter, 'small-avatar'),
      h('span', { class: 'standing-name' }, hunter.id ? hunter.name : 'You'), h('b', { class: number > 0 ? 'gold' : 'muted' }, String(number))))),
    h('p', { class: 'small muted' }, `On ${count(shared.length, 'shared hunt')}`));
}

function boardCard({ hunt, lines }, hunters, open) {
  const line = (entry) => {
    const hunter = hunters[entry.hunter];
    const gap = tenths(entry.final_ms) - tenths(lines[0].final_ms);
    return h('li', {}, h('button', { type: 'button', class: hunter.id ? 'rank-line' : 'rank-line mine', onclick: () => open(entry.run, hunter.id) },
      h('span', { class: entry.rank === 1 ? 'rank gold' : 'rank muted' }, String(entry.rank)),
      portrait(hunter, 'small-avatar'),
      h('span', { class: 'rank-name' }, hunter.id ? hunter.name : 'You'),
      h('span', { class: 'rank-weapon' }, icon(entry.weapon_icon, 'weapon-icon'), h('span', { class: 'small muted' }, entry.weapon)),
      h('span', { class: 'rank-gap muted' }, entry.rank === 1 ? '' : diff(gap) || DASH),
      h('span', { class: entry.rank === 1 ? 'time gold' : 'time' }, time(entry.final_ms))));
  };
  return h('section', { class: 'board' },
    h('header', {}, icon(hunt.monsters[0]?.icon, 'board-monster'),
      h('div', {}, h('h2', {}, monsterNames(hunt)), h('p', {}, hunt.quest),
        h('p', { class: 'small muted' }, [questInfo(hunt), playersText(hunt.players)].filter(Boolean).join(', ')))),
    h('ol', {}, lines.map(line)));
}

const SVG = 'http://www.w3.org/2000/svg';
const CUP = 'M14 6h20v3h7v5c0 6-4 10-9.500 10.800C29.900 27.600 28 29.300 26 30v5h5v3H17v-3h5v-5c-2-.7-3.900-2.400-5.500-5.200C11 24 7 20 7 14V9h7zm0 6h-4v2c0 3.300 1.700 5.900 4.700 7.100C14.200 18.900 14 16.500 14 14zm20 0v2c0 2.500-.2 4.900-.7 7.100C36.300 19.900 38 17.300 38 14v-2zM13 40h22v4H13z';
const SHINE = 'M18 9h3v8c0 4 .8 7 2 9-3-1.500-5-6-5-11z';

function trophy() {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 48 48');
  svg.setAttribute('class', 'trophy');
  svg.setAttribute('aria-hidden', 'true');
  for (const [name, d] of [['cup', CUP], ['shine', SHINE]]) {
    const path = document.createElementNS(SVG, 'path');
    path.setAttribute('d', d);
    path.setAttribute('class', name);
    svg.append(path);
  }
  return svg;
}

const PLACES = ['first', 'second', 'third'];

/** One step of a podium. Nobody there yet: the step stays, to be taken. */
function step(place, index, hunters, open) {
  const base = h('span', { class: 'step-base' }, h('b', {}, String(index + 1)));
  if (!place) {
    return h('li', { class: `step ${PLACES[index]} open` },
      h('div', { class: 'step-in' }, trophy(),
        // As tall as a taken step, so that an empty podium keeps its size.
        h('span', { class: 'avatar small-avatar' }, h('span', { class: 'avatar-cut' }, h('span', { class: 'nobody' }))),
        h('span', { class: 'step-name' }, 'Open'), h('span', { class: 'step-time' }, DASH), h('span', { class: 'step-dps' }, '\u00a0'), h('span', { class: 'step-how' }), base));
  }
  const hunter = hunters[place.hunter];
  const name = hunter.id ? hunter.name : 'You';
  const how = [place.weapon, playersText(place.players)].filter(Boolean).join(', ');
  return h('li', { class: `step ${PLACES[index]}` },
    h('button', { type: 'button', class: 'step-in', title: `${name}: ${place.quest}, ${how}`, onclick: () => open(place.run, hunter.id) },
      trophy(),
      portrait(hunter, 'small-avatar'),
      h('span', { class: 'step-name' }, name),
      h('span', { class: 'step-time' }, time(place.final_ms)),
      h('span', { class: 'step-dps' }, place.dps == null ? DASH : place.dps.toLocaleString('en-US'), ' DPS'),
      h('span', { class: 'step-how small muted' }, icon(place.weapon_icon, 'step-weapon'), playersText(place.players)),
      base));
}

/** The big hunts. The filters below do not change them. */
function podiumRow(podiums, hunters, open) {
  return h('div', { class: 'podiums' }, podiums.map(({ name, about, icons, places }, position) => (
    h('section', { class: position === 1 ? 'podium main' : 'podium' },
      h('header', {}, h('div', { class: 'podium-monsters' }, icons.map((monster) => icon(monster, 'podium-monster'))),
        h('h2', {}, name), h('p', { class: 'small muted' }, about)),
      h('ol', {}, PLACES.map((_, index) => step(places[index], index, hunters, open)))))));
}

export function leaderboardPage({ signed_in: signedIn, hunters, podiums, boards, error }, open, signIn, addFriends) {
  if (!signedIn) return signedOut('Race your friends', 'Sign in and add your friends to rank your best times on every hunt.', signIn);
  const root = h('div', { class: 'leaderboard' });

  const draw = () => {
    const choose = (label, key, all, values, text = (value) => value) => {
      const options = [...new Set(values)].sort((a, b) => (typeof a === 'number' ? a - b : a.localeCompare(b)));
      if (!options.some((value) => String(value) === state[key])) state[key] = '';
      return h('select', { 'aria-label': label, onchange: ({ target }) => { state[key] = target.value; state.shown = FIRST; draw(); } },
        h('option', { value: '' }, all),
        options.map((value) => h('option', { value: String(value), selected: String(value) === state[key] }, text(value))));
    };
    const filters = [
      choose('Monster', 'monster', 'All monsters', boards.flatMap(({ hunt }) => hunt.monsters.map((monster) => monster.name))),
      choose('Weapon', 'weapon', 'Any weapon', boards.flatMap(({ entries }) => entries.map((entry) => entry.weapon))),
      choose('Players', 'players', 'Any number of players', boards.map(({ hunt }) => hunt.players), playersText),
    ];
    const found = boards
      .filter(({ hunt }) => (!state.monster || hunt.monsters.some((monster) => monster.name === state.monster))
        && (!state.players || String(hunt.players) === state.players))
      .map(({ hunt, entries }) => ({ hunt, lines: ranking(entries) }))
      .filter(({ lines }) => lines.length > 0)
      // The weapon can leave fewer hunters: the hunts really shared stay first.
      .sort((a, b) => b.lines.length - a.lines.length || b.hunt.started_at_ms - a.hunt.started_at_ms);
    const more = found.length > state.shown && h('button', {
      type: 'button', class: 'button', onclick: () => { state.shown += FIRST; draw(); },
    }, `Show more (${found.length - state.shown})`);
    root.replaceChildren(...[
      h('header', { class: 'hero' },
        h('div', { class: 'hero-text' }, h('h1', {}, 'Leaderboard'),
          h('p', { class: 'lead' }, hunters.length > 1
            ? 'The best time of each hunter, for the same quest and the same number of players.'
            : 'Add a friend to compare your best times on every hunt.'),
          hunters.length === 1 && h('div', { class: 'sign-in' }, h('button', { type: 'button', class: 'button primary large', onclick: addFriends }, 'Add a friend'))),
        standings(found, hunters)),
      h('div', { class: 'boards-page' },
        error && h('p', { class: 'warning', role: 'alert' }, error),
        podiumRow(podiums, hunters, open),
        boards.length > 0 && h('div', { class: 'filters' }, filters),
        found.length > 0
          ? h('div', { class: 'boards' }, found.slice(0, state.shown).map((board) => boardCard(board, hunters, open)))
          : h('p', { class: 'empty' }, boards.length > 0 ? 'No times match these filters.' : 'Clear a quest and the first ranking appears here.'),
        more),
    ].filter(Boolean));
  };
  draw();
  return root;
}
