// The home page: what happened last, what to hunt next.
import { ago, count, diff, h, icon, segmentNames, time } from './format.js';
import { monsterNames, playersText } from './list.js';
import { OVERLAYS, overlaySwitch } from './options.js';
import { result } from './run.js';

const DAY = 86400000;
/** To the tenth, like the times on screen, so that a gap is always the difference that can be read. */
const shown = (ms) => Math.floor(ms / 100) * 100;
const what = (run) => [run.quest, run.weapon, playersText(run.players)].filter(Boolean).join(', ');

function lastRun(details, open) {
  const { run, comparisons } = details;
  const [label, color, detail, detailColor] = result(run, comparisons.find((other) => other.id === details.compare_to));
  const [whole, tenth] = time(run.final_ms ?? run.official_ms).split('.');
  return h('header', { class: 'hero home-hero' },
    h('div', { class: 'hero-text' },
      h('p', { class: 'hero-count' }, `Last run, ${ago(run.started_at_ms + (run.official_ms ?? 0))}`),
      h('h1', {}, monsterNames(run)),
      h('p', { class: 'quest' }, what(run)),
      h('div', { class: 'home-time' },
        h('div', { class: `big ${run.final_ms == null ? 'muted' : color}` }, whole, tenth && h('span', {}, `.${tenth}`)),
        h('div', { class: 'home-verdict' }, h('b', { class: color }, label), h('span', { class: detailColor || 'muted' }, detail))),
      h('button', { type: 'button', class: 'button primary', onclick: () => open(run.id) }, 'Open this run')),
    icon(run.monsters[0]?.icon, 'home-monster'));
}

function welcome() {
  return h('header', { class: 'hero home-hero' },
    h('div', { class: 'hero-text' },
      h('h1', {}, 'Ready for your first run'),
      h('p', { class: 'lead' }, 'Keep this program open and start a quest. The timer, the splits and your equipment are saved when it ends.')));
}

/** The segments of the hunt. The one to work on is red. */
function quarters(names, segment) {
  return h('span', { class: 'quarters', 'aria-hidden': 'true' }, names.map((_, index) => h('i', { class: index === segment ? 'on' : null })));
}

function targets(list, compared, runs, open) {
  const line = (target) => {
    const run = runs.find((other) => other.id === target.id);
    // A run with several monsters is never a target.
    const names = run ? segmentNames(run.monsters[0]) : [];
    return run && h('li', {}, h('button', { type: 'button', class: 'target', onclick: () => open(run.id) },
      icon(run.monsters[0]?.icon, 'target-monster'),
      h('span', { class: 'target-what' }, h('b', {}, monsterNames(run)), h('span', { class: 'small muted' }, what(run)),
        h('span', { class: 'target-where' }, quarters(names, target.segment),
          h('span', { class: 'small' }, `${names[target.segment]}: ${diff(-target.segment_gain_ms).slice(1)} s to gain`))),
      h('span', { class: 'target-times' },
        h('span', { class: 'small muted' }, `PB ${time(run.final_ms)}`),
        h('b', {}, time(target.best_possible_ms)),
        h('span', { class: 'ahead' }, diff(shown(target.best_possible_ms) - shown(run.final_ms))))));
  };
  return h('section', { class: 'home-targets' },
    h('h2', {}, 'PBs to beat'),
    list.length > 0
      ? [h('p', { class: 'muted' }, 'Your time if you repeat your best segments in one run.'), h('ul', {}, list.map(line))]
      : h('p', { class: 'muted' }, compared
        ? 'Your PBs already hold your best segments. To beat them, a segment has to be faster than ever.'
        : 'Clear the same quest twice with the same weapon to see where you can save time.'));
}

const HELP = {
  'Game not running': 'Start Monster Hunter Wilds. Your runs are recorded by themselves.',
  'Ready, waiting for a quest': 'Depart on a quest: the timer starts by itself.',
  Recording: 'This run is saved when the quest ends.',
};

function drawStatus(box, { text, recording }) {
  box.replaceChildren(h('h2', {}, h('span', { class: recording ? 'dot on' : 'dot' }), text), HELP[text] ? h('p', { class: 'muted' }, HELP[text]) : '');
}

/** Clean steps for a time axis, so that three or four lines are enough. */
function timeTicks(low, high) {
  const step = [5, 10, 15, 30, 60, 120, 300, 600].map((seconds) => seconds * 1000).find((size) => (high - low) / size <= 4) ?? 1200000;
  const ticks = [];
  for (let value = Math.floor(low / step) * step; ticks.length < 2 || ticks.at(-1) < high; value += step) ticks.push(value);
  return ticks;
}

const NS = 'http://www.w3.org/2000/svg';
function svg(tag, attributes, ...children) {
  const element = document.createElementNS(NS, tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, value);
  element.append(...children);
  return element;
}

function chart(points, runs, open) {
  const HEIGHT = 250;
  const [left, right, top, bottom] = [52, 62, 18, 34];
  const box = h('div', { class: 'chart' });
  const tip = h('div', { class: 'chart-tip', hidden: true });
  const times = points.map((point) => point.final_ms);
  const best = times.indexOf(Math.min(...times));
  const last = points.length - 1;
  const ticks = timeTicks(Math.min(...times), Math.max(...times));
  const date = (point) => new Date(runs.find((run) => run.id === point.id)?.started_at_ms ?? 0).toLocaleDateString('en-US', { month: 'short', day: 'numeric' });

  const draw = () => {
    const width = box.clientWidth;
    if (width === 0) return;
    const x = (index) => left + index / last * (width - left - right);
    // Faster is lower, like the time itself.
    const y = (ms) => top + (ticks.at(-1) - ms) / (ticks.at(-1) - ticks[0]) * (HEIGHT - top - bottom);
    const text = (words, attributes) => svg('text', attributes, words);
    const cross = svg('line', { class: 'cross', y1: top, y2: HEIGHT - bottom, visibility: 'hidden' });
    const dots = points.map((point, index) => svg('circle', {
      class: point.was_pb ? 'dot-pb' : 'dot-run', cx: x(index), cy: y(point.final_ms), r: 5.5, tabindex: 0, role: 'button',
      'aria-label': `${date(point)}, ${time(point.final_ms)}${point.was_pb ? ', new PB' : ''}`,
    }));
    const show = (index) => {
      const point = points[index];
      for (const dot of dots) dot.classList.toggle('near', dot === dots[index]);
      cross.setAttribute('x1', x(index));
      cross.setAttribute('x2', x(index));
      cross.setAttribute('visibility', 'visible');
      tip.replaceChildren(h('b', {}, time(point.final_ms)), h('span', { class: 'small muted' }, [date(point), point.was_pb && 'New PB'].filter(Boolean).join(', ')));
      tip.hidden = false;
      const half = tip.offsetWidth / 2;
      tip.style.left = `${Math.max(0, Math.min(x(index) - half, width - half * 2))}px`;
      const above = y(point.final_ms) - tip.offsetHeight - 14;
      tip.style.top = `${above >= 0 ? above : y(point.final_ms) + 14}px`;
    };
    const hide = () => {
      tip.hidden = true;
      cross.setAttribute('visibility', 'hidden');
      for (const dot of dots) dot.classList.remove('near');
    };
    const picture = svg('svg', { width, height: HEIGHT, role: 'group', 'aria-label': `Times of ${points.length} cleared runs` },
      ...ticks.flatMap((value) => [
        svg('line', { class: 'grid', x1: left, x2: width - right, y1: y(value), y2: y(value) }),
        text(time(value).split('.')[0], { class: 'axis', x: left - 12, y: y(value) + 5, 'text-anchor': 'end' })]),
      text(date(points[0]), { class: 'axis', x: left, y: HEIGHT - 8 }),
      text(date(points[last]), { class: 'axis', x: width - right, y: HEIGHT - 8, 'text-anchor': 'end' }),
      cross,
      svg('polyline', { class: 'line', points: points.map((point, index) => `${x(index)},${y(point.final_ms)}`).join(' ') }),
      ...dots,
      // Only the latest time is written. The PB is already in the title.
      text(time(points[last].final_ms), { class: 'end', x: x(last) + 12, y: y(points[last].final_ms) + 5 }));
    // The closest run is enough: nobody has to aim at a dot.
    const nearest = (event) => {
      const position = (event.clientX - picture.getBoundingClientRect().left - left) / (width - left - right) * last;
      return Math.max(0, Math.min(last, Math.round(position)));
    };
    picture.addEventListener('pointermove', (event) => show(nearest(event)));
    picture.addEventListener('pointerleave', hide);
    picture.addEventListener('click', (event) => open(points[nearest(event)].id));
    dots.forEach((dot, index) => {
      dot.addEventListener('focus', () => show(index));
      dot.addEventListener('blur', hide);
      dot.addEventListener('keydown', (event) => { if (event.key === 'Enter') open(points[index].id); });
    });
    hide();
    box.replaceChildren(picture, tip);
  };
  new ResizeObserver(draw).observe(box);
  return { box, best: points[best] };
}

function progress(points, runs, open) {
  if (points.length === 0) {
    return h('section', { class: 'home-progress' }, h('h2', {}, 'Progress'),
      h('p', { class: 'muted' }, 'Clear the same quest twice with the same weapon to see your times change.'));
  }
  const { box, best } = chart(points, runs, open);
  const run = runs.find((other) => other.id === best.id);
  return h('section', { class: 'home-progress' },
    h('div', { class: 'section-head' },
      h('div', {}, h('h2', {}, `Progress on ${monsterNames(run)}`), h('p', { class: 'muted' }, what(run))),
      h('p', { class: 'chart-key small muted' }, h('i'), 'New PB')),
    box);
}

function week(runs) {
  const today = new Date().setHours(0, 0, 0, 0);
  const days = Array.from({ length: 7 }, (_, index) => {
    // Noon, so that a clock change never skips a day.
    const start = new Date(today + DAY / 2 - (6 - index) * DAY).setHours(0, 0, 0, 0);
    const played = runs.filter((run) => new Date(run.started_at_ms).setHours(0, 0, 0, 0) === start);
    return { start, played, pbs: played.filter((run) => run.pb !== 'no').length };
  });
  const played = days.flatMap((day) => day.played);
  const pbs = days.reduce((sum, day) => sum + day.pbs, 0);
  const minutes = Math.floor(played.reduce((sum, run) => sum + (run.final_ms ?? run.official_ms ?? 0), 0) / 60000);
  const most = Math.max(1, ...days.map((day) => day.played.length));
  const figure = (value, label, color) => h('div', {}, h('dt', {}, label), h('dd', { class: color }, value));
  return h('section', { class: 'home-week' },
    h('h2', {}, 'Last 7 days'),
    h('dl', { class: 'week-figures' },
      figure(String(played.length), played.length === 1 ? 'run' : 'runs'),
      figure(String(pbs), pbs === 1 ? 'new PB' : 'new PBs', pbs > 0 ? 'gold' : null),
      figure(minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`, 'in quests')),
    h('div', { class: 'days' }, days.map((day) => {
      const name = new Date(day.start).toLocaleDateString('en-US', { weekday: 'long' });
      const words = `${name}: ${count(day.played.length, 'run')}${day.pbs ? `, ${count(day.pbs, 'new PB')}` : ''}`;
      return h('div', { class: 'day', title: words, role: 'img', 'aria-label': words },
        h('span', { class: 'day-space' }, h('i', { class: day.played.length ? 'on' : null, style: `height:${day.played.length ? Math.max(8, day.played.length / most * 100) : 3}%` })),
        h('span', { class: 'small muted' }, name.slice(0, 3)));
    })));
}

/** `home` and `latest` come from the program, `runs` is the whole list. */
export function homePage({ home, latest, runs, status, open }) {
  const state = h('div', { class: 'home-status' });
  drawStatus(state, status);
  const root = h('div', { class: runs.length > 0 ? 'home' : 'home empty-home' },
    latest ? lastRun(latest, open) : welcome(),
    h('div', { class: 'home-grid' },
      runs.length > 0 && targets(home.targets, home.progress.length > 0, runs, open),
      h('section', { class: 'home-ready' }, state,
        h('div', { class: 'home-overlays' }, h('h3', {}, 'Shown on the game'), Object.keys(OVERLAYS).map(overlaySwitch))),
      runs.length > 0 && [progress(home.progress, runs, open), week(runs)]));
  root.setStatus = (next) => drawStatus(state, next);
  return root;
}
