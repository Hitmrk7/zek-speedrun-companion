// What the hitzone and drop overlays share: the frame, and when to draw.
import { h, icon } from './format.js';
import { placeOverlay } from './place.js';

const { listen } = window.__TAURI__.event;

/** `width` is the width of the window at 1440p. `body` turns what is shown into rows. */
export function guideOverlay({ name, width, sample, detail, body }) {
  let view = null;
  let moving = false;
  const draw = () => {
    const shown = moving ? sample : view;
    document.body.classList.toggle('moving', moving);
    if (!shown) return document.body.replaceChildren();
    document.body.replaceChildren(h('section', { class: `guide ${name}` },
      h('header', {}, icon(shown.icon), h('b', {}, shown.name), h('span', {}, detail(shown))),
      body(shown)));
  };
  listen(name, ({ payload }) => { view = payload; draw(); });
  placeOverlay(name, width, (value) => { moving = value; draw(); });
}
