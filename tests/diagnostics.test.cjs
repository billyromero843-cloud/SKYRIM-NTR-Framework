const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const {tail,report}=require('../diagnostics/watch.cjs');
test('cancelled appointments cannot supply natural completion evidence',()=>{
  const a=require('../diagnostics/lifecycle.cjs').lifecycle();
  for(const message of ['clock=1 event=1 actor=A scheduled=true','appointment event=1 actor=A cell=1 met=false','settled event=1 actor=A source=x']){
    a.record({topic:'sim.decision',message});
  }
  assert.equal(a.summary().cancelled,1);
  assert.equal(a.summary().completed,0);
});
test('lifecycle resumes the exact branch; initial legacy load and separate launches',()=>{
  const old=[],a=require('../diagnostics/lifecycle.cjs').lifecycle(s=>old.push(s));
  const log=(topic,message,ts)=>a.record({topic,message,ts});
  log('startup','one');
  log('load','snapshot=0');
  log('sim.decision','clock=1 event=1 actor=A B scheduled=true');
  log('story.save','history=3 pending=1');
  log('save.commit','snapshot=45 settings=10 probe=0 scenes=100');
  log('session','reset');
  log('story.load','history=3 pending=1');
  log('load','snapshot=45');
  log('sim.decision','settled event=1 actor=C');
  assert.equal(a.summary().status,'PARTIAL');
  log('sim.decision','settled event=1 actor=A B source=test');
  log('travel.end','result=completed elapsed_ms=123 retries=2');
  log('resource.defer','ref=FF1',100);
  log('resource.delete','ref=FF1',230);
  assert.equal(a.summary().status,'PASS');
  log('startup','two');
  assert.equal(old[0].health.worstCleanupMs,130);
  assert.equal(old[0].health.retryRate,1);
  assert.equal(old[0].health.lastBytes,110);
  assert.equal(a.summary().status,'PARTIAL');
  assert.equal(a.summary().matched,0);
});
test('lifecycle requires real load and natural settlement, isolates repeated loads',()=>{
  const a=require('../diagnostics/lifecycle.cjs').lifecycle();
  const send=(topic,message)=>a.record({topic,message});
  const snapshot='snapshot=900719925474099301';
  send('story.save','events=1');
  send('save.commit',snapshot);
  send('verify.result','run=1 PASS');
  assert.equal(a.summary().status,'PARTIAL');
  for(let i=0;i<2;i++){
    send('session','reset');
    send('story.load','events=1');
    send('load',snapshot);
    send('sim.decision','clock=2.00 event=2 actor=start scheduled=true');
    send('sim.decision','appointment event=2 actor=start met=true');
    send('sim.decision','settled event=2 actor=start');
  }
  assert.equal(a.summary().status,'PASS');
  assert.equal(a.summary().completed,2);
  send('sim.decision','settled event=2 actor=start');
  send('story.load','events=2');
  send('load',snapshot);
  assert.equal(a.summary().duplicateSettlements,1);
  assert.equal(a.summary().mismatches,1);
  assert.equal(a.summary().status,'FAIL');
});
test('reports separate reused run ids and quality warnings by startup',t=>{
  const dir=temp(t),r=report(dir,()=>{});
  const send=(topic,message)=>r.journal(JSON.stringify({topic,message}));
  for(const version of ['old','new']){
    send('startup',version);
    send('verify.begin','run=1 '+version);
    send('verify.quality','run=1 slow_leg');
    send('verify.result','run=1 PASS warnings=1');
  }
  const text=fs.readFileSync(path.join(dir,'verification-2-2.txt'),'utf8');
  assert.match(text,/new[\s\S]*slow_leg[\s\S]*PASS/);
  assert.doesNotMatch(text,/old/);
  send('startup','third');
  r.summary();
  assert.doesNotMatch(fs.readFileSync(path.join(dir,'summary.txt'),'utf8'),/PASS/);
});
function temp(t){
  fs.mkdirSync(path.join(__dirname,'../target'),{recursive:true});
  const dir=fs.mkdtempSync(path.join(__dirname,'../target/monitor-test-'));
  t.after(()=>fs.rmSync(dir,{recursive:true,force:true}));
  return dir;
}
test('tail handles split UTF-8, old data and rotation',t=>{
  const p=path.join(temp(t),'log'), lines=[];
  fs.writeFileSync(p,'old\n');
  const read=tail(p,line=>lines.push(line));
  read();
  const b=Buffer.from('瑟拉娜\r\n');
  fs.appendFileSync(p,b.subarray(0,2));
  read();
  fs.appendFileSync(p,b.subarray(2));
  fs.renameSync(p,p+'.1');
  fs.writeFileSync(p,'next\n');
  read();read();
  assert.deepEqual(lines,['瑟拉娜','next']);
});
test('live report keeps 50 records before and 30 after an alarm',t=>{
  const dir=temp(t),alerts=[];
  const r=report(dir,m=>alerts.push(m));
  const p=path.join(dir,'input');
  const read=tail(p,r.journal);
  read();
  for(let i=0;i<100;i++)fs.appendFileSync(p,JSON.stringify({topic:'travel',level:i===55?1:2,message:String(i)})+'\n');
  read();
  r.papyrus('Error: unrelated');
  r.papyrus('Error: NTRTravelBridge');
  r.summary();
  assert.equal(alerts.length,2);
  const records=fs.readFileSync(path.join(dir,'context.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
  assert.equal(records[0].message,'5');
  assert.equal(records[80].message,'85');
  assert.match(fs.readFileSync(path.join(dir,'summary.txt'),'utf8'),/Records: 101/);
});
test('Papyrus links only frames in the same error to the bridge',t=>{
  const dir=temp(t),alerts=[],r=report(dir,x=>alerts.push(x));
  for(const line of ['[12/24/2026] error: missing GetBodyScale','stack:','[alias].AddActors()','  NTRSexLabBridge.StartOwned()','  NTRSexLabBridge.StartOwned()','[12/24/2026] error: unrelated','[12/24/2026] notice: next','  NTRTravelBridge.Start()']) r.papyrus(line);
  assert.equal(alerts.length,1);
  assert.match(alerts[0],/GetBodyScale[\s\S]*AddActors[\s\S]*StartOwned/);
  r.journal(JSON.stringify({topic:'test.result',message:'PASS'}));
  assert.match(fs.readFileSync(path.join(dir,'acceptance.txt'),'utf8'),/PASS/);
  for (const topic of ['verify.begin','verify.check','verify.result'])
    r.journal(JSON.stringify({topic,message:'run=17 PARTIAL'}));
  assert.equal(fs.readFileSync(path.join(dir,'acceptance.txt'),'utf8').split('run=17').length,4);
  r.summary();
  assert.match(fs.readFileSync(path.join(dir,'summary.txt'),'utf8'),/Verification: run=17 PARTIAL/);
  r.journal(JSON.stringify({topic:'verify.begin',message:'run=18'}));
  r.summary();
  assert.match(fs.readFileSync(path.join(dir,'summary.txt'),'utf8'),/Verification: INCOMPLETE run=18/);
});
test('monitor shows localized alert and clears stale fields',()=>{
  const dom={main:{},header:{},warning:{},travel:{},npc:{},stats:{}};
  let receive;
  const get=k=>dom[k];
  require('node:vm').runInNewContext(fs.readFileSync(path.join(__dirname,'../Magelight/NTRFramework/monitor.js'),'utf8'),{
    window:{magelight:{on:(key,f)=>{assert.equal(key,'ntrMonitor');receive=f;}}},
    document:{querySelector:get,getElementById:get}
  });
  receive(JSON.stringify({zh:true,level:3,warning:'travel.conflict: owner=NFF',npc:'<b>text</b>'}));
  assert.match(dom.warning.textContent,/AI 包不匹配/);
  assert.match(dom.npc.textContent,/<b>/);
  receive({level:0});
  assert.equal(dom.main.hidden,true);
  assert.equal(dom.warning.textContent,'');
});
