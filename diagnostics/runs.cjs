'use strict';
const fs=require('node:fs');
const path=require('node:path');

// Run ids restart with the DLL. Use local ordinals for paths, never journal text.
function runs(dir) {
  let boot=0, number=0, current=null;
  const file=(name,text)=>fs.appendFileSync(path.join(dir,name),text+'\n');
  return row=>{
    const {topic,message}=row;
    if(topic==='startup') {
      current=null;
      boot++;
      file(`boot-${boot}.txt`,message);
    }
    if(row.level===1 || row.dropped>0)
      file(`boot-${boot}.txt`,`[${topic}] ${message}`);
    if(topic==='verify.begin'){
      current={id:/^run=(\d+)\b/.exec(message)?.[1],file:`verification-${boot}-${++number}.txt`};
    }
    if(!current)return;
    if(topic.startsWith('verify.') && current.id!==/^run=(\d+)\b/.exec(message)?.[1])return;
    if(/^(verify\.|travel\.(request|end|timeout|stall|detour|conflict)|resource\.|npc\.outfit|scene\.cancel|papyrus\.ack)/.test(topic)){
      file(current.file,`${row.ts??'-'} [${topic}] ${message}`);
    }
    if(topic==='verify.result')current=null;
  };
}
module.exports={runs};
