'use strict';
(() => {
  const channel = window.magelight;
  const box = document.getElementById('subtitle');
  const speaker = document.getElementById('speaker');
  const line = document.getElementById('line');
  let speakerName = '';
  let current = null;
  function clear() {
    current = null;
    speakerName = '';
    box.hidden = true;
    speaker.textContent = '';
    line.textContent = '';
  }
  function receive(payload) {
    let state;
    try { state = typeof payload === 'string' ? JSON.parse(payload) : payload; } catch (_) { return; }
    if (state === null) { clear(); return; }
    if (!state || typeof state !== 'object' || Array.isArray(state) ||
        typeof state.operation !== 'string' || !state.operation ||
        typeof state.text !== 'string' || typeof state.locale !== 'string') return;
    if (current === state.operation) return;
    current = state.operation;
    document.documentElement.lang = state.locale;
    speaker.textContent = speakerName ? speakerName + ': ' : '';
    line.textContent = state.text;
    box.hidden = false;
  }
  if (channel && typeof channel.on === 'function') {
    channel.on('ntrDialogueSpeaker', value => { speakerName = typeof value === 'string' ? value : ''; });
    channel.on('ntrDialogueState', receive);
  }
})();
