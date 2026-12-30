// A record of the group was beaten: a card in the app, and one over the game between two quests.
import { h, icon, time } from './format.js';

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const list = (names) => (names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`);

/** The words of a notice, the same in the app and over the game. */
export function noticeText({ friend, names, final_ms: final, gain_ms: gain, previous }) {
  return {
    title: `${friend == null ? 'You' : list(names)} beat the record`,
    time: time(final),
    // Under a minute, '4.2 s' reads better than '0:04.2'.
    gain: `${gain < 60000 ? `${Math.floor(gain / 100) / 10} s` : time(gain)} faster than ${previous ?? 'before'}`,
  };
}

/** `open` shows the run: its id, then the friend it belongs to. */
export function setupNotices(open, showError) {
  const place = document.getElementById('notices');
  const dismiss = async (run) => {
    await invoke('dismiss_notice', { run });
    await draw();
  };
  const card = (notice) => {
    const text = noticeText(notice);
    return h('article', { class: 'notice' },
      h('button', { type: 'button', class: 'notice-open', title: 'See this run', onclick: () => { dismiss(notice.run).catch(showError); open(notice.run, notice.friend); } },
        icon(notice.icon, 'notice-icon'),
        h('span', {}, h('b', {}, text.title), h('span', {}, notice.quest),
          h('span', {}, h('b', { class: 'gold' }, text.time), ' ', h('span', { class: 'ahead' }, text.gain)))),
      h('button', { type: 'button', class: 'notice-close', 'aria-label': 'Close', onclick: () => dismiss(notice.run).catch(showError) }, '×'));
  };
  async function draw() {
    place.replaceChildren(...(await invoke('current_notices')).map(card));
  }
  listen('notices', () => draw().catch(showError));
  draw().catch(showError);
}
