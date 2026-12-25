'use strict';
(() => {
  const channel = window.magelight;
  const byId = id => document.getElementById(id);
  const actionChannel = 'ntrFrameworkSettingsAction';
  const stateChannel = 'ntrFrameworkSettingsState';
  let state = null, selected, pending = null, serial = 0;
  const retired = new Set();
  const filters = new Map();
  const integer = n => Number.isSafeInteger(n) && n >= 0;
  const object = v => v && typeof v === 'object' && !Array.isArray(v);
  const own = (v, k) => Object.prototype.hasOwnProperty.call(v, k);
  const text = key => key && own(state.strings, key) && typeof state.strings[key] === 'string' ? state.strings[key] : '';
  function element(tag, label, className) {
    const node = document.createElement(tag);
    node.textContent = label || '';
    if (className) node.className = className;
    return node;
  }
  function button(label, click) {
    const node = element('button', label);
    node.type = 'button';
    node.addEventListener('click', click);
    return node;
  }
  function confirmation(controls, key, warning) {
    controls.textContent = '';
    controls.appendChild(element('p', warning, 'confirm-warning'));
    controls.appendChild(button(text('events.cancel'), () => render()));
    controls.appendChild(button(text('events.confirm'), () => send('set', {key, value:true})));
  }
  function clearPending() {
    if (pending) clearTimeout(pending.timer);
    pending = null;
  }
  function send(action, fields = {}) {
    if ((action === 'set' || action === 'probe') && pending) return;
    const requestId = ++serial;
    const message = {protocol: 1, session: state?.session ?? null, revision: state?.revision ?? 0, requestId, action, ...fields};
    if (action === 'set' || action === 'probe') {
      pending = {requestId, timer: setTimeout(() => {
        clearPending();
        send('sync');
        render('ui.settings.syncing');
      }, 5000)};
      render('ui.settings.applying');
    }
    try { channel.send(actionChannel, JSON.stringify(message)); }
    catch (_) { clearPending(); if (state) render('ui.settings.disconnected'); }
  }
  function render(statusKey) {
    document.documentElement.lang = state.locale;
    document.title = text('ui.settings.title');
    byId('heading').textContent = document.title;
    const close = byId('close');
    close.textContent = text('ui.common.close');
    close.hidden = !close.textContent;
    byId('status').textContent = text(statusKey);
    const nav = byId('sections'), rows = byId('rows');
    const focusId = document.activeElement?.id;
    nav.setAttribute('aria-label', text('ui.settings.sections'));
    nav.textContent = rows.textContent = '';
    const section = state.sections.find(s => s.id === selected) ?? state.sections[0];
    selected = section?.id;
    byId('title').textContent = text(section?.labelKey);
    byId('intro').textContent = text(section?.helpKey);
    for (const s of state.sections) {
      const tab = button(text(s.labelKey), () => { selected = s.id; render(); window.scrollTo?.(0,0); });
      tab.id = 'section-' + s.id;
      if (s === section) tab.setAttribute('aria-current', 'page');
      nav.appendChild(tab);
    }
    const tools = byId('tools'), records = [];
    if (tools) tools.textContent = '';
    const searchable = ['overview','archive','triggers','packages','visitors'].includes(selected);
    for (const row of section?.rows ?? []) {
      const wrap = element('div', '', 'row'), labels = element('div'), controls = element('div', '', 'choices');
      const pack = row.pack;
      const label = pack?.title || pack?.id || text(row.labelKey);
      if (searchable) {
        if (row.kind === 'text') wrap.className += selected === 'triggers' ? ' record check' : ' record';
        records.push([wrap,[label,text(row.helpKey),pack?.id,pack?.description].join(' ').toLowerCase()]);
      }
      if (row.action !== 'set') labels.appendChild(element('h3', label));
      else wrap.className += ' action';
      if (pack) {
        if (typeof pack.repeat === 'boolean') {
          const replay = element('div', '', 'choices replay');
          const repeat = button(text(pack.repeat ? 'events.auto' : 'events.default'),
            () => send('set', {key:'repeat:' + pack.id, value:!pack.repeat}));
          repeat.setAttribute('aria-pressed', String(pack.repeat));
          const reset = button(text('events.reset'), () =>
            confirmation(replay, 'rearm:' + pack.id, text('events.resetWarning')));
          reset.disabled = repeat.disabled = pending !== null;
          replay.appendChild(repeat);
          replay.appendChild(reset);
          for (const action of ['restart', 'purge']) {
            const item = button(text('events.' + action), () =>
              confirmation(replay, action + ':' + pack.id, text('events.' + action + 'Warning')));
            item.disabled = pending !== null;
            replay.appendChild(item);
          }
          labels.appendChild(replay);
        }
        labels.appendChild(element('p', [pack.id, pack.version, pack.author].filter(Boolean).join(' · '), 'desc'));
        if (pack.progress) labels.appendChild(element('p', pack.progress, 'desc'));
        labels.appendChild(element('p', pack.description || text('ui.packs.noDescription'), 'desc pack-description'));
        if (pack.enabled && pack.blocked.length) {
          labels.appendChild(element('p', text('ui.packs.blocked') + ' ' + pack.blocked.join(', '), 'desc'));
        }
      } else {
        const details=text(row.helpKey);
        if(selected==='archive' && details.includes('\n')){
          const [first,...rest]=details.split('\n');
          labels.appendChild(element('p',first,'desc'));
          const more=element('details');
          more.open=true;
          more.appendChild(element('summary',state.locale==='zh-CN'?'更多记录与时间线':'Details and timeline'));
          for(const line of rest)more.appendChild(element('p',line,'desc'));
          labels.appendChild(more);
        }else labels.appendChild(element('p', details, 'desc'));
      }
      controls.setAttribute('role', 'group');
      controls.setAttribute('aria-label', label);
      if (row.kind === 'text' && row.meter?.length === 2 && row.meter[1] > 0) {
        const bar = element('progress');
        bar.max = row.meter[1];
        bar.value = row.meter[0];
        bar.setAttribute('aria-label', label);
        controls.appendChild(bar);
      }
      const value = own(state.settings, row.key) ? state.settings[row.key] : undefined;
      const disabled = row.enabled === false || (row.kind !== 'button' && value === undefined) || pending !== null;
      if (row.kind === 'button') {
        const control = button(text(row.labelKey), () => {
          if (row.confirmKey) return confirmation(controls, row.key, text(row.confirmKey));
          if (row.key === 'sim:retry' || row.action === 'set') send('set',{key:row.key,value:true});
          else if (row.key === 'scene:read_latest') send('note.read_latest');
          else send(row.action === 'scene.start' ? 'scene.start' : 'probe', {key: row.graph || 'run'});
        });
        control.disabled = disabled;
        controls.appendChild(control);
      } else if (row.kind === 'number') {
        const input = element('input');
        input.type = 'number';
        input.id = 'choice-' + row.key;
        input.value = value ?? '';
        input.min = row.min ?? '';
        input.max = row.max ?? '';
        input.step = row.step ?? 'any';
        input.disabled = disabled;
        input.setAttribute('aria-label', text(row.labelKey));
        input.addEventListener('change', () => {
          const next = input.valueAsNumber;
          input.value = value ?? '';
          if (Number.isFinite(next) && next !== value) send('set', {key: row.key, value: next});
        });
        controls.appendChild(input);
      } else if (row.kind !== 'text') {
        for (const [i, option] of (row.options ?? []).entries()) {
          const control = button(text(option.labelKey), () => {
            if (value !== option.value) send('set', {key: row.key, value: option.value});
          });
          control.id = 'choice-' + row.key + '-' + i;
          control.setAttribute('aria-pressed', String(value === option.value));
          control.disabled = disabled;
          controls.appendChild(control);
        }
      }
      wrap.appendChild(labels);
      wrap.appendChild(controls);
      rows.appendChild(wrap);
    }
    if (tools && searchable) {
      const zh = state.locale === 'zh-CN', input = element('input'), count = element('span');
      input.type = 'search';
      input.placeholder = zh ? '搜索姓名、线索或内容包' : 'Search people, clues or packs';
      input.setAttribute('aria-label',input.placeholder);
      count.setAttribute('aria-live','polite');
      input.value = filters.get(selected) || '';
      const filter = () => {
        const query = input.value.trim().toLowerCase().split(/\s+/);
        filters.set(selected,input.value);
        let visible = 0;
        for (const [row,content] of records) {
          row.hidden = !query.every(word=>content.includes(word));
          if (!row.hidden) visible++;
        }
        count.textContent = `${visible} / ${records.length}`;
      };
      input.addEventListener('input',filter);
      const refresh = button(zh?'刷新':'Refresh',()=>send('sync'));
      refresh.disabled = pending !== null;
      tools.appendChild(input);
      tools.appendChild(count);
      tools.appendChild(refresh);
      filter();
    }
    const focused = focusId && byId(focusId);
    if (focused && !focused.disabled) focused.focus();
  }
  function receive(payload) {
    let next;
    try { next = JSON.parse(payload); } catch (_) { return; }
    if (!object(next) || next.protocol !== 1 || typeof next.session !== 'string' || !next.session ||
        !integer(next.revision) || !(next.requestId === null || integer(next.requestId)) ||
        typeof next.ok !== 'boolean' || typeof next.locale !== 'string' || !object(next.strings) ||
        !object(next.settings) || !Array.isArray(next.sections) ||
        !next.sections.every(s => object(s) && typeof s.id === 'string' && Array.isArray(s.rows) &&
          s.rows.every(r => object(r) && typeof r.key === 'string' &&
            (r.kind === 'button' || r.kind === 'number' || r.kind === 'text' ||
              (Array.isArray(r.options) && r.options.every(object)))))) return;
    if (retired.has(next.session)) return;
    const changed = state?.session !== next.session;
    if (changed && state) {
      // A new session can only be introduced by an unsolicited host snapshot.
      if (next.requestId !== null) return;
      retired.add(state.session);
      filters.clear();
      selected = undefined;
    } else if (state && next.revision < state.revision) return;
    if (next.requestId !== null && next.requestId !== serial) return;
    if (pending && (changed || pending.requestId === next.requestId)) clearPending();
    state = next;
    render(pending ? 'ui.settings.applying' : next.ok ? next.statusKey || 'ui.settings.synced' : next.errorKey || 'ui.settings.rejected');
  }
  byId('close').addEventListener('click', () => send('close'));
  if (channel && typeof channel.on === 'function' && typeof channel.send === 'function') {
    channel.on(stateChannel, receive);
    send('sync');
  }
})();
