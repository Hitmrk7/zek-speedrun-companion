// Updates: one check at launch, then only when asked in Options. Nothing installs without a click.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let busy = false;

function say(text) {
  $('update-status').textContent = text;
}

function setBusy(value) {
  busy = value;
  $('check-update').disabled = value;
  $('install-update').disabled = value;
}

function togglePanel(open) {
  $('options-panel').hidden = !open;
  $('options-button').setAttribute('aria-expanded', String(open));
}

export function closeOptions() {
  togglePanel(false);
}

async function check() {
  const { available } = await invoke('check_update');
  $('install-update').hidden = !available;
  $('install-update').textContent = `Install version ${available}`;
  say(available ? `Version ${available} is available.` : 'You have the latest version.');
  return available;
}

async function install() {
  if (busy) return;
  setBusy(true);
  say('Downloading…');
  try {
    // The app closes by itself here, then the installer opens it again.
    await invoke('install_update');
  } catch (error) {
    say(String(error));
  }
  setBusy(false);
}

export function setupUpdates(closeOthers, opened) {
  $('options-button').addEventListener('click', () => {
    const open = $('options-panel').hidden;
    if (open) closeOthers();
    togglePanel(open);
  });
  $('check-update').addEventListener('click', async () => {
    if (busy) return;
    setBusy(true);
    say('Checking…');
    await check().catch((error) => say(String(error)));
    setBusy(false);
  });
  $('install-update').addEventListener('click', install);
  $('update-no').addEventListener('click', () => $('update-dialog').close());
  $('update-yes').addEventListener('click', () => {
    $('update-dialog').close();
    closeOthers();
    togglePanel(true);
    install();
  });
  listen('update-progress', ({ payload }) => say(payload == null ? 'Downloading…' : `Downloading… ${payload}%`));

  invoke('current_version').then((version) => { $('version').textContent = version; }, () => {});
  // Without internet the app must still open normally: the reason is only shown in Options.
  check().then(async (available) => {
    if (!available) return;
    await opened;
    $('update-text').textContent = `Version ${available} is ready to install. The app will close and open again. Your runs are kept.`;
    $('update-dialog').showModal();
  }, (error) => say(String(error)));
}
