// Node 18+. Regenerate the distributable examples. Never overwrite an author's files.
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname,'samples');
function pack(name,title,build) {
  const id = `demo.${name}`, dir = path.join(root,id);
  fs.mkdirSync(dir,{recursive:true});
  const write = (file,obj) => fs.writeFileSync(path.join(dir,file+'.json'),JSON.stringify(obj,null,2)+'\n',{flag:'wx'});
  const strings = {title}, q = key => `${id}:${key}`, text = key => ({owner:id,key});
  const eligibility = {type:'eligibility',id:q('eligible'),sex:'female',anyOf:['current_follower','potential_follower','manual_registration']};
  const definitions = [eligibility], story={rules:{}};
  const manifest = {id,version:'1.0.0',schemaVersion:2,frameworkApi:'^0.3.0',defaultLocale:'zh-CN',
    title:text('title'),locales:{'zh-CN':'zh-CN.json'},definitions:['events.json'],graphs:[],story};
  function graph(key,entry,nodes) {
    manifest.graphs.push(key+'.json');
    write(key,{id:q(key),entry,nodes});
  }
  function action(key,label,body,rule={},mode='player',answers=null) {
    const ref = q(key), scene=key+'Scene';
    strings[key]=label;
    strings[scene]=body;
    const event={type:'scriptedEvent',id:ref,eligibility:eligibility.id,category:'social',importance:'minor',
      oncePerActor:true,when:mode,graph:q(scene),outcomes:{done:{}}};
    definitions.push(event);
    story.rules[ref]=mode==='player'?{action:key,...rule}:rule;
    const end = result => ({id:result,action:{type:'end',data:{result}}});
    if (!answers) {
      graph(scene,'show',[{id:'show',action:{type:'notify',data:{text:text(scene)}},next:'done'},end('done')]);
      return;
    }
    event.outcomes={yes:{},no:{},later:{retryHours:1}};
    const choices=['yes','no'].map((k,i)=>{strings[key+k]=answers[i];return {id:k,text:text(key+k)}});
    graph(scene,'ask',[
      {id:'ask',action:{type:'message_box',data:{title:text(key),body:text(scene),choices,timeout_hours:1}},next:'branch',on_error:'later'},
      {id:'branch',action:{type:'branch',data:{predicate:'choice:yes',if_true:'yes',if_false:'no'}}},
      ...['yes','no','later'].map(end)
    ]);
  }
  const state=(value,scope='actor')=>({key:q('stage'),value,scope});
  build({q,text,definitions,strings,eligibility,action,story,state,manifest});
  write('manifest',manifest);
  write('events',{schemaVersion:2,definitions});
  write('zh-CN',{meta:{locale:'zh-CN',schemaVersion:1},strings});
}
pack('hello','初次交谈',({action})=>{
  action('hello','打招呼','要一起去河边走走吗？',{},'subject_nearby',['好','改天吧']);
});
pack('fixed','简拉萨的委托',({eligibility,action})=>{
  eligibility.references=['Skyrim.esm:0E1BA9'];
  action('work','询问委托','简拉萨递给你一张沾着炭灰的地图。');
});
pack('mystery','旧桥的秘密',({action,q,story,state})=>{
  action('search','调查旧桥','你在桥下找到了失主的信。',{outcomes:{done:[state('found')]},
    onInterrupt:{cancelled:[state('missed')]},finishOnInterrupt:['cancelled']});
  action('retry','向守卫打听','守卫把那封信交给了你。',{requires:{state:state('missed')},outcomes:{done:[state('found')]}});
  action('choose','处置信件','你想把这封信交给谁？',{
    requires:{all:[{state:state('found')},{any:[{completed:q('search')},{completed:q('retry')}]}]},
    outcomes:{yes:[state('return')],no:[state('keep')]}},'player',['交还失主','自己留下']);
  for (const [k,title,body] of [['return','归还','失主记住了你的善意。'],['keep','保密','秘密留在你手中。']]){
    action(k,title,body,{requires:{state:state(k)},outcomes:{done:[state('end'),state(k,'global')]}});
  }
  story.progress=[q('choose')];
  story.endings=[q('return'),q('keep')];
  story.exports=[q('return'),q('stage')];
});
pack('news','桥头的传闻',({action,story})=>{
  story.optional=['demo.mystery'];
  action('news','询问镇上的传闻','有人专程来感谢你归还信件。',{
    requires:{all:[{completed:'demo.mystery:return'},{state:{key:'demo.mystery:stage',scope:'global',value:'return'}}]}});
});
pack('investigate','足迹调查',({action,q,state})=>{
  action('track','检查泥印','两行脚印通往城门。',{outcomes:{done:[state('tracks')]}});
  action('ask','追问脚印的来历','商队昨晚已经出城了。',{requires:{all:[{state:state('tracks')},{not:{completed:q('ask')}}]}});
});
pack('visit','旅人再访',({definitions,eligibility,story,q,strings,text})=>{
  Object.assign(strings,{guest:'旅人',arrival:'我带来了新的消息。',note:'旅人留下了一张地图。'});
  definitions.push({type:'rivalTemplate',id:q('guest'),name:text('guest'),actorBases:[{plugin:'Skyrim.esm',formId:165113}],
    match:{adult:true,sex:'male'},locations:['LOC_INN','LOC_WORK'],initiative:60,shareable:false},
    {type:'textPool',id:q('letters'),entries:[{id:'map',weight:1,text:text('note')}]});
  for(const key of ['first','again']){
    definitions.push({type:'eventPrototype',id:q(key),eligibility:eligibility.id,category:'social',importance:'significant',
      conditions:{absenceHours:3},weight:10,cooldownHours:12,initiator:'either',
      onOccurrence:{fact:q('met'),familiarityDelta:5},presentation:{type:'core:read_clue',when:'subject_nearby',textPool:q('letters'),onRead:q('read')}});
    story.rules[q(key)]={meeting:{appointmentHours:[1,2],crossCellHours:2,durationHours:3,greeting:'arrival',arrival:true,departure:true,reuseActor:false},
      ...(key==='first'?{requires:{not:{completed:q('first')}}}:{fromEvent:q('first'),requires:{completed:q('first')}})};
  }
  story.pools={[q('road')]:{events:[q('first'),q('again')],requires:{stage:1},factor:1,cooldownHours:6,limit:4}};
});
