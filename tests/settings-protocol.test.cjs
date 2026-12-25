const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { test } = require('node:test');
const vm = require('node:vm');
const source = readFileSync(resolve(__dirname, '../Magelight/NTRFramework/settings.js'), 'utf8');

function boot() {
  class Element {
    children = [];
    events = {};
    attributes = {};
    set textContent(value) { this.text = value; this.children = []; }
    get textContent() { return this.text; }
    appendChild(child) { this.children.push(child); }
    setAttribute(key, value) { this.attributes[key] = value; }
    addEventListener(key, handler) { this.events[key] = handler; }
  }
  const ids = Object.fromEntries(['heading','close','sections','rows','title','intro','status','tools'].map(id => [id, new Element()]));
  const document = {documentElement: {}, getElementById: id => ids[id], createElement: () => new Element()};
  const requests = [], listeners = new Map(), timers = new Map();
  const magelight = {
    send(channel, payload) { assert.equal(channel, 'ntrFrameworkSettingsAction'); requests.push(JSON.parse(payload)); },
    on(channel, handler) { listeners.set(channel, handler); }
  };
  let nextTimer = 0;
  vm.runInNewContext(source, {window:{magelight}, document,
    setTimeout: callback => { timers.set(++nextTimer, callback); return nextTimer; },
    clearTimeout: id => timers.delete(id)
  });
  return {document, ids, requests, timers,
    receive: snapshot => listeners.get('ntrFrameworkSettingsState')(JSON.stringify(snapshot)),
    controls: () => ids.rows.children[0].children[1].children,
  };
}

function snapshot(fields = {}) {
  return {protocol:1, session:'save-a', requestId:null, revision:1, ok:true, locale:'en-US',
    strings:{'ui.settings.title':'Settings','ui.common.close':'Close','enabled':'Enabled','on':'On','off':'Off','general':'General'},
    settings:{'core:enabled':true}, sections:[{id:'general', labelKey:'general', rows:[{
      key:'core:enabled', kind:'toggle', labelKey:'enabled', options:[{value:true,labelKey:'on'},{value:false,labelKey:'off'}]
    }]}], ...fields};
}

if (process.env.NTR_TEST_SNAPSHOT) test('Rust snapshot renders every tab', () => {
  const ui = boot();
  const state = JSON.parse(process.env.NTR_TEST_SNAPSHOT);
  if (process.env.NTR_PREVIEW === '1') {
    const html=readFileSync(resolve(__dirname,'../Magelight/NTRFramework/index.html'),'utf8');
    const preview=html.replace('<script src="settings.js"></script>',()=>`<script>
      window.magelight={on(_,f){this.receive=f},send(_,raw){
        if(JSON.parse(raw).action==='sync')this.receive(JSON.stringify(${JSON.stringify(state).replace(/</g,'\\u003c')}));
      }};
      ${source}
      document.getElementById('badge').textContent='Beta 2 · 只读测试预览';
    </script>`);
    require('node:fs').writeFileSync(resolve(__dirname,'../target/settings-preview.html'),preview);
  }
  ui.receive(state);
  assert.equal(ui.document.documentElement.lang, 'zh-CN');
  assert.equal(ui.ids.sections.children.length, state.sections.length);
  for (const [i, tab] of ui.ids.sections.children.entries()) {
    tab.events.click();
    assert.equal(ui.ids.rows.children.length,state.sections[i].rows.length);
  }
  const general = state.sections.findIndex(s => s.id === 'general');
  ui.ids.sections.children[general].events.click();
  const mode = state.sections[general].rows.findIndex(r => r.key === 'core:debug');
  assert.equal(ui.ids.rows.children[mode].children[1].children[0].attributes['aria-pressed'], 'true');
  assert.ok(!state.sections[general].rows.some(r => r.key === 'sim:log'));
  const logging = state.sections.findIndex(s => s.id === 'logging');
  ui.ids.sections.children[logging].events.click();
  const row = state.sections[logging].rows.findIndex(r => r.key === 'sim:log');
  const levels = ui.ids.rows.children[row].children[1].children;
  assert.deepEqual(levels.map(b => b.textContent), ['错误','标准','详细','深度追踪']);
  assert.equal(levels[2].attributes['aria-pressed'], 'true');
  levels[1].events.click();
  assert.equal(ui.requests.at(-1).key, 'sim:log');
  assert.equal(ui.requests.at(-1).value, 2);
});

test('journal filters locally, refreshes read-only and forgets filters across saves',()=>{
  const ui=boot();
  const s=snapshot({strings:{a:'简拉萨',b:'<b>Other</b>',c:'Guest'},sections:[{id:'archive',rows:[
    {key:'a',kind:'text',labelKey:'a',helpKey:'c'},{key:'b',kind:'text',labelKey:'b'}]}]});
  ui.receive(s);
  const [search,count,refresh]=ui.ids.tools.children;
  search.value='GUEST 简拉萨';
  search.events.input();
  assert.equal(count.textContent,'1 / 2');
  assert.equal(ui.ids.rows.children[1].hidden,true);
  assert.equal(ui.ids.rows.children[1].children[0].children[0].textContent,'<b>Other</b>');
  assert.equal(ui.requests.length,1);
  refresh.events.click();
  assert.equal(ui.requests.at(-1).action,'sync');
  ui.receive({...s,session:'save-b'});
  assert.equal(ui.ids.tools.children[0].value,'');
  assert.equal(ui.ids.rows.children[1].hidden,false);
});

test('event cleanup and pack replay require confirmation and allow cancellation', () => {
  const ui = boot();
  const state = snapshot();
  state.sections[0].rows = [{kind:'button',action:'set',key:'events:clear',confirmKey:'warning'}];
  ui.receive(state);
  ui.controls()[0].events.click();
  ui.controls()[1].events.click();
  assert.equal(ui.requests.length,1);
  ui.controls()[0].events.click();
  ui.controls()[2].events.click();
  assert.equal(ui.requests[1].key,'events:clear');
  const pack = boot();
  const settings = snapshot();
  settings.sections[0].rows[0].pack = {id:'example',repeat:false,enabled:true,blocked:[]};
  pack.receive(settings);
  const group = pack.ids.rows.children[0].children[0].children[1];
  group.children[1].events.click();
  assert.equal(pack.requests.length,1);
  group.children[2].events.click();
  assert.equal(pack.requests[1].key,'rearm:example');
  for (const [index, action] of [[2,'restart'],[3,'purge']]) {
    const target=boot();
    target.receive(settings);
    const buttons=target.ids.rows.children[0].children[0].children[1];
    buttons.children[index].events.click();
    assert.equal(target.requests.length,1);
    buttons.children[2].events.click();
    assert.equal(target.requests[1].key,action+':example');
  }
  for (const repeat of [false,true]) {
    const toggle = boot();
    settings.sections[0].rows[0].pack.repeat = repeat;
    toggle.receive(settings);
    toggle.ids.rows.children[0].children[0].children[1].children[0].events.click();
    assert.equal(toggle.requests[1].key,'repeat:example');
    assert.equal(toggle.requests[1].value,!repeat);
  }
});

test('nearby hints and diagnostics keep the whole settings snapshot usable', () => {
  const ui = boot();
  ui.receive(snapshot());
  const state = snapshot({revision:2, locale:'zh-CN'});
  for (const id of ['relationships','diagnostics']) {
    state.sections.push({id,rows:[{kind:'text',key:id,labelKey:id}]});
  }
  ui.receive(state);
  assert.equal(ui.document.documentElement.lang,'zh-CN');
  assert.equal(ui.ids.sections.children.length,3);
  ui.ids.sections.children[2].events.click();
  assert.equal(ui.controls().length,0);
});

test('duration multiplier sends a number and keeps the authoritative value until acknowledged', () => {
  const ui = boot();
  ui.receive(snapshot({settings:{'sim:multiplier':1},sections:[{id:'simulation',rows:[
    {kind:'number',key:'sim:multiplier',min:0.25,max:4,step:0.25}
  ]}]}));
  const input = ui.controls()[0];
  input.valueAsNumber = 0.5;
  input.events.change();
  assert.equal(ui.requests[1].key, 'sim:multiplier');
  assert.equal(ui.requests[1].value, 0.5);
  assert.equal(ui.controls()[0].value, 1);
  assert.equal(ui.controls()[0].disabled, true);
});

test('resource button waits for host acknowledgement and displays localized result', () => {
  const ui = boot();
  const state = snapshot({strings: {'probe.run':'Create resources','probe.placed':'Placed'},
    sections:[{id:'probe', rows:[{key:'probe:run',kind:'button',labelKey:'probe.run'}]}]});
  ui.receive(state);
  assert.equal(ui.controls()[0].disabled, false);
  ui.controls()[0].events.click();
  assert.equal(ui.requests[1].action, 'probe');
  assert.equal(ui.requests[1].key, 'run');
  assert.equal(ui.controls()[0].disabled, true);
  ui.receive({...state, requestId:2, revision:2, statusKey:'probe.placed'});
  assert.equal(ui.controls()[0].disabled, false);
  assert.equal(ui.ids.status.textContent, 'Placed');
});

test('requests authoritative snapshots and does not apply optimistic changes', () => {
  const ui = boot();
  assert.deepEqual(ui.requests[0], {protocol:1, session:null, revision:0, requestId:1, action:'sync'});
  ui.receive(snapshot({requestId:1}));
  assert.equal(ui.controls()[1].disabled, false, 'the first snapshot must enable the settings controls');
  ui.controls()[1].events.click();
  assert.deepEqual(ui.requests[1], {protocol:1, session:'save-a', revision:1, requestId:2, action:'set', key:'core:enabled', value:false});
  assert.equal(ui.controls()[0].attributes['aria-pressed'], 'true');
  assert.equal(ui.controls()[1].disabled, true);
  ui.receive(snapshot({requestId:2, revision:2, settings:{'core:enabled':false}}));
  assert.equal(ui.controls()[1].attributes['aria-pressed'], 'true');
  assert.equal(ui.controls()[1].disabled, false);
  assert.equal(ui.timers.size, 0);
  ui.ids.close.events.click();
  assert.deepEqual(ui.requests[2], {protocol:1, session:'save-a', revision:2, requestId:3, action:'close'});
});

test('read-load refresh updates strings and ignores stale revisions and sessions', () => {
  const ui = boot();
  ui.receive(snapshot());
  ui.controls()[1].events.click();
  ui.receive(snapshot({session:'save-b', revision:0, locale:'zh-CN', strings:{'ui.settings.title':'框架设置'}}));
  assert.equal(ui.document.documentElement.lang, 'zh-CN');
  assert.equal(ui.ids.heading.textContent, '框架设置');
  assert.equal(ui.timers.size, 0);
  ui.receive(snapshot({requestId:2, revision:50}));
  ui.receive(snapshot({revision:51}));
  assert.equal(ui.ids.heading.textContent, '框架设置');
  ui.receive(snapshot({session:'save-b', revision:2}));
  ui.receive(snapshot({session:'save-b', revision:1, locale:'zh-CN'}));
  assert.equal(ui.document.documentElement.lang, 'en-US');
});

test('timeout requests resync and ignores the timed-out request', () => {
  const ui = boot();
  ui.receive(snapshot());
  ui.controls()[1].events.click();
  ui.timers.values().next().value();
  assert.equal(ui.requests[2].action, 'sync');
  ui.receive(snapshot({requestId:2, revision:2, settings:{'core:enabled':false}}));
  assert.equal(ui.controls()[0].attributes['aria-pressed'], 'true');
  ui.receive(snapshot({requestId:3, revision:2, settings:{'core:enabled':false}}));
  assert.equal(ui.controls()[1].attributes['aria-pressed'], 'true');
});
