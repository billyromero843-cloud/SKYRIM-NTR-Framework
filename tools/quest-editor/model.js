'use strict';
const QuestModel = (() => {
  const actions=typeof module==='undefined'?QuestActions:require('./actions.js');
  function sample() {
    return {
      id:'author.crossing',version:'1.0.0',schemaVersion:2,frameworkApi:'^0.5.0',defaultLocale:'zh-CN',
      title:{owner:'author.crossing',key:'title'},
      texts:{
        'zh-CN':{title:'渡口的暗号',target:'点亮渡口的三盏灯',light:'点亮一盏灯',lit:'灯火',end:'雾里传来船桨划水的声音。'},
        'en-US':{title:'The Signal',target:'Light three lanterns at the crossing',light:'Light a lantern',lit:'Lanterns',end:'You hear oars in the mist.'}
      },
      quest:{
        variables:{lights:{initial:0,min:0,max:3}},roles:{},objectives:{cross:'target'},
        panels:[{label:'lit',value:'lights',max:3},{label:'light',action:'light',visible:'lights < 3'}],
        rules:[
          {on:'start',do:[{objective:{id:'cross',status:'active'}}]},
          {on:'action.light',if:'lights < 3',do:[{set:{target:'lights',value:'lights + 1'}}]},
          {on:'change.lights',if:'lights == 3',do:[{objective:{id:'cross',status:'done'}},{log:'end'},{notify:'end'}]}
        ]
      }
    };
  }
  function load(raw) {
    if(new TextEncoder().encode(raw).length>1048576)throw Error('1 MiB');
    const p=JSON.parse(raw, function(key,v,source){
      if(['__proto__','constructor','prototype'].includes(key))throw Error(key);
      if(typeof v==='number' && (!Number.isFinite(v) || (Number.isInteger(v)&&!Number.isSafeInteger(v))))throw Error('Unsafe number');
      if(key==='initial'&&typeof v==='number'&&Number.isInteger(v)&&/[.eE]/.test(source?.source||'')&&!this.type)this.type='float';
      return v;
    });
    if(!p?.quest || typeof p.quest!=='object' || Array.isArray(p.quest) || p.schemaVersion!==2 || !p.texts?.[p.defaultLocale] ||
        ['chapters','graphs','definitions','resources','hooks','triggers','locales'].some(k=>Object.keys(p[k]||{}).length))
      throw Error('请导入项目 JSON 或独立任务清单 / Import a project JSON or standalone manifest');
    if(p.scenes!==undefined&&(!p.scenes||typeof p.scenes!=='object'||Array.isArray(p.scenes)||
       Object.values(p.scenes).some(steps=>!Array.isArray(steps)||steps.some(s=>!s||!Object.hasOwn(actions.types,s.kind)||
         (s.kind==='parallel'&&(!Array.isArray(s.lanes)||s.lanes.length>5||s.lanes.some(l=>typeof l?.actor!=='string'||typeof l.cue!=='string')))||
         (['sexlab','battle'].includes(s.kind)&&!Array.isArray(s.actors))))))throw Error('scenes');
    for(const k of ['roles','objectives','variables']){
      p.quest[k]??={};
      if(Array.isArray(p.quest[k])||typeof p.quest[k]!=='object')throw Error(k);
    }
    for(const k of ['panels','rules'])p.quest[k]??=[];
    if(!Array.isArray(p.quest.rules)||!Array.isArray(p.quest.panels)||
       p.quest.rules.some(r=>typeof r?.on!=='string'||!Array.isArray(r.do)||r.do.some(e=>!e||Object.keys(e).length!==1||!['scene','dismissNpc','set','log','notify','objective','place','remove','emit','send','fork','join','cancel'].includes(Object.keys(e)[0]))))throw Error('quest.rules');
    for(const v of Object.values(p.quest.variables)){
      if(!['string','boolean','number'].includes(typeof v?.initial))throw Error('initial');
    }
    return p;
  }
  const kind=v=>v.type||({boolean:'bool',string:'string',number:Number.isInteger(v.initial)?'int':'float'})[typeof v.initial];
  function check(p) {
    const q=p.quest, errors=[], tags=new Set(q.rules.map(r=>r.on)), texts=p.texts[p.defaultLocale];
    const text=k=>{if(!Object.hasOwn(texts,k))errors.push('texts.'+k)};
    const link=k=>{if(!tags.has(k))errors.push('→ '+k)};
    if(!/^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$/.test(p.id)||p.id.length>80||p.id.split('.')[0]==='core')errors.push('id');
    if(!/^\d+\.\d+\.\d+$/.test(p.version))errors.push('version');
    if(p.frameworkApi!=='^0.5.0')errors.push('frameworkApi');
    for(const [k,v] of Object.entries(q.variables)){
      if(kind(v)==='int'&&!Number.isSafeInteger(v.initial))errors.push(k+' int');
      if(v.min>v.initial||v.max<v.initial)errors.push(k+' initial');
    }
    if(p.title)text(p.title.key);
    for(const k of Object.values(q.objectives))text(k);
    for(const panel of q.panels){text(panel.label);if(panel.action)link('action.'+panel.action)}
    for(const r of q.rules){
      if(!r.on||!r.do.length)errors.push(r.on+' do');
      for(const e of r.do){
        if(e.notify||e.log)text(e.notify||e.log);
        if(e.place){text(e.place.body);text(e.place.title)}
        if(e.set&&!Object.hasOwn(q.variables,e.set.target.split('.').at(-1)))errors.push(e.set.target);
        if(e.objective&&!Object.hasOwn(q.objectives,e.objective.id))errors.push(e.objective.id);
        if(e.emit||e.join)link('signal.'+(e.emit||e.join.signal));
        for(const t of e.join?.tasks||[])link('task.'+t);
        if(e.fork||e.cancel)link('task.'+(e.cancel||e.fork.task));
      }
    }
    return [...new Set([...errors,...actions.check(p)])];
  }
  function serialize(p){
    const copy=structuredClone(p);
    if(!Object.keys(copy.scenes||{}).length)delete copy.scenes;
    for(const v of Object.values(copy.quest.variables))v.type=kind(v);
    return JSON.stringify(copy,null,2)+'\n';
  }
  // Stored UTF-8 entries with a separate local header and central record per file.
  function zip(p){
    const errors=check(p);if(errors.length)throw Error(errors.join(', '));
    const {manifest,files}=actions.compile(p), enc=new TextEncoder();
    const entries=Object.entries({'manifest.json':manifest,...files}).map(([name,obj])=>{
      const data=enc.encode(obj===manifest?serialize(obj):JSON.stringify(obj,null,2)+'\n');
      if(data.length>1048576)throw Error(`${name}: 1 MiB`);
      const path=enc.encode(`SKSE/Plugins/NTRFrameworkPacks/${p.id}/${name}`);
      let crc=-1;
      for(const b of data){crc^=b;for(let i=0;i<8;i++)crc=(crc>>>1)^((crc&1)?0xedb88320:0)}
      return {path,data,crc:~crc};
    });
    const central=entries.reduce((n,e)=>n+30+e.path.length+e.data.length,0);
    const end=entries.reduce((n,e)=>n+46+e.path.length,central);
    const bytes=new Uint8Array(end+22),view=new DataView(bytes.buffer);
    const u16=(i,v)=>view.setUint16(i,v,true),u32=(i,v)=>view.setUint32(i,v,true);
    let local=0,record=central;
    for(const {path,data,crc} of entries){
      u32(local,0x04034b50);u32(record,0x02014b50);u16(record+4,20);u32(record+42,local);
      for(const i of [local+4,record+6]){
        u16(i,20);u16(i+2,0x800);u16(i+8,0x21);u32(i+10,crc);
        u32(i+14,data.length);u32(i+18,data.length);u16(i+22,path.length);
      }
      bytes.set(path,local+30);bytes.set(data,local+30+path.length);bytes.set(path,record+46);
      local+=30+path.length+data.length;record+=46+path.length;
    }
    u32(end,0x06054b50);u16(end+8,entries.length);u16(end+10,entries.length);
    u32(end+12,end-central);u32(end+16,central);
    return bytes;
  }
  return {sample,load,kind,serialize,check,zip};
})();
if(typeof module!=='undefined')module.exports=QuestModel;
