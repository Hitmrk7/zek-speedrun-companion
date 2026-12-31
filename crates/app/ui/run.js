import { DASH, diff, h, icon, segmentNames, time } from './format.js';
import { playersText } from './list.js';

const tone = (ms) => (ms == null ? '' : ms <= 0 ? 'ahead' : 'behind');
const subtract = (a, b) => (a == null || b == null ? null : a - b);

const UPTIME = 'Time spent hitting, from your first hit. It stops 3 seconds after a hit.';

/** `other`: a run of the same hunter, or the best one of someone else in the group. */
function runLabel(other) {
  if (other.name) return `${other.name}, ${other.weapon}, ${time(other.final_ms)}`;
  const kind = other.pb === 'current' ? 'PB' : other.pb === 'beaten' ? 'old PB' : other.result === 'Cleared' ? null : other.result.toLowerCase();
  return `Run ${other.number}${kind ? ` (${kind})` : ''}`;
}

/** Title, color and gap of a run compared with another one. */
export function result(run, other) {
  const gap = subtract(run.final_ms, other?.final_ms);
  if (run.result !== 'Cleared') return [run.result, 'behind', 'Not counted for PBs', ''];
  if (run.pb === 'current') {
    if (gap == null) return ['PB', 'gold', 'Only cleared run', ''];
    return other.number < run.number
      ? ['New PB', 'gold', `${diff(gap)} vs. old PB`, '']
      : ['PB', 'gold', `${diff(gap)} vs. next best`, ''];
  }
  const label = run.pb === 'beaten' ? 'Old PB' : 'Cleared';
  return [label, '', gap == null ? 'Not comparable' : `${diff(gap)} vs. PB`, tone(gap)];
}

function header(run, best, details, owner) {
  const [label, color, detail, detailColor] = result(run, best);
  const shown = time(run.final_ms ?? run.official_ms);
  const [whole, tenth] = shown.split('.');
  const health = run.monsters.map((monster) => monster.max_health).filter((value) => value != null)
    .map((value) => `${Math.round(value).toLocaleString('en-US')} HP`).join(' + ');
  const date = new Date(run.started_at_ms).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' });
  const kind = [
    run.quest_kind !== run.quest && run.quest_kind,
    run.stars && `★${run.stars}`,
    run.strength && `Strength ${run.strength}`,
  ].filter(Boolean).join(', ');
  // Four long monster names do not fit in a title.
  const wholeQuest = run.tables.find((table) => table.by_monster);
  const order = run.number == null ? 'Not comparable with other runs' : `Run ${run.number} of ${run.attempts}`;
  return h('header', { class: 'hero run-head' },
    h('div', { class: 'run-title' },
      h('div', { class: 'portraits' }, (run.monsters.length ? run.monsters : [{}]).map((monster) => icon(monster.icon, 'portrait'))),
      h('div', {},
        h('h1', {}, wholeQuest ? run.quest : run.monsters.map((monster) => monster.name).join(', ') || 'No target seen'),
        h('p', { class: 'quest' }, wholeQuest ? wholeQuest.names.join(', ') : run.quest),
        kind && h('p', { class: 'muted' }, kind),
        h('p', { class: 'muted' }, `${run.weapon ?? 'Unknown weapon'}, ${playersText(run.players)}`))),
    h('div', { class: 'run-time' },
      h('div', { class: `big ${run.final_ms == null ? 'muted' : color}` }, whole, tenth && h('span', {}, `.${tenth}`)),
      h('div', { class: 'verdict' }, h('b', { class: color }, label), h('span', { class: detailColor || 'muted' }, detail))),
    h('dl', { class: 'facts' },
      h('div', {}, h('dt', {}, 'Best possible time'), h('dd', {}, time(details.best_possible_ms))),
      h('div', {}, h('dt', {}, 'Average'), h('dd', {}, time(details.average_ms))),
      run.dps != null && run.damage != null && h('div', {}, h('dt', {}, owner ? 'Average DPS' : 'Your average DPS'), h('dd', {}, run.dps.toLocaleString('en-US')),
        h('dd', { class: 'total' }, `${run.damage.toLocaleString('en-US')} damage`)),
      !owner && run.uptime != null && h('div', { title: UPTIME }, h('dt', {}, 'Your uptime'), h('dd', {}, `${run.uptime}%`))),
    h('p', { class: 'run-meta' }, [owner && `Run by ${owner}`, order, date, health, `Game ver. ${run.game_version}`].filter(Boolean).map((text) => h('span', {}, text))));
}

/** `dps` and `uptime`: from the previous split to this one. Missing from older runs. The uptime is only shown on one's own runs. */
function splitsTable(table, theirs, owner) {
  const { times: mine, dps, uptime } = table;
  const segments = segmentNames(table);
  const known = dps.some((value) => value != null);
  const active = !owner && uptime.some((value) => value != null);
  return h('table', { class: ['splits', known && 'with-dps', active && 'with-uptime'].filter(Boolean).join(' ') },
    h('thead', {}, h('tr', {}, [table.by_monster ? 'Monster' : 'HP', 'Compared', 'Diff', 'This run', known && 'Segment DPS', active && 'Uptime'].filter(Boolean).map((label) => h('th', { scope: 'col', title: label === 'Uptime' ? UPTIME : null }, label)))),
    h('tbody', {}, table.names.map((label, index) => {
      const gap = subtract(mine[index], theirs?.[index]);
      return h('tr', {}, h('th', { scope: 'row' }, label), h('td', { class: 'muted' }, time(theirs?.[index])),
        h('td', { class: `strong ${tone(gap)}` }, diff(gap)), h('td', { class: 'strong' }, time(mine[index])),
        known && h('td', { title: segments[index] }, dps[index]?.toLocaleString('en-US') ?? DASH),
        active && h('td', { title: segments[index] }, uptime[index] == null ? DASH : `${uptime[index]}%`));
    })));
}

function segmentBars(table, theirs) {
  const names = segmentNames(table);
  const lengths = (splits) => splits.map((end, index) => subtract(end, index === 0 ? 0 : splits[index - 1]));
  const [a, b] = [lengths(table.times), lengths(theirs)];
  const gaps = a.map((value, index) => subtract(value, b[index]));
  // Same scale for all the bars: 16 seconds, or more if a gap is bigger.
  const scale = Math.max(16000, ...gaps.map((gap) => Math.abs(gap ?? 0)));
  return h('div', { class: 'segments' }, gaps.map((gap, index) => {
    const width = Math.abs(gap ?? 0) / scale * 50;
    return h('div', { class: 'segment' }, h('span', {}, names[index]),
      h('div', { class: 'bar' },
        h('div', { class: `fill ${tone(gap)}`, style: `left:${gap < 0 ? 50 - width : 50}%;width:${width}%` }),
        h('div', { class: 'middle' })),
      h('span', { class: `strong right ${tone(gap)}` }, gap == null ? DASH : diff(gap)));
  }));
}

const skillText = (skill) => `${skill.name} +${skill.level}`;

/** What the other run had in this slot and this one does not. */
function changes(piece, others) {
  const other = others?.find((entry) => entry.slot === piece.slot);
  if (!others) return null;
  if (!other) return 'empty slot';
  const left = piece.jewels.map((jewel) => jewel.name);
  const removed = other.jewels.map((jewel) => jewel.name).filter((name) => {
    const index = left.indexOf(name);
    if (index < 0) return true;
    left.splice(index, 1);
    return false;
  });
  const was = [other.name !== piece.name && other.name, ...removed].filter(Boolean);
  // Random charms and Artian weapons can share a name with different skills.
  const skills = (entry) => entry.skills.map(skillText).join(', ');
  if (other.name === piece.name && skills(other) !== skills(piece)) was.push(skills(other) || 'no skills');
  if (was.length) return was.join(', ');
  return left.length ? 'empty jewel slot' : null;
}

const effects = (skills) => skills.map((skill) => h('div', { class: 'tip-skill' },
  h('div', { class: 'skill' }, skill.effect ? skillText(skill) : skill.name), skill.effect && h('div', { class: 'small effect' }, skill.effect)));

/** Shows what an item does while the mouse or the keyboard focus is on it. */
function withTip(element, tip, title, skills) {
  const show = () => {
    tip.replaceChildren(h('div', { class: 'strong' }, title), ...(skills.length ? effects(skills) : [h('div', { class: 'small muted' }, 'No skills')]));
    tip.hidden = false;
    const [box, size] = [element.getBoundingClientRect(), tip.getBoundingClientRect()];
    const below = box.bottom + 8 + size.height <= window.innerHeight;
    tip.style.left = `${Math.max(8, Math.min(box.left, document.documentElement.clientWidth - size.width - 8))}px`;
    tip.style.top = `${below ? box.bottom + 8 : Math.max(8, box.top - size.height - 8)}px`;
  };
  const hide = () => { tip.hidden = true; };
  element.tabIndex = 0;
  element.setAttribute('aria-describedby', tip.id);
  for (const name of ['mouseenter', 'focus']) element.addEventListener(name, show);
  for (const name of ['mouseleave', 'blur']) element.addEventListener(name, hide);
  return element;
}

function pieceRow(piece, others, tip) {
  const was = changes(piece, others);
  const title = piece.slot.startsWith('Weapon') ? `${piece.name}, ${piece.label}` : piece.name;
  return h('li', { class: was ? 'piece changed' : 'piece' },
    withTip(h('div', { class: 'piece-name' }, icon(piece.icon, 'piece-icon'), h('span', {}, piece.name)), tip, title, piece.skills),
    h('div', { class: 'jewels' }, piece.jewels.map((jewel) =>
      withTip(h('div', { class: 'jewel' }, icon(jewel.icon, 'jewel-icon'), h('span', {}, jewel.name)), tip, jewel.name, jewel.skills))),
    was && h('div', { class: 'was' }, `Was: ${was}`));
}

function skillsList(skills, others) {
  const before = new Map(others?.map((skill) => [skill.name, skill]));
  const gap = (skill) => (others ? skill.level - (before.get(skill.name)?.level ?? 0) : 0);
  const change = (value) => value !== 0 && h('span', { class: 'gold change' }, value > 0 ? `+${value}` : `−${-value}`);
  const names = new Set(skills.map((skill) => skill.name));
  const lost = (others ?? []).filter((skill) => !names.has(skill.name) && skill.level > 0);
  const isBonus = (skill) => skill.pieces != null;
  const line = (skill) => h('div', { class: skill.level === 0 ? 'active-skill inactive' : 'active-skill' },
    h('span', { class: 'strong' }, skill.name, change(gap(skill))),
    isBonus(skill)
      ? h('span', { class: 'small muted' }, `${skill.pieces} piece${skill.pieces > 1 ? 's' : ''}`)
      : h('span', { class: 'pips', role: 'img', 'aria-label': `Level ${skill.level} of ${skill.max_level}` },
        Array.from({ length: skill.max_level }, (_, index) => h('span', { class: index < skill.level ? 'on' : null }))),
    h('span', { class: 'small effect' }, skill.level === 0 ? 'Not active' : [skill.rank_name, skill.effect].filter(Boolean).join(': ')));
  const bonuses = skills.filter(isBonus);
  return [
    skills.filter((skill) => !isBonus(skill)).map(line),
    lost.map((skill) => h('div', { class: 'active-skill inactive' }, h('span', { class: 'strong' }, skill.name, change(-skill.level)), h('span', { class: 'small muted' }, 'Removed'))),
    bonuses.length > 0 && [h('h3', {}, 'Set and group bonuses'), bonuses.map(line)],
  ];
}

/** Posts the run on the Discord channel of the group. */
function shareButton(share) {
  const said = h('span', { class: 'small', role: 'status' });
  const button = h('button', { type: 'button', class: 'button', onclick: async () => {
    button.disabled = true;
    said.textContent = 'Posting…';
    try {
      await share();
      said.textContent = 'Posted';
    } catch (error) {
      said.textContent = String(error);
    }
    button.disabled = false;
  } }, 'Post on Discord');
  return h('div', { class: 'run-share' }, button, said);
}

/** `owner`: the friend who did this run. Their notes are private, so there is nothing to write. */
export function runPage(details, { load, saveNote, share, owner }) {
  const { run, comparisons } = details;
  const rivals = details.rivals.map((rival) => ({ ...rival, name: rival.friend == null ? 'You' : rival.name }));
  const best = comparisons.find((other) => other.id === details.compare_to);
  let compared = best ?? comparisons.at(-1) ?? rivals[0];
  let showChanges = false;
  let otherDetails = null;

  const splits = h('div');
  const skills = h('div');
  const tip = h('div', { class: 'tip', id: 'item-tip', role: 'tooltip', hidden: true });
  const segments = h('div');
  const segmentsBlock = h('details', { class: 'more' }, h('summary', {}, 'Time gained or lost per segment'), segments);
  const equipment = h('ul', { class: 'pieces' });
  const button = h('button', { type: 'button', class: 'button', onclick: () => { showChanges = !showChanges; draw(); } });
  // Two hunters can have runs with the same name: the place in the list tells them apart.
  const choices = [...[...comparisons].reverse(), ...rivals];
  const options = (list) => list.map((other) => h('option', { value: String(choices.indexOf(other)), selected: other === compared }, runLabel(other)));
  const group = (label, list) => list.length > 0 && h('optgroup', { label }, options(list));
  const select = h('select', { 'aria-label': 'Compare to', onchange: () => {
    compared = choices[Number(select.value)];
    otherDetails = null;
    update();
  } }, group(owner ? `Runs by ${owner}` : 'Your runs', choices.slice(0, comparisons.length)), group(owner ? 'You and your friends' : 'Your friends', rivals));

  function draw() {
    const known = otherDetails?.equipment.length > 0;
    const active = showChanges && known;
    splits.replaceChildren(...run.tables.flatMap((table, index) => {
      const theirs = compared?.splits[index];
      return [
        table.title && h('h3', {}, table.title),
        splitsTable(table, theirs, owner),
      ].filter(Boolean);
    }));
    segmentsBlock.hidden = !compared;
    segments.replaceChildren(...run.tables.flatMap((table, index) => {
      const theirs = compared?.splits[index];
      return theirs ? [table.title && h('h3', {}, table.title), segmentBars(table, theirs)].filter(Boolean) : [];
    }));
    tip.hidden = true;
    equipment.replaceChildren(...details.equipment.map((piece) => pieceRow(piece, active ? otherDetails.equipment : null, tip)));
    skills.replaceChildren(...(details.equipment.length > 0 ? skillsList(details.skills, active ? otherDetails.skills : null).flat(Infinity).filter(Boolean) : []));
    button.hidden = !known || details.equipment.length === 0;
    button.textContent = `Show changes vs. ${compared?.name ?? `run ${compared?.number}`}`;
    button.setAttribute('aria-pressed', String(active));
    button.classList.toggle('primary', active);
  }

  async function update() {
    draw();
    const wanted = compared;
    if (!wanted) return;
    const loaded = await load(wanted.id, wanted.friend).catch(() => null);
    if (compared === wanted && loaded) {
      otherDetails = loaded;
      draw();
    }
  }

  const saved = h('span', { class: 'small', role: 'status' });
  let timer;
  let lastSaved = details.note;
  const save = async () => {
    clearTimeout(timer);
    const text = note.value;
    if (text === lastSaved) return;
    try {
      lastSaved = await saveNote(text, lastSaved);
      // Another device changed it at the same time: both texts are kept.
      if (lastSaved !== text && note.value === text) note.value = lastSaved;
      saved.textContent = 'Saved';
    } catch (error) {
      saved.textContent = `Not saved: ${error}`;
    }
  };
  const note = h('textarea', { rows: 3, value: details.note, oninput: () => {
    saved.textContent = '';
    clearTimeout(timer);
    timer = setTimeout(save, 500);
  }, onchange: save });

  const root = h('div', { class: 'run-page' },
    header(run, best, details, owner),
    !owner && shareButton(share),
    h('section', { class: 'times' },
      h('div', { class: 'section-head' }, h('h2', {}, 'Splits'),
        choices.length > 0 ? h('label', { class: 'muted compare' }, 'Compare to', select) : h('span', { class: 'muted' }, 'Nothing to compare yet')),
      splits,
      segmentsBlock),
    h('section', {},
      h('div', { class: 'section-head' }, h('h2', {}, 'Equipment'), button),
      details.equipment.length === 0 && h('p', { class: 'empty' }, 'No equipment was saved for this run.'),
      details.unknown_items > 0 && h('p', { class: 'warning' }, `${details.unknown_items} item(s) are missing from the database: the skill list is incomplete.`),
      equipment,
      details.equipment.length > 0 && h('details', { class: 'more' }, h('summary', {}, 'Active skills'), skills)),
    owner ? h('div', { class: 'notes' }) : h('label', { class: 'notes muted' }, h('span', { class: 'note-title' }, 'Notes', saved), note),
    tip);
  update();
  // Called before leaving the page, so a note is never lost.
  if (!owner) root.leave = save;
  return root;
}
