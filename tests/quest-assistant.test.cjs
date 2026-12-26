'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const http=require('node:http');
const dir='../tools/quest-editor/';
const assistant=require(dir+'assistant.js');
const provider=require(dir+'provider.js');
const model=require(dir+'model.js');
const actions=require(dir+'actions.js');
const {createSession}=require(dir+'mcp.cjs');
const {start}=require(dir+'bridge.cjs');
const batch=(...operations)=>JSON.stringify({operations});
const title={op:'set_dialogue',key:'title',zh:'山谷',en:'The valley'};
const fresh=[
  {op:'create_quest',id:'test.valley'},title,
  {op:'set_dialogue',key:'ask',zh:'出发吗？',en:'Leave now?'},
  {op:'set_dialogue',key:'yes',zh:'出发',en:'Go'},
  {op:'set_dialogue',key:'no',zh:'再等等',en:'Wait'},
  {op:'add_actor',id:'guide',role:{filter:'follower'}},
  {op:'add_variable',id:'go',variable:{initial:false}},
  {op:'add_objective',id:'decide',text:'ask'},
  {op:'add_panel',panel:{label:'ask',action:'choose'}},
  {op:'add_rule',rule:{on:'action.choose',do:[{scene:'decision'}]}},
  {op:'add_scene',id:'decision'},
  {op:'add_branch',scene:'decision',action:{kind:'choice',prompt:'ask',yes:'yes',no:'no',to:'later'}},
  {op:'add_action',scene:'decision',action:{kind:'assign',variable:'go',expression:'true'}},
  {op:'add_action',scene:'decision',action:{kind:'mark',label:'later'}},
  {op:'add_rule',rule:{on:'scene.decision.done',do:[{objective:{id:'decide',status:'done'}}]}}
];
test('capabilities cover every editor action; proposals compile without mutating the project',()=>{
  assert.deepEqual(Object.keys(assistant.capabilities().actions),Object.keys(actions.types));
  const base=model.sample();
  const {next,changes}=assistant.preview(base,'```json\n'+batch(...fresh)+'\n```','create');
  assert.deepEqual(base,model.sample());
  assert.equal(next.title.owner,'test.valley');
  assert.equal(next.scenes.decision.length,3);
  assert.ok(changes.some(d=>d.path==='quest.variables.lights'&&d.after===undefined));
  assert.ok(model.zip(next).length>0);
  assert.throws(()=>assistant.preview(base,batch(...fresh)));
  assert.throws(()=>assistant.preview(base,batch(title),'create'));
});
test('compiled project examples and partial edits preserve unrelated branches',()=>{
  for(const f of fs.readdirSync('tools/quest-editor').filter(n=>n.endsWith('.quest.json'))){
    const base=model.load(fs.readFileSync('tools/quest-editor/'+f,'utf8'));
    const r=assistant.preview(base,batch(title));
    assert.deepEqual(r.next.scenes,base.scenes);
    assert.equal(r.changes.length,2);
  }
  const p=model.sample();
  const {next}=assistant.preview(p,batch(
    {op:'remove',path:['quest','panels',0]},
    {op:'replace',path:['quest','rules',0],value:{on:'start',do:[{log:'title'}]}}));
  assert.deepEqual(next.quest.panels,[p.quest.panels[1]]);
  assert.deepEqual(next.quest.rules.slice(1),p.quest.rules.slice(1));
});
test('translation is restricted to a single locale and existing text keys',()=>{
  const p=model.sample(),op={op:'translate_project',locale:'en-US',texts:{title:'Signal fire'}};
  const {next}=assistant.preview(p,batch(op),'en-US');
  assert.equal(next.texts['en-US'].title,'Signal fire');
  assert.deepEqual(next.texts['zh-CN'],p.texts['zh-CN']);
  for(const bad of [title,{...op,locale:'zh-CN'},{...op,texts:{invalid:'X'}},fresh[0]])
    assert.throws(()=>assistant.preview(p,batch(bad),'en-US'));
  assert.equal(JSON.parse(assistant.messages(p,'Title','create')[1].content).context,null);
  assert.deepEqual(JSON.parse(assistant.messages(p,'Title','en-US')[1].content).context,p.texts);
});
test('untrusted response cannot run commands, escape fields, bypass checks or partially apply',()=>{
  const base=model.sample();
  for(const raw of [
    'not json','{"operations":[{"op":"set_dialogue","__proto__":{}}]}',batch(),batch(...Array(513).fill(title)),
    batch(title,{op:'run',command:'example'}),batch({...title,apiKey:'not allowed'}),batch({...title,key:'toString'}),
    batch({op:'remove',path:['id']}),batch({op:'remove',path:['quest','rules',-1]}),
    batch({op:'replace',path:['quest','rules',0],value:{on:'start',do:[{unknown:'title'}]}}),
    batch({op:'add_scene',id:'bad',steps:[{kind:'jump',to:'missing'}]}),
    batch({op:'add_panel',panel:{label:'title',action:'missing'}}),
    batch({op:'add_rule',rule:{on:'start',do:[{scene:'missing'}]}}),
    batch({op:'add_actor',id:'x',role:{references:'invalid'}}),batch({...title,en:'x'.repeat(1048576)})
  ])assert.throws(()=>assistant.preview(base,raw));
  assert.deepEqual(base,model.sample());
});
test('MCP cannot read without opt-in, apply automatically or overwrite a stale revision',async()=>{
  const session=createSession('http://127.0.0.1',async()=>({ok:true}));
  const {call,sync}=session;
  await assert.rejects(call('get_project'));
  const {revision}=sync({client:'test',project:model.sample()});
  assert.throws(()=>sync({client:'other',project:model.sample()}));
  const args={revision,operations:[title]};
  assert.equal((await call('propose_changes',args)).changes,2);
  assert.deepEqual((await call('get_project')).project,model.sample());
  const {pending}=sync({client:'test',revision});
  assert.equal(pending.raw,batch(title));
  await assert.rejects(call('export_mod',{revision}));
  sync({client:'test',decision:{id:pending.id,applied:true},project:assistant.preview(model.sample(),pending.raw).next});
  assert.equal((await call('get_project')).status,'approved');
  await assert.rejects(call('propose_changes',args));
  sync({client:'test',stop:true});
  await assert.rejects(call('get_project'));
});
test('API transport: local Chat Completions, model discovery, redirect and origin protection',async t=>{
  for(const url of ['file:///x','http://example.org','https://user:pw@example.org','https://example.org/v1?key=1'])
    assert.throws(()=>provider.endpoint(url));
  assert.equal(provider.endpoint('https://example.org/v1/'),'https://example.org/v1/chat/completions');
  const app=await start();
  const upstream=http.createServer(async(req,res)=>{
    if(req.url==='/r/chat/completions'){res.writeHead(307,{Location:'/v1/chat/completions'});res.end();return}
    assert.equal(req.headers.authorization,'Bearer TEST-ONLY');
    if(req.url==='/v1/models'){res.end(JSON.stringify({data:[{id:'local'}]}));return}
    assert.equal(req.url,'/v1/chat/completions');
    let body='';for await(const ch of req)body+=ch;
    assert.equal(body.includes('TEST-ONLY'),false);
    assert.equal(JSON.parse(body).model,'local');
    res.end(JSON.stringify({choices:[{message:{content:batch(title)}}]}));
  });
  t.after(()=>{upstream.close();app.server.close()});
  await new Promise(resolve=>upstream.listen(0,'127.0.0.1',resolve));
  const host='http://127.0.0.1:'+upstream.address().port;
  const data={url:host+'/v1',model:'local',key:'TEST-ONLY',messages:assistant.messages(model.sample(),'edit','edit')};
  const post=(url,origin)=>fetch(app.origin+url,{method:'POST',body:JSON.stringify(data),
    headers:{origin,'X-Quest-Editor':'1','Content-Type':'application/json'}});
  assert.equal((await post('/generate','https://example.org')).status,403);
  assert.equal((await fetch(app.origin+'/bridge.cjs')).status,404);
  assert.equal((await fetch(app.origin+'/../packcheck.exe')).status,404);
  assert.deepEqual(await (await post('/models',app.origin)).json(),{names:['local']});
  assert.deepEqual(await (await post('/generate',app.origin)).json(),{raw:batch(title)});
  await assert.rejects(provider.generate({...data,url:host+'/r'}));
});
