'use strict';
// One game launch. Never infer a leak solely from a missing delete receipt.
function health(){
  const live=new Set(),deferred=new Map();
  const stats={routes:0,failedRoutes:0,retried:0,routeMs:0,slowestMs:0,cleanupSamples:0,
    worstCleanupMs:0,peakPending:0,peakHistory:0,firstBytes:null,lastBytes:null,peakBytes:0};
  function record({topic,message,ts}){
    const fields=Object.fromEntries([...message.matchAll(/\b(\w+)=([^\s]+)/g)].map(m=>[m[1],m[2]]));
    const num=k=>Number(fields[k])||0;
    if(topic==='session'){live.clear();deferred.clear();}
    if(topic==='resource.spawn' && fields.ref)live.add(fields.ref);
    if(topic==='resource.defer' && fields.ref && Number.isFinite(ts) && !deferred.has(fields.ref))
      deferred.set(fields.ref,ts);
    if(topic==='resource.delete'){
      live.delete(fields.ref);
      if(deferred.has(fields.ref)&&Number.isFinite(ts)){
        stats.cleanupSamples++;
        stats.worstCleanupMs=Math.max(stats.worstCleanupMs,ts-deferred.get(fields.ref));
      }
      deferred.delete(fields.ref);
    }
    if(topic==='save.commit' && fields.scenes){
      stats.lastBytes=num('scenes')+num('probe')+num('settings');
      stats.firstBytes??=stats.lastBytes;
      stats.peakBytes=Math.max(stats.peakBytes,stats.lastBytes);
    }
    if(['sim.stats','story.save','story.load'].includes(topic)){
      stats.peakPending=Math.max(stats.peakPending,num('pending'));
      stats.peakHistory=Math.max(stats.peakHistory,num('history'));
    }
    if(topic==='travel.end' && fields.elapsed_ms){
      stats.routes++;
      stats.routeMs+=num('elapsed_ms');
      stats.slowestMs=Math.max(stats.slowestMs,num('elapsed_ms'));
      if(num('retries')>0)stats.retried++;
      if(fields.result!=='completed')stats.failedRoutes++;
    }
  }
  return {record,summary:()=>({...stats,unclosedSpawns:live.size,deferred:deferred.size,
    byteDelta:stats.lastBytes===null?null:stats.lastBytes-stats.firstBytes,
    retryRate:stats.routes?stats.retried/stats.routes:null,
    averageMs:stats.routes?Math.round(stats.routeMs/stats.routes):null})};
}
module.exports={health};
