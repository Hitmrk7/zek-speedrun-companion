// Opening animation, played once over the page while it loads. A click, Escape or Space skips it.
import { brandLines } from './brand.js';

const LONGEST = 12000;
const wait = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });

async function play(frame, user) {
  if (frame.contentDocument?.readyState !== 'complete' || !frame.contentWindow.ZekIntro) {
    await new Promise((resolve) => { frame.addEventListener('load', resolve, { once: true }); });
  }
  const intro = frame.contentWindow.ZekIntro;
  user.then((known) => intro.setTitle(...brandLines(known)));
  frame.contentWindow.focus();
  const { reason } = await intro.finished;
  if (reason === 'complete') await wait(450);
}

/** `user`: a promise of who is signed in, or null. Resolves once the app is visible. A broken animation must never block it. */
export async function opening(user) {
  const frame = document.getElementById('intro');
  await Promise.race([play(frame, user).catch(() => {}), wait(LONGEST)]);
  frame.classList.add('done');
  await wait(350);
  frame.remove();
}
