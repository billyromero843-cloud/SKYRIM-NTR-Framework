'use strict';
(() => {
  const channel = window.magelight;
  const byId = id => document.getElementById(id);
  const modal = byId('scene');
  const choices = byId('choices');
  const close = byId('close');
  let current = null;
  let sent = false;

  const isObject = value => value && typeof value === 'object' && !Array.isArray(value);
  const isText = value => typeof value === 'string';

  function clear() {
    modal.hidden = true;
    current = null;
    sent = false;
    document.documentElement.lang = 'en-US';
    document.title = 'Scene';
    byId('title').textContent = '';
    byId('body').textContent = '';
    choices.textContent = '';
    close.textContent = '';
    close.disabled = true;
  }

  function send(state, choice) {
    if (!state || current !== state || sent) return;
    sent = true;
    for (const button of choices.children) button.disabled = true;
    close.disabled = true;
    channel.send('ntrSceneAction', JSON.stringify({operation: state.operation, choice}));
  }

  function receive(payload) {
    let state;
    try { state = typeof payload === 'string' ? JSON.parse(payload) : payload; }
    catch (_) { return; }
    if (state === null) { clear(); return; }
    if (!isObject(state) || !isText(state.operation) || !isText(state.title) || !isText(state.body) ||
        !isText(state.close) || !isText(state.locale) || !Array.isArray(state.choices)) return;
    const options = Array.from(state.choices);
    if (!options.every(choice => isObject(choice) && isText(choice.id) && isText(choice.label))) return;

    // The operation identifies the current presentation until the host clears or replaces it.
    if (current?.operation === state.operation) return;
    current = {operation: state.operation};
    const presentation = current;
    sent = false;
    document.documentElement.lang = state.locale;
    document.title = state.title;
    byId('title').textContent = state.title;
    byId('body').textContent = state.body;
    choices.textContent = '';
    for (const {id, label} of options) {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = label;
      button.addEventListener('click', () => send(presentation, id));
      choices.appendChild(button);
    }
    close.textContent = state.close || 'Close';
    close.disabled = false;
    modal.hidden = false;
    modal.scrollTop = 0;
    choices.firstElementChild?.focus({preventScroll:true});
  }

  close.addEventListener('click', () => send(current, null));
  document.addEventListener('keydown',e=>{
    if(!current||sent||e.repeat)return;
    if(e.key==='Escape'){e.preventDefault();send(current,null);return;}
    const step={ArrowDown:1,ArrowRight:1,ArrowUp:-1,ArrowLeft:-1}[e.key];
    if(!step)return;
    e.preventDefault();
    const items=[...choices.children,close];
    items[(items.indexOf(document.activeElement)+step+items.length)%items.length].focus();
  });
  if (channel && typeof channel.on === 'function' && typeof channel.send === 'function') {
    channel.on('ntrSceneState', receive);
  }
})();
