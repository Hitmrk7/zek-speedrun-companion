// Times are truncated, never rounded up, like the game timer.
export const DASH = '–';

export function time(ms) {
  if (ms == null) return DASH;
  const tenths = Math.floor(ms / 100);
  const seconds = Math.floor(tenths / 10);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}.${tenths % 10}`;
}

export function diff(ms) {
  if (ms == null) return '';
  const tenths = Math.floor(Math.abs(ms) / 100);
  const sign = ms > 0 ? '+' : ms < 0 ? '−' : '';
  if (tenths < 600) return `${sign}${Math.floor(tenths / 10)}.${tenths % 10}`;
  return sign + time(Math.abs(ms));
}

/** '100 to 75%', '75 to 50%'… or one per monster. The splits are not the same for every hunt. */
export function segmentNames(table) {
  if (table.by_monster) return table.names;
  const bounds = ['100', ...table.names.slice(0, -1).map((name) => name.replace('%', '')), '0'];
  return bounds.slice(1).map((end, index) => `${bounds[index]} to ${end}%`);
}

/** Creates an element. Children are always added as text or nodes, never as HTML. */
export function h(tag, attributes = {}, ...children) {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) {
    if (value == null || value === false) continue;
    if (name.startsWith('on')) element.addEventListener(name.slice(2), value);
    else if (name === 'value') element.value = value;
    else element.setAttribute(name, value === true ? '' : value);
  }
  element.append(...children.flat(Infinity).filter((child) => child != null && child !== false));
  return element;
}

/** Game icon. A missing file leaves an empty box instead of a broken image. */
export function icon(name, className) {
  if (!name) return h('span', { class: className });
  const image = h('img', { class: className, src: `http://icon.localhost/${name}`, alt: '' });
  image.addEventListener('error', () => image.replaceWith(h('span', { class: className })));
  return image;
}

export const count = (number, one, many = `${one}s`) => `${number.toLocaleString('en-US')} ${number === 1 ? one : many}`;

export function ago(ms) {
  const minutes = Math.floor((Date.now() - ms) / 60000);
  if (minutes < 2) return 'just now';
  if (minutes < 60) return `${minutes} minutes ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${count(hours, 'hour')} ago`;
  return `on ${new Date(ms).toLocaleDateString('en-US', { dateStyle: 'medium' })}`;
}
