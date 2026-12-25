'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');

const script = fs.readFileSync(path.join(__dirname, '..', 'scene.js'), 'utf8');

function setup() {
  const listeners = {};
  const sent = [];
  function node() {
    let text = '';
    return {
      hidden: false, disabled: false, children: [], listeners: {},
      get textContent() { return text; },
      set textContent(value) { text = value; this.children.length = 0; },
      appendChild(child) { this.children.push(child); },
      addEventListener(type, callback) { this.listeners[type] = callback; },
      click() { if (!this.disabled) this.listeners.click?.(); }
    };
  }
  const nodes = {scene: node(), title: node(), body: node(), choices: node(), close: node()};
  nodes.scene.hidden = true;
  const document = {
    title: 'Scene', documentElement: {lang: 'en-US'},
    getElementById(id) { return nodes[id]; },
    createElement() { return node(); }
  };
  const context = {
    window: {magelight: {
      on(channel, callback) { listeners[channel] = callback; },
      send(channel, payload) { sent.push([channel, JSON.parse(payload)]); }
    }},
    document  };
  vm.runInNewContext(script, context);
  return {listeners, sent, nodes};
}

const greeting = {
  operation: 'greet', title: 'Hello', body: 'Good morning, traveler.',
  choices: [{id: 'wave', label: 'Say hello'}, {id: 'leave', label: 'Leave'}],
  close: 'Close', locale: 'en-US'
};

test('selects one choice and disables the displayed controls', () => {
  const ui = setup();
  assert.equal(ui.nodes.scene.hidden, true);
  ui.listeners.ntrSceneState(greeting);
  assert.equal(ui.nodes.scene.hidden, false);
  ui.nodes.choices.children[0].click();
  ui.nodes.choices.children[1].click();
  ui.nodes.close.click();
  assert.deepEqual(ui.sent, [['ntrSceneAction', {operation: 'greet', choice: 'wave'}]]);
  assert.equal(ui.nodes.choices.children[0].disabled, true);
  assert.equal(ui.nodes.choices.children[1].disabled, true);
  assert.equal(ui.nodes.close.disabled, true);
});

test('close sends a dismissed action with a null choice', () => {
  const ui = setup();
  ui.listeners.ntrSceneState(JSON.stringify(greeting));
  ui.nodes.close.click();
  assert.deepEqual(ui.sent, [['ntrSceneAction', {operation: 'greet', choice: null}]]);
});

test('stale buttons cannot ignore a new event; explicit ignore is sent once', () => {
  const ui = setup();
  const event = {...greeting, choices:[{id:'ignore',label:'Ignore'}]};
  ui.listeners.ntrSceneState(event);
  const old = ui.nodes.choices.children[0];
  ui.listeners.ntrSceneState({...event, operation:'next'});
  old.click();
  assert.deepEqual(ui.sent, []);
  ui.nodes.choices.children[0].click();
  ui.nodes.close.click();
  assert.deepEqual(ui.sent, [['ntrSceneAction', {operation:'next',choice:'ignore'}]]);
});

test('repeated snapshot does not re-enable controls after a response', () => {
  const ui = setup();
  ui.listeners.ntrSceneState(greeting);
  ui.nodes.choices.children[0].click();
  ui.listeners.ntrSceneState(JSON.stringify(greeting));
  assert.equal(ui.nodes.choices.children[0].disabled, true);
  ui.nodes.choices.children[1].click();
  ui.nodes.close.click();
  assert.equal(ui.sent.length, 1);
  ui.listeners.ntrSceneState({...greeting, operation: 'greet-again'});
  ui.nodes.close.click();
  assert.deepEqual(ui.sent[1], ['ntrSceneAction', {operation: 'greet-again', choice: null}]);
});

test('renders supplied text as textContent', () => {
  const ui = setup();
  const state = {...greeting, title: '<b>Hello</b>', body: '<script>alert(1)</script>'};
  ui.listeners.ntrSceneState(state);
  assert.equal(ui.nodes.title.textContent, '<b>Hello</b>');
  assert.equal(ui.nodes.body.textContent, '<script>alert(1)</script>');
});

test('ignores malformed data and null clears the scene', () => {
  const ui = setup();
  ui.listeners.ntrSceneState(greeting);
  ui.listeners.ntrSceneState({operation: 'broken', title: 'No body'});
  assert.equal(ui.nodes.title.textContent, 'Hello');
  ui.listeners.ntrSceneState(null);
  assert.equal(ui.nodes.title.textContent, '');
  assert.equal(ui.nodes.body.textContent, '');
  assert.equal(ui.nodes.choices.children.length, 0);
});
