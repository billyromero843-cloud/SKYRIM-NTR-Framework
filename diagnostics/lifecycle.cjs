'use strict';
// Stream chronological JSONL. Never load, modify, or simulate a Skyrim save.
function launch(){
  const health=require('./health.cjs').health();
  const saves=new Map(), settled=new Set(), generated=new Set();
  let saving, loading;
  const stats={saves:0,loads:0,matched:0,unmatched:0,mismatches:0,generated:0,
    appointments:0,met:0,cancelled:0,completed:0,duplicateSettlements:0,gaps:0};
  stats.initialLoads=0;
  function record(row){
    const {topic,message,dropped}=row;
    health.record(row);
    if(dropped>0 || topic==='reader' || topic==='sim.limit')stats.gaps++;
    if(topic==='session' || topic==='startup'){
      settled.clear();generated.clear();saving=loading=undefined;
    }
    const id=/\bsnapshot=(\d+)/.exec(message)?.[1];
    if(topic==='save.begin') saving=undefined;
    if(topic==='story.save')saving=message;
    if(topic==='story.load')loading=message;
    if(topic==='save.commit'){
      stats.saves++;
      if(id && id!=='0' && saving){
        saves.set(id,{saving,generated:[...generated],settled:[...settled]});
        if(saves.size>256)saves.delete(saves.keys().next().value);
      }
      saving=undefined;
    }
    if(topic==='load'){
      stats.loads++;
      settled.clear();generated.clear();
      const saved=saves.get(id);
      if(!saved && stats.loads===1 && !stats.saves)stats.initialLoads++;
      else if(!saved || !loading)stats.unmatched++;
      else if(saved.saving===loading){
        stats.matched++;
        for(const k of saved.generated)generated.add(k);
        for(const k of saved.settled)settled.add(k);
      }else stats.mismatches++;
      loading=undefined;
    }
    if(topic!=='sim.decision')return;
    const number=/\bevent=(\d+)/.exec(message)?.[1];
    const actor=/\bactor=(.*?) (?=script=|scheduled=|cell=|met=|source=|$)/.exec(message+' ')?.[1];
    if(!number||!actor)return;
    const event=`${number}:${actor}`;
    if(/^clock=.*\bevent=\d+ actor=.* (script|scheduled)=/.test(message)){
      stats.generated++;generated.add(event);
      if(generated.size>2048){generated.delete(generated.values().next().value);stats.gaps++;}
      if(message.includes('scheduled=true'))stats.appointments++;
    }
    if(message.startsWith('appointment ') && message.includes('met=true')){
      stats.met++;
    }
    if(message.startsWith('appointment ') && message.includes('met=false')){
      stats.cancelled++;
      generated.delete(event);
    }
    if(message.startsWith('settled ')){
      if(settled.has(event))stats.duplicateSettlements++;
      else if(generated.has(event))stats.completed++;
      generated.delete(event);
      settled.add(event);
      if(settled.size>2048)settled.delete(settled.values().next().value);
    }
  }
  function summary(){
    const status=stats.mismatches || stats.duplicateSettlements?'FAIL':
      stats.gaps || stats.unmatched || !stats.matched || !stats.completed?'PARTIAL':'PASS';
    return {status,...stats,health:health.summary()};
  }
  return {record,summary};
}
function lifecycle(onFinish=()=>{}){
  let current=launch(),seen=false,boot=0;
  const summary=()=>({boot,...current.summary()});
  function record(row){
    if(row.topic==='startup'){
      if(seen)onFinish(summary());
      current=launch();boot++;
    }
    seen=true;
    current.record(row);
  }
  return {record,summary};
}
module.exports={lifecycle};
if(require.main===module){
  (async()=>{
    const audit=lifecycle();
    const files=process.argv.slice(2);
    if(!files.length)throw Error('Supply chronological JSONL files');
    for(const file of files){
      const input=require('node:fs').createReadStream(file);
      for await(const line of require('node:readline').createInterface({input,crlfDelay:Infinity})){
        try{audit.record(JSON.parse(line));}catch{audit.record({topic:'reader',message:''});}
      }
    }
    console.log(JSON.stringify(audit.summary(),null,2));
  })().catch(e=>{console.error(e.message);process.exitCode=1;});
}
