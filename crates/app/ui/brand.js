// The name next to the logo: the hunter once signed in, the app before that.
const $ = (id) => document.getElementById(id);
const LARGEST = 38;
const SMALLEST = 14;

export const brandLines = (user) => (user ? [user.name, 'Hunting Companion'] : ['Hunting', 'Companion']);

/** A long name gets smaller, then ends with dots. */
function fit() {
  const name = $('brand-name');
  name.style.fontSize = `${LARGEST}px`;
  const size = LARGEST * name.clientWidth / name.scrollWidth;
  name.style.fontSize = `${Math.max(SMALLEST, Math.min(LARGEST, Math.floor(size)))}px`;
}

export function showBrand(user) {
  const [name, app] = brandLines(user);
  if ($('brand-name').textContent === name && $('brand-app').textContent === app) return;
  $('brand-name').textContent = name;
  $('brand-name').title = user ? name : '';
  $('brand-app').textContent = app;
  fit();
}

document.fonts.ready.then(fit);
addEventListener('resize', fit);