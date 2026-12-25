const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const html = fs.readFileSync(require.resolve('../Magelight/NTRFramework/note.html'),'utf8');
function open() {
  const nodes = {}, messages = [], handlers = {};
  const document = {
    documentElement:{},
    getElementById(id) {
      return nodes[id] ??= {addEventListener(name,fn) { this[name]=fn; }};
    }
  };
  const magelight = {
    on(name,fn) { handlers[name]=fn; },
    send(...args) { messages.push(args); }
  };
  vm.runInNewContext(html.match(/<script>([\s\S]+?)<\/script>/)[1],{document,window:{magelight}});
  return {nodes,messages,show:handlers.ntrNoteState};
}
test('only explicit read sends the current receipt once',()=>{
  const {nodes,messages,show}=open();
  show(JSON.stringify({title:'线索',body:'<正文>',receipt:'read-21',read:'阅读'}));
  assert.equal(nodes.body.textContent,'<正文>');
  assert.equal(nodes.read.hidden,false);
  assert.equal(messages.length,0);
  nodes.read.click();
  nodes.read.click();
  assert.deepEqual(messages,[['ntrNoteAction','read-21']]);
});
test('closing and opening an ordinary note never acknowledges a clue',()=>{
  const {nodes,messages,show}=open();
  show({title:'a',body:'b',receipt:'read-33'});
  nodes.close.click();
  show({title:'other',body:'note'});
  assert.equal(nodes.read.hidden,true);
  nodes.read.click();
  assert.deepEqual(messages,[['ntrNoteAction','close']]);
});
