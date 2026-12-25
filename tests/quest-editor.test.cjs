const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const model=require('../tools/quest-editor/model.js');
const actions=require('../tools/quest-editor/actions.js');
test('parallel lanes follow role renames, validate capacity, join and release',()=>{
  const p=model.load(JSON.stringify(require('../tools/quest-editor/rally.quest.json')));
  const steps=p.scenes.rally;
  p.quest.roles.scout={identity:'west'};
  actions.bindRole(p,steps[0],'scout');
  assert.equal(steps[5].lanes[1].other,'role:scout');
  assert.equal(steps[4].lanes[0].actor,'role:scout');
  assert.deepEqual(model.check(model.load(model.serialize(p))),[]);
  const nodes=actions.compile(p).files['scenes/scene_rally.json'].nodes;
  const [travel,stage]=nodes.filter(n=>n.action.type==='parallel').map(n=>n.action.data.lanes);
  assert.deepEqual(travel.map(l=>l.actor_slot),['npc0','npc2']);
  assert.equal(stage[1].target_slot,'npc0');
  assert.equal(nodes.filter(n=>n.action.type==='release_actor').length,2);
  const lanes=steps[4].lanes;
  lanes.push({actor:'Skyrim.esm:000123',cue:'travel',target:'player'});
  assert.ok(model.check(p).some(s=>s.includes('Two travel slots')));
  lanes.pop();lanes[1].actor='temp:west';
  assert.ok(model.check(p).some(s=>s.includes('Duplicate parallel actor')));
});
test('stage, location, offsets and inventory use bounded, typed commands',()=>{
  const p=model.load(JSON.stringify(require('../tools/quest-editor/payday.quest.json')));
  const steps=p.scenes.pay;
  steps.push({kind:'cell',actor:'player',cell:'Skyrim.esm:001234',hours:1});
  steps.push({kind:'sit',actor:'temp:guard',target:'nearby:seat'});
  assert.deepEqual(model.check(p),[]);
  const nodes=actions.compile(p).files['scenes/scene_pay.json'].nodes;
  assert.equal(nodes.filter(n=>n.action.type==='inventory').length,2);
  assert.ok(nodes.some(n=>n.action.data.predicate==='cell:player:Skyrim.esm:001234'));
  steps[2].actor='player';steps[1].x=601;steps[6].count=-1;
  assert.ok(model.check(p).length>=3);
});
test('flow templates inline a guarded subscene, reject recursion and broken jumps',()=>{
  const p=model.load(JSON.stringify(require('../tools/quest-editor/crossroads.quest.json')));
  assert.deepEqual(model.check(p),[]);
  const g=actions.compile(p).files['scenes/scene_route.json'];
  assert.equal(g.nodes.filter(n=>n.action.type==='quest_signal').length,3);
  assert.equal(g.nodes.filter(n=>n.action.type==='dialogue_line').length,2);
  for(const n of g.nodes)for(const link of [n.next,n.action.data.if_true,n.action.data.if_false])if(link)assert.ok(g.nodes.some(x=>x.id===link));
  p.scenes.describe.push({kind:'call',scene:'route'});assert.ok(model.check(p).length);
  p.scenes.describe.pop();p.scenes.route[3].to='missing';assert.ok(model.check(p).length);
});
test('training combat only accepts distinct temporary attackers and routes all early exits',()=>{
  const p=model.load(JSON.stringify(require('../tools/quest-editor/drill.quest.json')));
  const b=p.scenes.practice[3];
  assert.deepEqual(model.check(model.load(model.serialize(p))),[]);
  const graph=actions.compile(p).files['scenes/scene_practice.json'];
  const data=graph.nodes.find(n=>n.action.type==='encounter').action.data;
  assert.deepEqual(data.attackers,['npc1','npc2']);
  assert.equal(data.defender,'npc0');
  assert.equal(graph.nodes.filter(n=>n.action.data.predicate?.startsWith('battle:')).length,5);
  for(const v of ['player','temp:a','temp:guard','temp:missing']){
    b.actors[1]=v;assert.ok(model.check(p).length);
  }
  b.actors[1]='temp:b';b.hits=b.health=0;assert.ok(model.check(p).length);
});
const meeting=()=>model.load(fs.readFileSync('tools/quest-editor/meeting.quest.json','utf8'));
const resident=()=>model.load(fs.readFileSync('tools/quest-editor/resident.quest.json','utf8'));
test('persistent actors have one definition, one placement and bind-only later scenes',()=>{
  const p=resident();
  assert.deepEqual(model.load(model.serialize(p)),p);
  assert.deepEqual(model.check(p),[]);
  const {manifest,files}=actions.compile(p);
  const defs=files[manifest.resources[0]].definitions;
  assert.deepEqual(defs.map(d=>[d.id,d.lifetime]),[['demo.resident:keeper','persistent']]);
  const bindings=manifest.graphs.flatMap(k=>files[k].nodes.filter(n=>n.action.type==='quest_npc').map(n=>n.action.data));
  assert.deepEqual(bindings.map(b=>[b.id,b.target]),[['keeper','player']]);
  assert.deepEqual(manifest.quest.roles.watchman,{identity:'keeper',npc:'keeper'});
  const seq=files[manifest.graphs[1]].nodes.map(n=>n.action);
  assert.equal(seq[0].data.reference,'role:watchman');
  assert.equal(seq.find(a=>a.type==='move_within_cell').data.actor_slot,seq[0].data.slot);
  assert.equal(actions.create('travel',p).actor,'role:watchman');
  for(const mutate of [
    p=>p.scenes.intro.reverse(),
    p=>p.scenes.conversation.push(p.scenes.intro[0]),
    p=>p.scenes.conversation[0].actor='npc:other',
    p=>p.quest.rules.at(-1).do[0].dismissNpc='another.pack:keeper',
    p=>p.scenes.conversation.push({kind:'move',actor:'player',target:'nearby:seat'}),
    p=>p.scenes.conversation.push({kind:'face',actor:'npc:keeper',other:'role:watchman'}),
    p=>p.scenes.conversation.push({kind:'sexlab',actors:['npc:keeper','role:watchman'],hours:1}),
    p=>delete p.quest.roles.watchman
  ]){
    const copy=resident();mutate(copy);assert.throws(()=>model.zip(copy));
  }
});
test('both lifetimes share Move NPC and binding restores original nearby selectors on detach',()=>{
  const p=resident(),s=p.scenes.intro[0];
  actions.bindRole(p,s,'');
  assert.equal(p.scenes.conversation[0].actor,'npc:keeper');
  assert.equal(actions.create('move',p).actor,'npc:keeper');
  assert.deepEqual(model.check(p),[]);
  const direct=actions.compile(p);
  assert.equal(direct.files[direct.manifest.graphs[1]].nodes[0].action.type,'quest_npc');
  p.quest.roles.guard={filter:'follower',references:['Skyrim.esm:10'],radius:350};
  actions.bindRole(p,s,'guard');
  assert.deepEqual(actions.compile(p).manifest.quest.roles.guard,{npc:'keeper',radius:350});
  assert.equal(p.scenes.conversation[1].actor,'role:guard');
  assert.equal(p.quest.roles.guard.filter,'follower');
  const m=meeting(),steps=m.scenes.visit;
  steps.splice(2,0,actions.create('move',m,steps.slice(0,2)));
  assert.equal(steps[2].actor,'role:traveler');
  assert.deepEqual(model.check(m),[]);
  const {manifest,files}=actions.compile(m);
  assert.equal(files[manifest.resources[0]].definitions[0].id,m.id+':'+manifest.quest.roles.traveler.npc);
  assert.equal(files[manifest.graphs[0]].nodes.find(n=>n.action.type==='move_within_cell').action.data.actor_slot,'npc1');
  assert.throws(()=>actions.bindRole(m,m.scenes.optional[0],'traveler'));
  m.scenes.optional.push({kind:'move',actor:'role:traveler',target:'player'});
  assert.throws(()=>model.zip(m));
});
test('editor keeps pack identities, declared types and localized text in an MO2 ZIP',()=>{
  const p=model.load(fs.readFileSync('stories/demo.beacon/manifest.json','utf8'));
  assert.deepEqual(model.check(p),[]);
  const zip=Buffer.from(model.zip(p));
  const start=30+zip.readUInt16LE(26);
  assert.equal(zip.subarray(30,start).toString(),'SKSE/Plugins/NTRFrameworkPacks/demo.beacon/manifest.json');
  const data=zip.subarray(start,start+zip.readUInt32LE(18));
  const out=model.load(data.toString());
  assert.equal(out.quest.variables.trust.type,'float');
  assert.equal(out.texts['zh-CN'].title,'北塔的两盏灯');
  assert.deepEqual(out.quest.rules,p.quest.rules);
});
test('editor refuses unsafe paths, broken links and partial exports',()=>{
  const p=model.sample();
  assert.deepEqual(model.check(p),[]);
  p.id='../../../escape';
  assert.throws(()=>model.zip(p));
  p.id='demo.sample';
  p.quest.rules.splice(1,1);
  assert.ok(model.check(p).includes('→ action.light'));
  p.graphs=['external.json'];
  assert.throws(()=>model.load(JSON.stringify(p)));
});
test('project round-trip exports only runtime JSON, including scene NPCs and result handlers',()=>{
  const p=meeting(),before=structuredClone(p);
  assert.deepEqual(model.load(model.serialize(p)),p);
  const zip=Buffer.from(model.zip(p)),entries={};
  let pos=0;
  while(zip.readUInt32LE(pos)===0x04034b50){
    const start=pos+30+zip.readUInt16LE(pos+26),end=start+zip.readUInt32LE(pos+18);
    const path=zip.subarray(pos+30,start).toString();
    const root='SKSE/Plugins/NTRFrameworkPacks/demo.meeting/';
    assert.ok(path.startsWith(root));
    entries[path.slice(root.length)]=JSON.parse(zip.subarray(start,end));
    pos=end;
  }
  assert.equal(zip.readUInt32LE(pos),0x02014b50);
  assert.equal(zip.readUInt16LE(zip.length-12),4);
  const manifest=entries['manifest.json'];
  assert.equal(manifest.scenes,undefined);
  assert.deepEqual(Object.keys(entries),['manifest.json',...manifest.graphs,...manifest.resources]);
  assert.deepEqual(manifest.quest.rules,p.quest.rules);
  assert.equal(entries['scenes/actors.json'].definitions[0].template.formId,0x1750c);
  const seq=id=>entries[`scenes/scene_${id}.json`].nodes.map(n=>n.action);
  const visit=seq('visit'),optional=seq('optional');
  const player=visit.findLast(a=>a.type==='bind_ref'&&a.data.reference==='player').data.slot;
  assert.deepEqual(visit.filter(a=>a.type==='wait_until').map(a=>a.data.predicate),['location:player:LOC_INN',`near:npc1:${player}:200:120`]);
  assert.equal(visit.find(a=>a.type==='wait_operation').data.status,'completed');
  assert.ok(optional.findIndex(a=>a.type==='message_box')<optional.findIndex(a=>a.type==='request_sex_lab_scene'));
  assert.deepEqual(optional.find(a=>a.type==='request_sex_lab_scene').data.actor_slots,['player','npc0']);
  assert.deepEqual(optional.filter(a=>a.type==='wait_operation').map(a=>a.data.status),['running','ended']);
  assert.equal(manifest.texts['zh-CN'].editor_skip,'跳过');
  assert.equal(manifest.texts['en-US'].editor_skip,'Skip');
  assert.deepEqual(p,before);
});
test('actions reject broken links, unsafe movement, invalid references and duplicate participants',()=>{
  for(const mutate of [
    p=>p.scenes.visit.reverse(),
    p=>p.scenes.visit[2].actor='player',
    p=>p.scenes.visit[2].maxZ=121,
    p=>p.scenes.visit[2].target='../../outside:2',
    p=>p.scenes.visit[2].actor='role:missing',
    p=>p.scenes.visit.push({kind:'move',actor:'Skyrim.esm:A',target:'player'}),
    p=>p.scenes.optional[1].actors=['player','Skyrim.esm:000014'],
    p=>p.scenes.optional[1].actors=['Skyrim.esm:00AA','skyrim.esm:0xaa'],
    p=>p.scenes.optional[1].actors=[],
    p=>p.scenes.optional[1].actors=Array(6).fill('player'),
    p=>p.quest.rules[1].on='scene.visit.skipped',
    p=>p.quest.rules[0].do[0].scene='missing',
    p=>p.scenes['../x']=p.scenes.visit
  ]){
    const p=meeting();mutate(p);assert.throws(()=>model.zip(p),String(mutate));
  }
});
test('all action templates generate ordered graph nodes and preserve author text overrides',()=>{
  const p=model.sample();
  p.texts['zh-CN'].editor_failed='original';
  p.quest.roles.actor={filter:'follower'};
  const steps=[];
  p.scenes={path:steps};
  p.quest.rules[1].do.push({scene:'path'});
  p.scenes.child=[{kind:'delay',hours:0.01}];
  for(const kind of Object.keys(actions.types)){
    const step=actions.create(kind,p,steps);
    if('to' in step)step.to=kind==='jump'?'point1':'exit';
    if(kind==='choice')Object.assign(step,{yes:'light',no:'end'});
    if(kind==='cell')step.cell='Skyrim.esm:001234';
    if(kind==='mark')continue;
    steps.push(step);
    if(kind==='jump')steps.push(actions.create('mark',p,steps));
  }
  steps.push({kind:'mark',label:'exit'});
  assert.deepEqual(model.check(p),[]);
  const {manifest,files}=actions.compile(p);
  assert.equal(manifest.texts['zh-CN'].editor_failed,'original');
  assert.ok(manifest.texts['en-US'].editor_failed_);
  const graph=files[manifest.graphs[0]];
  const ids=new Set(graph.nodes.map(n=>n.id));
  assert.equal(ids.size,graph.nodes.length);
  for(const n of graph.nodes){
    const d=n.action.data;
    for(const link of [n.next,n.on_error,d.if_true,d.if_false])if(link)assert.ok(ids.has(link));
  }
  assert.deepEqual(graph.nodes.filter(n=>n.action.type==='stage').map(n=>n.action.data.cue),['face','look','hold','sit']);
  assert.ok(graph.nodes.some(n=>n.action.type==='branch'&&n.action.data.predicate.startsWith('stat:')));
  assert.equal(graph.nodes.filter(n=>n.action.data.reference==='role:actor').length,1);
  assert.ok(graph.nodes.some(n=>n.action.type==='move_within_cell'));
});
