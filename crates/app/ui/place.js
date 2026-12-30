// Size, place, opacity and dragging, shared by all the overlays.

const { invoke } = window.__TAURI__.core;
// Each overlay only hears its own layout.
const self = window.__TAURI__.webviewWindow.getCurrentWebviewWindow();

// The app decides the size and place on the screen, in screen pixels. Windows may stretch the
// window over the whole screen, as on handhelds: the content must not grow with it.
let layout = null;
let designWidth = 0;
let moving = false;
let changed = () => {};
function fit() {
  if (!layout) return;
  const ratio = window.devicePixelRatio;
  const zoom = layout.width / designWidth / ratio;
  document.documentElement.style.zoom = zoom;
  document.body.style.translate = `${layout.x / ratio / zoom}px ${layout.y / ratio / zoom}px`;
}
function applyLayout(next) {
  layout = next;
  fit();
}
window.addEventListener('resize', fit);

// A mouse moves the window itself. A finger, or a stretched window, moves the content.
let drag = null;
document.addEventListener('mousedown', () => { if (moving && !layout?.stretched) invoke('drag_overlay'); });
document.addEventListener('pointerdown', (event) => {
  if (!moving || (!layout?.stretched && event.pointerType === 'mouse')) return;
  event.preventDefault();
  document.body.setPointerCapture(event.pointerId);
  drag = { x: event.screenX, y: event.screenY };
});
document.addEventListener('pointermove', (event) => {
  if (!drag) return;
  const ratio = window.devicePixelRatio;
  const dx = Math.round((event.screenX - drag.x) * ratio);
  const dy = Math.round((event.screenY - drag.y) * ratio);
  if (!dx && !dy) return;
  drag = { x: drag.x + dx / ratio, y: drag.y + dy / ratio };
  invoke('shift_overlay', { dx, dy });
});
for (const name of ['pointerup', 'pointercancel']) {
  document.addEventListener(name, () => {
    if (!drag) return;
    drag = null;
    // Stretched, the overlay hides the Done button: letting go is enough.
    if (layout?.stretched) invoke('move_overlay', { moving: null });
  });
}

/** `width` is the width of the window at 1440p. `onMoving` is called when dragging starts or stops. */
export function placeOverlay(name, width, onMoving) {
  designWidth = width;
  changed = onMoving;
  self.listen('layout', ({ payload }) => applyLayout(payload));
  self.listen('moving', ({ payload }) => {
    moving = payload === name;
    changed(moving);
  });
  // The settings of the timer have no prefix.
  const opacity = name === 'timer' ? 'opacity' : `${name}_opacity`;
  const applyOpacity = (settings) => { document.documentElement.style.opacity = settings[opacity]; };
  window.__TAURI__.event.listen('settings', ({ payload }) => applyOpacity(payload));
  invoke('current_settings').then(applyOpacity);
  invoke('overlay_layout').then((first) => { if (first && !layout) applyLayout(first); });
}
