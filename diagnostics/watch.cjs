'use strict';
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {StringDecoder} = require('node:string_decoder');

// Open briefly so rotation never depends on a reader releasing the file later.
function tail(file, receive, replay=false) {
  let key, pos=0, rest='', decoder=new StringDecoder();
  function read(name, previous=false) {
    let fd;
    try {
      fd=fs.openSync(name,'r');
      const stat=fs.fstatSync(fd,{bigint:true});
      const id=`${stat.dev}:${stat.ino}:${stat.birthtimeNs}`;
      const size=Number(stat.size);
      if(previous && key!==id) return;
      if(id!==key || size<pos) {
        if(key && id!==key && !previous) read(file+'.1',true);
        pos=!key && !replay ? size : 0;
        key=id; rest=''; decoder=new StringDecoder();
      }
      const buf=Buffer.allocUnsafe(65536);
      while(pos<size) {
        const n=fs.readSync(fd,buf,0,Math.min(buf.length,size-pos),pos);
        if(!n) break;
        pos+=n;
        const lines=(rest+decoder.write(buf.subarray(0,n))).split(/\r?\n/);
        rest=lines.pop().slice(-65536);
        for(const line of lines) if(line) receive(line);
      }
    } catch(e) {
      if(e.code==='ENOENT') key??='missing';
      else throw e;
    } finally { if(fd!==undefined) fs.closeSync(fd); }
  }
  return ()=>read(file);
}

function report(dir, notify=console.warn) {
  fs.mkdirSync(dir,{recursive:true});
  const runReport=require('./runs.cjs').runs(dir);
  const saveHealth=s=>fs.writeFileSync(path.join(dir,`health-${s.boot}.json`),JSON.stringify(s,null,2));
  const audit=require('./lifecycle.cjs').lifecycle(saveHealth);
  const counts=new Map(), history=[];
  let after=0, total=0, errors=0, lost=0, verification='';
  let stack=[], reported=false;
  const bridge=/NTR(Framework|TravelBridge|SexLabBridge)/i;
  const append=(file,data)=>fs.appendFileSync(path.join(dir,file),data+'\n');
  function record(r) {
    if(r.topic==='startup'){
      verification=''; history.length=0; after=0;
      stack=[]; reported=false;
    }
    runReport(r);
    audit.record(r);
    total++;
    const line=JSON.stringify(r);
    append('session.jsonl',line);
    counts.set(r.topic,(counts.get(r.topic)||0)+1);
    if(r.topic==='verify.begin') verification=`INCOMPLETE ${r.message}`;
    if(r.topic==='verify.result') verification=r.message;
    if(/^test\.(begin|simulation|result|reject)$|^npc\.outfit$|^verify\./.test(r.topic))
      append('acceptance.txt',`${new Date(Number.isSafeInteger(r.ts) && Math.abs(r.ts)<8.64e15?r.ts:Date.now()).toISOString()} [${r.topic}] ${r.message}`);
    if(r.dropped>0) lost+=r.dropped;
    if(r.level===1 || r.dropped>0) {
      errors++;
      const msg=`${new Date().toISOString()} [${r.topic}] ${r.message} dropped=${r.dropped||0}`;
      notify(msg);
      append('alerts.txt',msg);
      if(!after && history.length) append('context.jsonl',history.join('\n'));
      after=31;
    }
    if(after) { append('context.jsonl',line); after--; }
    history.push(line);
    if(history.length>50) history.shift();
  }
  return {
    journal(line) {
      let row;
      try { row=JSON.parse(line); } catch {}
      if(typeof row?.topic!=='string'||typeof row.message!=='string')
        row={level:1,topic:'reader',message:'Malformed JSONL record'};
      record(row);
    },
    papyrus(line) {
      if(/^\[\d+\/|^\s*(?:error|warning):/i.test(line)){
        stack=/\b(?:error|warning):/i.test(line)?[line]:[];
        reported=false;
      }else if(stack.length && stack.length<64) stack.push(line);
      if(!bridge.test(line)) return;
      if(stack.length && !reported){
        reported=true;
        record({ts:Date.now(),level:1,topic:'papyrus.stack',message:stack.join('\n')});
      }else if(!stack.length)
        record({ts:Date.now(),level:/error|failed|warning|cannot|stack|unbound/i.test(line)?1:2,topic:'papyrus.external',message:line});
    },
    summary() {
      saveHealth(audit.summary());
      fs.writeFileSync(path.join(dir,'lifecycle.json'),JSON.stringify(audit.summary(),null,2));
      fs.writeFileSync(path.join(dir,'summary.txt'),`Records: ${total}\nAlerts: ${errors}\nDropped: ${lost}\n`+
        (verification?`Verification: ${verification}\n`:'')+
        Array.from(counts,([k,v])=>`${k}: ${v}`).join('\n'));
    }
  };
}
module.exports={tail,report};
if(require.main===module) {
  const args=process.argv.slice(2);
  const game=args[0]||path.resolve(__dirname,'../../../../../SkyrimSE');
  const papyrus=args[1]||path.join(os.homedir(),'Documents/My Games/Skyrim Special Edition/Logs/Script/Papyrus.0.log');
  const out=path.join(__dirname,'reports',new Date().toISOString().replace(/[:.]/g,'-'));
  const log=path.join(game,'NTRFramework.jsonl');
  const r=report(out);
  console.log('Framework:',log,'\nPapyrus:',papyrus,'\nReport:',out,'\nCtrl+C to stop.');
  const sources=[tail(log,r.journal),tail(papyrus,r.papyrus)];
  let ticks=0;
  function run() {
    for(const read of sources) try {read();} catch(e) {console.error(e.message);}
    if(ticks++%4===0) r.summary();
  }
  run();
  setInterval(run,250);
  process.on('SIGINT',()=>{run();r.summary();process.exit(0);});
}
