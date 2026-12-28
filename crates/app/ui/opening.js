// Opening animation, played once over the page while it loads. A click, Escape or Space skips it.
const LONGEST = 12000;
const wait = (ms) => new Promise((resolve) => { setTimeout(resolve, ms); });

async function play(frame) {
  if (frame.contentDocument?.readyState !== 'complete' || !frame.contentWindow.ZekIntro) {
    await new Promise((resolve) => { frame.addEventListener('load', resolve, { once: true }); });
  }
  frame.contentWindow.focus();
  const { reason } = await frame.contentWindow.ZekIntro.finished;
  if (reason === 'complete') await wait(450);
}

/** Resolves once the app is visible. A broken animation must never block it. */
export async function opening() {
  const frame = document.getElementById('intro');
  await Promise.race([play(frame).catch(() => {}), wait(LONGEST)]);
  frame.classList.add('done');
  await wait(350);
  frame.remove();
}
