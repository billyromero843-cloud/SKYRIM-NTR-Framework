const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '..', 'Magelight', 'NTRFramework', 'dialogue.js'), 'utf8');
function setup() {
  const nodes = {subtitle: {hidden:true}, speaker:{}, line:{}};
  const handlers = {};
  const document = {documentElement:{}, getElementById: id => nodes[id]};
  vm.runInNewContext(source, {document, window:{magelight:{on(name, fn) { handlers[name] = fn; }}}});
  return {nodes, handlers, document};
}

test('renders actor names and JSON subtitles literally and changes speaker between operations', () => {
  const {nodes, handlers, document} = setup();
  handlers.ntrDialogueSpeaker('信使');
  handlers.ntrDialogueState(JSON.stringify({operation:'line-1', text:'<b>字条</b>', locale:'zh-CN'}));
  assert.equal(nodes.subtitle.hidden, false);
  assert.equal(nodes.speaker.textContent, '信使: ');
  assert.equal(nodes.line.textContent, '<b>字条</b>');
  assert.equal(document.documentElement.lang, 'zh-CN');
  handlers.ntrDialogueSpeaker('瑟拉娜');
  handlers.ntrDialogueState({operation:'line-1', text:'重复回执', locale:'zh-CN'});
  assert.equal(nodes.speaker.textContent, '信使: ');
  handlers.ntrDialogueState({operation:'line-2', text:'谢谢。', locale:'zh-CN'});
  assert.equal(nodes.speaker.textContent, '瑟拉娜: ');
  assert.equal(nodes.line.textContent, '谢谢。');
});

test('host clear removes the subtitle and stale speaker name', () => {
  const {nodes, handlers} = setup();
  handlers.ntrDialogueSpeaker('Courier');
  handlers.ntrDialogueState({operation:'one', text:'Hello.', locale:'en-US'});
  handlers.ntrDialogueState('null');
  assert.equal(nodes.subtitle.hidden, true);
  assert.equal(nodes.line.textContent, '');
  handlers.ntrDialogueState('{');
  assert.equal(nodes.subtitle.hidden, true);
  handlers.ntrDialogueState({operation:'two', text:'Next.', locale:'en-US'});
  assert.equal(nodes.speaker.textContent, '');
});
