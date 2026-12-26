'use strict';
const $=s=>document.querySelector(s);
let pack=QuestModel.sample(), tab='rules', selected=1, zh=true, dirty=false;
const stack=[], t=(cn,en)=>zh?cn:en;
const names={rules:['剧情流程','Rules'],scenes:['游戏动作','Game actions'],variables:['变量','Variables'],roles:['人物','Roles'],objectives:['任务目标','Objectives'],panels:['F8 面板','F8 panels'],texts:['双语文本','Texts'],meta:['包信息','Package'],source:['源码','Source']};
const effects={scene:'',dismissNpc:'',set:{target:'',value:'0'},objective:{id:'',status:'active'},log:'',notify:'',place:{id:'letter',title:'title',body:''},remove:'letter',fork:{task:'',hours:1},join:{tasks:[],signal:''},cancel:'',emit:'',send:''};
const labels={scene:'运行游戏动作',dismissNpc:'移除永久任务 NPC',set:'赋值',objective:'目标状态',log:'写入日志',notify:'通知',place:'放置字条',remove:'移除字条',fork:'启动任务',join:'等待汇合',cancel:'取消任务',emit:'发送信号',send:'外部 Mod'};
function el(tag,parent,text='',cls=''){
  const e=document.createElement(tag);e.textContent=text;e.className=cls;parent.append(e);return e;
}
function btn(parent,label,fn,cls=''){
  const b=el('button',parent,label,cls);b.onclick=()=>attempt(fn);return b;
}
function message(text,bad=false){$('#status').textContent=text;$('#status').className=bad?'bad':''}
function attempt(fn){try{fn()}catch(e){message(e.message,true)}}
function edit(fn,refresh=true){
  const old=structuredClone(pack);
  try{fn();stack.push(old);if(stack.length>60)stack.shift();dirty=true;render(refresh)}
  catch(e){pack=old;render();throw e}
}
function field(box,name,value,change,options=null){
  const l=el('label',box,name),f=el(options==='long'?'textarea':options?'select':'input',l);
  if(Array.isArray(options))for(const opt of options){
    const [key,label]=Array.isArray(opt)?opt:[opt,zh&&options===effectTypes?`${labels[opt]} · ${opt}`:opt];
    const o=el('option',f,label);o.value=key;
  }
  f.value=value??'';
  if(options==='long')f.rows=3;
  f.onchange=()=>attempt(()=>edit(()=>change(f.value),Array.isArray(options)||name.startsWith('ID')||name.startsWith('标识')));
  return f;
}
const effectTypes=Object.keys(effects);
function number(s){if(!s.trim()||!Number.isFinite(+s))throw Error('Invalid number');return +s}
function prop(box,obj,key,opts={}){
  field(box,opts.label||key,Array.isArray(obj[key])?obj[key].join(', '):obj[key],s=>{
    if(opts.optional&&!s){delete obj[key];return}
    obj[key]=opts.num?number(s):opts.list?s.split(',').map(x=>x.trim()).filter(Boolean):s;
  },opts.choices);
}
function group(){return tab==='scenes'?pack.scenes||{}:tab==='texts'?pack.texts[pack.defaultLocale]:pack.quest[tab]}
function pick(i){selected=i;render();$('aside').scrollTop=0}
function switchTab(k){tab=k;pick(0);$('article').scrollTop=0}
function keys(){return Object.keys(group())}
function keyName(s){
  if(!/^[a-zA-Z_][a-zA-Z_0-9]*$/.test(s)||s in group()||s==='prototype')throw Error('Invalid or duplicate ID');
  return s;
}
function add(){
  if(tab==='scenes'){newScene();return}
  const g=group();
  if(Array.isArray(g)){
    g.push(tab==='rules'?{on:'signal.newRule',do:[{log:'title'}]}:{label:'title'});
  }else{
    let n=1;while('key'+n in g)n++;
    const id='key'+n;
    if(tab==='texts'){for(const dict of Object.values(pack.texts))dict[id]=''}
    else g[id]=tab==='objectives'?'title':tab==='variables'?{initial:0}:{filter:'follower'};
  }
  selected=keys().length-1;
}
function move(g,i,d){if(i+d>=0&&i+d<g.length){[g[i],g[i+d]]=[g[i+d],g[i]];return i+d}return i}
function jump(k,i){
  tab=k;pick(i);document.querySelectorAll('.card')[i]?.scrollIntoView({block:'nearest'});
}
function newScene(rule,index){
  const scenes=pack.scenes??={};
  let n=1;while(Object.hasOwn(scenes,'scene'+n))n++;
  const id='scene'+n;
  scenes[id]=[];
  if(rule)rule.do[index??rule.do.length]={scene:id};
  tab='scenes';selected=Object.keys(scenes).indexOf(id);
  $('aside').scrollTop=$('article').scrollTop=0;
}
function referenceField(box,label,value,change,options,allowFixed=true){
  const fixed='@fixed',known=options.some(([k])=>k===value);
  const choices=[['',t('请选择…','Choose…')],...options];
  if(allowFixed)choices.push([fixed,t('指定引用 ID…','Placed reference…')]);
  const f=field(box,label,known||!value?value:fixed,s=>change(s===fixed?'Skyrim.esm:':s),choices);
  if(value&&!known){
    if(allowFixed&&!/^(role|temp|npc):/.test(value)){
      const input=field(box,t('放置引用（十六进制）','Placed reference (hex)'),value,v=>change(v.trim()));
      input.placeholder='Plugin.esp:00ABCD';
    }else el('small',box,t('人物不可用：','Unavailable actor: ')+value,'danger');
  }
  return f;
}
function expressionBuilder(box,s){
  const write=s.kind==='assign';
  const panel=el('details',box);
  el('summary',panel,write?t('选择变量与赋值方式','Choose variable and operation'):t('选择条件','Build a condition'));
  const entries=Object.entries(pack.quest.variables).map(([key,v])=>[key,QuestModel.kind(v),v.scope]);
  if(!write){
    entries.push(['world.combat','bool'],['world.interior','bool'],['player.gold','int'],['player.level','int'],['world.hour','int']);
    for(const k of Object.keys(pack.quest.roles))entries.push(['near.'+k,'bool']);
  }
  if(!entries.length){el('p',panel,t('先在变量页创建变量。','Create a variable first.'));return}
  function select(parent,label,items){
    const input=el('select',el('label',parent,label));
    for(const [value,name] of items)el('option',input,name).value=value;
    return input;
  }
  const key=select(panel,t('字段','Field'),entries.map(([k,type])=>[k,k+' · '+type]));
  const area=el('div',panel);
  if(write&&entries.some(([k])=>k===s.variable?.split('.').at(-1)))key.value=s.variable.split('.').at(-1);
  function setup(){
    area.replaceChildren();
    const [,type,scope]=entries.find(([k])=>key.value===k);
    const roles=Object.keys(pack.quest.roles).map(k=>[k,k]);
    const count=scope==='pair'?2:scope==='actor'?1:0;
    if(count&&!roles.length){el('p',area,t('先创建人物。','Create a role first.'));return}
    const prefix=Array.from({length:count},(_,i)=>select(area,t('人物 ','Role ')+(i+1),roles));
    const numeric=['int','float'].includes(type);
    const ops=write?[['=',t('设为','Set to')],...(numeric?[['+',t('增加','Increase')],['-',t('减少','Decrease')]]:[])]:
      ['==','!=',...(numeric?['>=','<=','>','<']:[])].map(v=>[v,v]);
    const op=select(area,t('操作','Operation'),ops);
    const val=type==='bool'?select(area,t('值','Value'),[['true',t('是','True')],['false',t('否','False')]]):el('input',el('label',area,t('值','Value')));
    if(numeric)val.value='1';
    btn(area,t('应用到这一步','Apply to step'),()=>edit(()=>{
      const path=[...prefix.map(x=>x.value),key.value].join('.');
      let value=val.value;
      if(type==='string')value=JSON.stringify(value);
      if(numeric){
        const n=number(value);
        if(type==='int'&&!Number.isSafeInteger(n))throw Error(t('需要整数','Integer required'));
        value=String(n);
      }
      if(write)s.variable=path;
      s.expression=op.value==='='?value:`${path} ${op.value} ${value}`;
    }));
  }
  key.onchange=setup;setup();
}
function actionBox(parent,steps,s,i){
  const box=el('div',parent,'','step'),bar=el('div',box,'','bar');
  box.id='step-'+i;
  el('h3',bar,`${i+1} · ${t(...QuestActions.types[s.kind])}`);
  for(const [label,d] of [['↑',-1],['↓',1]])btn(bar,label,()=>edit(()=>move(steps,i,d))).disabled=!steps[i+d];
  btn(bar,'×',()=>edit(()=>{
    if(s.role)QuestActions.bindRole(pack,s,'');
    steps.splice(i,1);
  }),'danger');
  const spawns=QuestActions.spawns(pack);
  const generated=spawns.filter(x=>x.kind==='spawn'?steps.slice(0,i).includes(x):!steps.slice(i).includes(x));
  const roles=Object.entries(pack.quest.roles).filter(([k,v])=>!v.identity&&!spawns.some(x=>x.role===k)).map(([k])=>['role:'+k,t('附近人物 · ','Nearby · ')+k]);
  const player=['player',t('玩家','Player')];
  const actor=(obj,k,label,allowPlayer=true,parent=box)=>{
    const npcs=generated.map(x=>[obj[k]===QuestActions.npcRef(x)?obj[k]:QuestActions.actorRef(x),
      x.role?`${x.role} · ${x.name}`:t('任务 NPC · ','Spawned NPC · ')+x.name]);
    const options=[...(allowPlayer?[player]:[]),...npcs,...roles];
    options.push(['@follower',t('＋ 新增附近随从角色','＋ Create nearby follower role')]);
    const attackers=(s.kind==='battle'&&obj===s.actors)||s.kind==='sit';
    const owned=['move','direct','position'].includes(s.kind)||s.kind==='parallel'&&!['travel','face','look'].includes(obj.cue);
    referenceField(parent,label,obj[k],v=>{
      if(v==='@follower'){
        let n=1;while('follower'+n in pack.quest.roles)n++;
        pack.quest.roles['follower'+n]={filter:'follower'};
        v='role:follower'+n;
      }
      obj[k]=v;
    },attackers?npcs.filter((_,j)=>generated[j].kind==='spawn'):owned?npcs:options,!owned&&!attackers);
  };
  if(s.kind==='spawn'||s.kind==='permanent'){
    const persistent=s.kind==='permanent';
    const available=Object.keys(pack.quest.roles).filter(k=>!spawns.some(x=>x!==s&&x.role===k));
    field(box,t('绑定人物','Bind role'),s.role||'',value=>{
      if(value==='@new'){
        let n=1;while('actor'+n in pack.quest.roles)n++;
        value='actor'+n;
        pack.quest.roles[value]={identity:value};
      }
      QuestActions.bindRole(pack,s,value);
    },[['',t('不绑定','Unbound')],...available,['@new',t('＋ 新建并绑定人物','＋ Create and bind role')]]);
    if(s.role){
      el('small',box,t('绑定后只使用此 NPC，暂停附近筛选。解除绑定后恢复原设置。','Uses this NPC exclusively. Unbind to restore the previous selector.'));
      if(available.includes(s.role))btn(box,t('查看人物 → ','View role → ')+s.role,()=>jump('roles',Object.keys(pack.quest.roles).indexOf(s.role)));
      else el('small',box,t('缺少人物或重复绑定：','Missing or duplicate role: ')+s.role,'danger');
    }
    field(box,persistent?t('标识 · 永久任务 NPC','ID · persistent NPC'):t('标识 · 临时人物','ID · temporary actor'),s.name,value=>{
      const scope=persistent?Object.values(pack.scenes).flat():steps;
      if(!QuestActions.ident(value)||scope.some(x=>x!==s&&x.kind===s.kind&&x.name===value))throw Error('Invalid or duplicate ID');
      const prefix=persistent?'npc:':'temp:';
      QuestActions.replaceActor(scope,prefix+s.name,prefix+value);
      if(persistent)for(const rule of pack.quest.rules)for(const e of rule.do)if(e.dismissNpc===s.name)e.dismissNpc=value;
      s.name=value;
    });
    prop(box,s,'base',{label:t('成年 NPC 基础 ID · 插件:十六进制','Adult NPC base · plugin:hex')});
    el('small',box,persistent?t('首次生成，后续场景按 ID 复用。发布后请保留此 ID。可在规则后果中移除。','Created once per save. Keep this ID stable. Use dismissNpc to remove.'):t('仅本场景有效，结束后回收。','Removed when this scene ends.'));
  }
  if('actor' in s)actor(s,'actor',s.kind==='battle'?t('防守方','Defender'):t('执行人物','Actor'),!['travel','face','look','move','release'].includes(s.kind));
  if(s.kind==='battle'){
    el('small',box,t('先生成 1–5 名临时攻击者。仅保护 NPC。达标并脱战后继续；其他结果走分支。','Spawn 1–5 temporary attackers first. Protection is NPC-only. Continue after disengagement; other outcomes branch.'));
    s.actors.forEach((v,j)=>{
      actor(s.actors,j,t('攻击方 ','Attacker ')+(j+1),false);
      if(s.actors.length>1)btn(box,t('移除攻击方 ','Remove attacker ')+(j+1),()=>edit(()=>s.actors.splice(j,1)));
    });
    if(s.actors.length<5)btn(box,t('＋ 攻击方','＋ Attacker'),()=>edit(()=>s.actors.push('')));
    prop(box,s,'hits',{num:true,label:t('防守方受击次数 ≥（0 关闭）','Defender hits received ≥ (0 off)')});
    prop(box,s,'health',{num:true,label:t('防守方生命 % ≤（0 关闭）','Defender HP % ≤ (0 off)')});
    for(const [k,label] of [['protect',t('临时保护 NPC','Protect NPCs')],['countBlocked',t('计入格挡','Count blocked hits')],['requireAll',t('需满足全部条件','Require all conditions')]])
      field(box,label,String(s[k]),v=>s[k]=v==='true',[['true',t('是','Yes')],['false',t('否','No')]]);
  }
  if(s.kind==='inventory'){
    prop(box,s,'mode',{label:t('操作','Operation'),choices:[['check',t('检查至少持有','Has at least')],['give',t('给予','Give')],['take',t('移除','Remove')]]});
    prop(box,s,'item',{label:t('物品基础 ID','Item base ID')});
    prop(box,s,'count',{num:true,label:t('数量','Count')});
    el('small',box,t('增减会写入游戏，后续中断不会退回。','Inventory changes persist even if later steps fail.'));
  }
  const cues=[
    ['hold',t('原地等待','Hold')],['resume',t('恢复 AI','Resume AI')],['draw',t('拔武器','Draw weapon')],['sheathe',t('收武器','Sheathe')],
    ['wave',t('挥手','Wave')],['clap',t('鼓掌','Clap')],['stopIdle',t('停止动作','Stop idle')],['clearLook',t('解除注视','Clear gaze')]];
  if(s.kind==='direct')prop(box,s,'cue',{label:t('指令','Cue'),choices:cues});
  if(s.kind==='release')el('small',box,t('结束本场注视、等待和动作控制。人物保留。','Release gaze, hold and cues. The actor remains.'));
  if(s.kind==='parallel'){
    el('small',box,t('2–5 人同时行动。最多两人寻路；等全部到达再继续。失败时取消其余寻路。','2–5 actors together. Wait for both travel lanes; a failure cancels pending travel.'));
    s.lanes.forEach((lane,j)=>{
      const card=el('fieldset',box);
      el('legend',card,t('分路 ','Lane ')+(j+1));
      field(card,t('动作','Action'),lane.cue,v=>{
        lane.cue=v;delete lane.target;delete lane.other;
        if(v==='travel')lane.target='player';
        if(['face','look'].includes(v))lane.other='player';
      },[['travel',t('前往地点','Travel')],['face',t('面向','Face')],['look',t('注视','Look')],...cues]);
      actor(lane,'actor',t('人物','Actor'),false,card);
      if(lane.cue==='travel')referenceField(card,t('目的地','Destination'),lane.target,v=>lane.target=v,[player,['nearby:door',t('附近的门','Nearby door')],['nearby:seat',t('附近的座椅','Nearby seat')]]);
      if(['face','look'].includes(lane.cue))actor(lane,'other',t('目标人物','Target actor'),true,card);
      if(s.lanes.length>2)btn(card,t('移除此路','Remove lane'),()=>edit(()=>s.lanes.splice(j,1)));
    });
    if(s.lanes.length<5)btn(box,t('＋ 添加分路','＋ Add lane'),()=>edit(()=>s.lanes.push({actor:'',cue:'face',other:'player'})));
    if(!s.lanes.some(l=>l.cue==='travel'))return;
  }
  if(s.kind==='position')for(const k of ['x','y'])prop(box,s,k,{num:true,label:k+t(' 轴偏移（世界坐标）',' offset (world axes)')});
  if(s.kind==='cell')prop(box,s,'cell',{label:t('CELL 记录 · 插件:十六进制','CELL record · plugin:hex')});
  if(['stat','whenStat'].includes(s.kind)){
    prop(box,s,'stat',{label:t('属性','Stat'),choices:[['health',t('生命','Health')],['stamina',t('体力','Stamina')],['magicka',t('魔力','Magicka')]]});
    prop(box,s,'op',{choices:[['ge','≥'],['le','≤']]});prop(box,s,'percent',{num:true,label:'%'});
  }
  if('expression' in s)expressionBuilder(box,s);
  if(s.kind==='assign')prop(box,s,'variable',{label:t('变量路径','Variable path')});
  if('expression' in s)prop(box,s,'expression',{label:t('表达式','Expression')});
  if(s.kind==='choice'){
    const choices=[['','…'],...Object.entries(pack.texts[pack.defaultLocale]).map(([k,v])=>[k,k+' · '+v])];
    for(const [key,label] of [['prompt',t('问题','Prompt')],['yes',t('选项 A · 继续','A · Continue')],['no',t('选项 B · 跳转','B · Jump')]])prop(box,s,key,{label,choices});
  }
  if(s.kind==='mark')field(box,t('标记名','Label'),s.label,v=>{
    if(!QuestActions.ident(v)||steps.some(x=>x!==s&&x.kind==='mark'&&x.label===v))throw Error('Invalid label');
    for(const step of steps)if(step.to===s.label)step.to=v;
    s.label=v;
  });
  if('to' in s){
    prop(box,s,'to',{label:['when','whenStat'].includes(s.kind)?t('不满足时跳到','If false, jump to'):t('跳到','Jump to'),choices:[['',t('先添加后续标记','Add a later label first')],...steps.slice(i+1).filter(x=>x.kind==='mark').map(x=>x.label)]});
    if(s.to)btn(box,'↳ '+s.to,()=>$('#step-'+steps.findIndex(x=>x.label===s.to))?.scrollIntoView());
  }
  if(s.kind==='call'){
    prop(box,s,'scene',{label:t('子场景 · 完成后返回','Subscene · return on completion'),choices:['',...Object.keys(pack.scenes).filter(k=>pack.scenes[k]!==steps)]});
    if(pack.scenes[s.scene])btn(box,'↳ '+s.scene,()=>jump('scenes',Object.keys(pack.scenes).indexOf(s.scene)));
  }
  if('other' in s)actor(s,'other',t('目标人物','Target actor'));
  if('target' in s){
    const targets=[['nearby:door',t('附近的门','Nearby door')],['nearby:seat',t('附近的座椅','Nearby seat')]];
    if(s.kind==='sit')targets.shift();
    else if(s.actor!=='player'||s.target==='player')targets.unshift(player);
    referenceField(box,s.kind==='permanent'?t('首次生成位置','Initial placement'):t('目标位置','Destination'),s.target,v=>s.target=v,targets);
  }
  if(s.kind==='travel')el('small',box,t('通过旅行适配器寻路。收到到达回执才继续。','Requires travel adapter. Continues only on arrival.'));
  if(s.kind==='move')el('small',box,generated.length?t('移动本任务生成的 NPC，仅限同区。跨区请用「NPC 前往地点」。','Moves a spawned NPC in this cell. Use travel across cells.'):t('请先生成一个 NPC。','Spawn an NPC first.'),generated.length?'':'danger');
  if(s.kind==='location')prop(box,s,'place',{label:t('地点类型','Location'),choices:Object.entries(QuestActions.locations).map(([k,v])=>[k,zh?v+' · '+k:k])});
  if(s.kind==='sexlab'){
    el('small',box,t('仅限已加载的成年人物。玩家确认启动后，等待演出结束回执。','Loaded adults only. Asks the player to confirm, then waits for the end receipt.'));
    s.actors.forEach((v,j)=>{
      actor(s.actors,j,t('参与者 ','Participant ')+(j+1));
      if(s.actors.length>1)btn(box,t('移除参与者 ','Remove participant ')+(j+1),()=>edit(()=>s.actors.splice(j,1)));
    });
    if(s.actors.length<5)btn(box,t('＋ 参与者','＋ Participant'),()=>edit(()=>s.actors.push('')));
  }
  if('text' in s){
    const dict=pack.texts[pack.defaultLocale];
    prop(box,s,'text',{label:s.kind==='dialogue'?t('对白文本','Line'):t('显示名','Display name'),choices:Object.entries(dict).map(([k,v])=>[k,`${k} · ${v}`])});
    if(['permanent','spawn'].includes(s.kind)&&s.text.startsWith('npcName')){
      for(const [lang,d] of Object.entries(pack.texts))prop(box,d,s.text,{label:t('姓名 · ','Name · ')+lang});
    }
  }
  for(const [k,label] of Object.entries({seconds:['travel','battle','parallel'].includes(s.kind)?t('超时（现实秒）','Timeout (real seconds)'):t('时长（秒）','Duration (seconds)'),
    radius:t('到达半径','Arrival radius'),maxZ:t('最大高度差','Max vertical distance'),
    hours:s.kind==='delay'?t('等待（游戏小时）','Delay (game hours)'):t('超时（游戏小时）','Timeout (game hours)')})){
    if(k in s)prop(box,s,k,{num:true,label});
  }
}
function scenePanel(box,id,steps){
  const {rules,panels}=pack.quest;
  const callers=rules.flatMap((r,i)=>r.do.some(e=>e.scene===id)?[i]:[]);
  const bar=el('div',box,'','bar');
  for(const i of callers)btn(bar,'← '+rules[i].on,()=>jump('rules',i));
  const parents=Object.keys(pack.scenes).filter(k=>pack.scenes[k].some(s=>s.kind==='call'&&s.scene===id));
  for(const k of parents)btn(bar,'← '+k,()=>jump('scenes',Object.keys(pack.scenes).indexOf(k)));
  if(!callers.length&&!parents.length){
    el('small',box,t('还没有规则启动此场景。','No rule starts this scene yet.'),'danger');
    btn(box,t('创建 F8 启动按钮','Add F8 launch button'),()=>edit(()=>{
      let n=1;while(panels.some(x=>x.action==='play'+n)||rules.some(r=>r.on==='action.play'+n)||Object.values(pack.texts).some(d=>'play'+n in d))n++;
      const action='play'+n;
      for(const [lang,d] of Object.entries(pack.texts))d[action]=(lang.startsWith('zh')?'启动 ':'Play ')+id;
      panels.push({label:action,action});rules.push({on:'action.'+action,do:[{scene:id}]});
    }));
  }
  steps.forEach((s,i)=>actionBox(box,steps,s,i));
  if(!steps.length)el('p',box,t('从动作列表选择第一步。','Choose the first step from the action list.'));
  el('h3',box,t('结果 → 后续规则','Result → follow-up rule'));
  for(const k of QuestActions.results(steps,pack)){
    const row=el('div',box,'','bar result'),event=`scene.${id}.${k}`;
    el('span',row,t(...QuestActions.labels[k]));
    const index=rules.findIndex(r=>r.on===event);
    btn(row,(index<0?'＋ ':'↳ ')+event,()=>{
      if(index>=0)return jump('rules',index);
      edit(()=>rules.push({on:event,do:[{log:pack.title?.key||Object.keys(pack.texts[pack.defaultLocale])[0]}]}));
      jump('rules',rules.length-1);
    });
  }
}
function palette(list){
  el('p',list,t('点选动作，按顺序执行。完成或中止后，通过结果规则继续剧情。','Choose actions in order. Continue the story with a result rule.'));
  const area=el('div',list,'','palette');
  for(const [kind,title] of Object.entries(QuestActions.types)){
    const b=btn(area,'＋ '+t(...title),()=>{
      edit(()=>{
        if(!keys().length)newScene();
        const steps=group()[keys()[selected]];
        const step=QuestActions.create(kind,pack,steps);
        if(kind==='permanent'||kind==='spawn'){
          let n=1;while(Object.values(pack.texts).some(d=>'npcName'+n in d))n++;
          step.text='npcName'+n;
          for(const [lang,d] of Object.entries(pack.texts))d[step.text]=(lang.startsWith('zh')?'旅人 ':'Traveler ')+n;
        }
        steps.push(step);
      });
      [...document.querySelectorAll('aside .step')].at(-1)?.scrollIntoView({block:'nearest'});
    });
    b.dataset.kind=kind;
  }
}
function effectBox(parent,r,e,i){
  const box=el('div',parent,'','step'), bar=el('div',box,'','bar'), type=Object.keys(e)[0], v=e[type];
  el('h3',bar,`#${i+1}`);
  for(const [label,d] of [['↑',-1],['↓',1]])btn(bar,label,()=>edit(()=>move(r.do,i,d)));
  btn(bar,'×',()=>edit(()=>r.do.splice(i,1)),'danger');
  field(box,t('后果','Effect'),type,k=>r.do[i]={[k]:k==='scene'?Object.keys(pack.scenes||{})[0]||'':structuredClone(effects[k])},effectTypes);
  if(type==='scene'){
    const ids=Object.keys(pack.scenes||{});
    if(ids.length)prop(box,e,'scene',{label:t('场景','Scene'),choices:ids});
    if(ids.includes(v))btn(box,t('编辑游戏动作 →','Edit actions →'),()=>jump('scenes',ids.indexOf(v)),'action-link');
    else btn(box,t('＋ 新建场景','＋ New scene'),()=>edit(()=>newScene(r,i)));
  }else if(type==='dismissNpc'){
    const ids=QuestActions.residents(pack).map(s=>s.name);
    prop(box,e,type,{label:t('移除永久任务 NPC','Dismiss persistent NPC'),choices:[['',t('请选择…','Choose…')],...ids]});
    el('small',box,t('建议放在场景完成规则中。移除后再次生成会创建新人物。','Use after scene completion. A later spawn creates a new actor.'));
  }else if(typeof v==='string')prop(box,e,type);
  else for(const key of Object.keys(v))prop(box,v,key,{
    num:key==='hours',list:key==='tasks',choices:key==='status'?['active','done','failed','hidden']:null
  });
}
function inspector(box,g,key){
  const x=g[key],bar=el('div',box,'','bar');
  el('h2',bar,t('编辑','Edit')+' · '+key);
  if(Array.isArray(g)){
    for(const [label,d] of [['↑',-1],['↓',1]])btn(bar,label,()=>edit(()=>selected=move(g,selected,d)));
    btn(bar,t('复制','Copy'),()=>edit(()=>{g.splice(selected+1,0,structuredClone(x));selected++}));
  }
  btn(bar,t('删除','Delete'),()=>edit(()=>{
    if(tab==='roles'&&QuestActions.spawns(pack).some(s=>s.role===key))throw Error(t('请先解除 NPC 绑定。','Unbind this NPC first.'));
    if(tab==='scenes')for(const s of x)if(s.role)QuestActions.bindRole(pack,s,'');
    if(Array.isArray(g))g.splice(selected,1);
    else if(tab==='texts')for(const dict of Object.values(pack.texts))delete dict[key];
    else delete g[key];
  }),'danger');
  if(!Array.isArray(g))field(box,tab==='scenes'?t('标识 · 场景 ID','ID · scene'):t('标识（改名后请更新引用）','ID · update references after renaming'),key,s=>{
    if(key===s)return;
    keyName(s);
    if(tab==='roles'){
      for(const step of QuestActions.spawns(pack))if(step.role===key)step.role=s;
      QuestActions.replaceActor(Object.values(pack.scenes||{}).flat(),'role:'+key,'role:'+s);
    }
    if(tab==='scenes'){
      if(!QuestActions.ident(s))throw Error('Invalid scene ID');
      for(const step of Object.values(pack.scenes).flat())if(step.kind==='call'&&step.scene===key)step.scene=s;
      for(const r of pack.quest.rules){
        if(r.on.startsWith(`scene.${key}.`))r.on=`scene.${s}.`+r.on.split('.').at(-1);
        for(const e of r.do)if(e.scene===key)e.scene=s;
      }
    }
    for(const dict of tab==='texts'?Object.values(pack.texts):[g]){dict[s]=dict[key]??'';delete dict[key]}
    selected=keys().indexOf(s);
  });
  if(tab==='scenes')scenePanel(box,key,x);
  else if(tab==='rules'){
    prop(box,x,'on',{label:t('触发事件','Trigger')});
    prop(box,x,'if',{optional:true,label:t('条件表达式（可留空）','Optional condition')});
    el('p',box,'start · hour · action.ID · scene.ID.done · task.ID · signal.ID · change.ID · enter.ID · note.ID · mod.ID');
    x.do.forEach((e,i)=>effectBox(box,x,e,i));
    btn(box,t('＋ 添加后果','＋ Add effect'),()=>edit(()=>x.do.push({log:'title'})));
    btn(box,t('＋ 游戏动作：前往地点、SexLab…','＋ Game actions: Travel, SexLab…'),()=>edit(()=>newScene(x)),'action-link');
    if(x.do.some(e=>'scene' in e))el('p',box,t('启动后，同一规则的其他后果立即执行。需要等待的内容请放到场景结果规则中。','Other effects run immediately. Use a scene result rule to wait for completion.'));
  }else if(tab==='variables'){
    const type=QuestModel.kind(x);
    field(box,'type',type,s=>{x.type=s;x.initial={int:0,float:0,bool:false,string:''}[s];delete x.min;delete x.max},['int','float','bool','string']);
    field(box,'initial',x.initial,s=>x.initial=type==='string'?s:type==='bool'?s==='true':number(s),type==='bool'?['true','false']:null);
    prop(box,x,'scope',{choices:['global','actor','pair']});
    if(['float','int'].includes(type))for(const k of ['min','max'])prop(box,x,k,{num:true,optional:true});
  }else if(tab==='roles'){
    const bound=QuestActions.spawns(pack).find(s=>s.role===key);
    if(bound){
      const id=Object.keys(pack.scenes).find(id=>pack.scenes[id].includes(bound));
      el('p',box,t('已绑定生成的 NPC：','Bound to spawned NPC: ')+bound.name);
      el('small',box,t('附近筛选已暂停。可使用条件 ','Nearby selection is paused. Use ')+`near.${key}`);
      if(!x.identity)prop(box,x,'radius',{num:true,optional:true,label:t('靠近半径（默认 600）','Proximity radius (default 600)')});
      btn(box,t('查看生成步骤 → ','Go to spawn → ')+id,()=>{
        jump('scenes',Object.keys(pack.scenes).indexOf(id));
        $('#step-'+pack.scenes[id].indexOf(bound)).scrollIntoView({block:'nearest'});
      });
      btn(box,t('解除绑定','Unbind'),()=>edit(()=>QuestActions.bindRole(pack,bound,'')));
      return;
    }
    el('small',box,t('在「游戏动作」的生成步骤中选择「绑定人物」，即可让生成的 NPC 扮演此人物。','Choose Bind role in a spawn step to cast a generated NPC.'));
    field(box,t('人物来源','Source'),x.identity?'identity':'nearby',s=>g[key]=s==='identity'?{identity:key}:{},['nearby','identity']);
    if(x.identity)prop(box,x,'identity');
    else{
      prop(box,x,'filter',{optional:true,choices:['','female','male','follower','manual','spouse']});
      prop(box,x,'radius',{num:true,optional:true});
      prop(box,x,'references',{list:true,optional:true,label:'Plugin:FormID, …'});
    }
  }else if(tab==='objectives')prop(box,g,key,{label:t('目标文本键','Label key')});
  else if(tab==='panels'){
    prop(box,x,'label');prop(box,x,'visible',{optional:true});
    field(box,t('控件','Widget'),x.action?'action':x.value?'value':'text',s=>{
      delete x.action;delete x.value;delete x.max;
      if(s!=='text')x[s]=s==='action'?'newAction':'0';
    },['text','action','value']);
    if('action' in x)prop(box,x,'action');
    if('value' in x){prop(box,x,'value');prop(box,x,'max',{num:true,optional:true,label:t('进度条上限（可选）','Meter maximum (optional)')})}
  }else if(tab==='texts'){
    for(const [lang,dict] of Object.entries(pack.texts))prop(box,dict,key,{choices:'long',label:lang});
  }
}
let graphMode=false,linkFrom=-1;
function flow(list,id,steps){
  const title=el('div',list,'','bar');
  const choose=field(title,t('场景','Scene'),id,k=>{selected=keys().indexOf(k);linkFrom=-1},keys());
  // Navigation does not change the project or create an undo entry.
  choose.onchange=()=>{linkFrom=-1;pick(keys().indexOf(choose.value))};
  const source=steps[linkFrom];
  const linking=source&&['when','whenStat','choice','jump'].includes(source.kind);
  el('p',list,linking?t('选择下方的标记作为新目标。','Choose a later label to reconnect.'):
    t('点击节点编辑。实线为继续，金色箭头为跳转。点击「连线」后选择后面的标记。','Click to edit. Solid lines continue; gold arrows jump. Choose Connect, then a later label.'));
  if(linking)btn(title,t('取消连线','Cancel connection'),()=>{linkFrom=-1;render(false)});
  if(!steps.length){el('p',list,t('请先添加动作。','Add an action first.'));return}
  const graph=el('div',list,'','flow');
  const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
  svg.setAttribute('aria-hidden','true');graph.append(svg);
  const nodes=[],routes=[];
  const dict=pack.texts[pack.defaultLocale];
  steps.forEach((s,i)=>{
    const row=el('div',graph,'','flowRow'+(s.kind==='jump'?' jump':''));
    const box=el('div',row,'','flowBox '+s.kind);
    nodes.push(box);
    const b=btn(box,'',()=>{
      if(linking&&s.kind==='mark'&&i>linkFrom){
        edit(()=>{source.to=s.label;linkFrom=-1});return;
      }
      const step=$('#step-'+i);
      document.querySelectorAll('aside .active').forEach(x=>x.classList.remove('active'));
      step.classList.add('active');step.scrollIntoView({block:'start'});
    },'flowNode');
    el('strong',b,`${i+1} · ${t(...QuestActions.types[s.kind])}`);
    const info=s.kind==='assign'?`${s.variable} ← ${s.expression}`:s.kind==='choice'?dict[s.prompt]:
      s.kind==='dialogue'?dict[s.text]:s.kind==='battle'?`${s.actors.join(' + ')} → ${s.actor}`:
      s.stat?`${s.actor} · ${s.stat} ${s.op==='le'?'≤':'≥'} ${s.percent}%`:
      s.expression||s.label||s.scene||s.name||[s.actor,s.cue,s.target||s.other||s.item||s.cell||s.place].filter(Boolean).join(' · ');
    if(info)el('div',b,info);
    if(s.kind==='parallel'){
      const lanes=el('div',b,'','lanes');
      for(const lane of s.lanes)el('span',lanes,`${lane.actor||'?'} · ${lane.cue}${lane.target||lane.other?' → '+(lane.target||lane.other):''}`);
      el('small',b,t('全部完成后汇合','Join all'));
    }
    if(s.kind==='call'&&pack.scenes[s.scene])btn(box,t('进入子场景 →','Open subscene →'),()=>{linkFrom=-1;pick(keys().indexOf(s.scene))});
    if(['when','whenStat','choice','jump'].includes(s.kind)){
      const target=steps.findIndex(x=>x.kind==='mark'&&x.label===s.to);
      const key=s.kind==='choice'?dict[s.no]||'B':s.kind==='jump'?t('跳转','Jump'):t('否','False');
      btn(box,`${key} → ${s.to||'?'} · ${t('连线','Connect')}`,()=>{linkFrom=i;render(false)},target<=i?'danger':'edge');
      if(target>i)routes.push([i,target]);
      if(s.kind!=='jump')el('small',box,'↓ '+(s.kind==='choice'?dict[s.yes]||'A':t('是','True')));
    }
    if(linking&&i>linkFrom&&s.kind==='mark')b.classList.add('selected');
  });
  el('div',graph,t('完成','Done'),'finish');
  function draw(){
    svg.replaceChildren();
    const bounds=graph.getBoundingClientRect();
    routes.forEach(([i,j],r)=>{
      const a=nodes[i].getBoundingClientRect(),b=nodes[j].getBoundingClientRect();
      const x=a.right-bounds.left,y=a.top-bounds.top+a.height/2,z=b.top-bounds.top+b.height/2;
      const bend=x+14+(bounds.width-x-25)*(r+1)/(routes.length+1);
      const path=document.createElementNS(svg.namespaceURI,'path');
      path.setAttribute('d',`M${x},${y} H${bend} V${z} H${x+2} m6,-5 l-6,5 6,5`);
      svg.append(path);
    });
  }
  const observer=new ResizeObserver(()=>{if(graph.isConnected)draw();else observer.disconnect()});
  observer.observe(graph);nodes.forEach(n=>observer.observe(n));
  el('h3',list,t('场景结果 → 规则','Scene results → rules'));
  const outcomes=el('div',list,'','bar');
  QuestActions.results(steps,pack).forEach((key,i)=>{
    const event=`scene.${id}.${key}`;
    const matches=pack.quest.rules.flatMap((r,j)=>r.on===event?[j]:[]);
    if(!matches.length)btn(outcomes,'＋ '+t(...QuestActions.labels[key]),()=>document.querySelectorAll('aside .result button')[i].click());
    for(const j of matches)btn(outcomes,`${t(...QuestActions.labels[key])} → #${j+1}`,()=>jump('rules',j));
  });
}
function card(parent,k,i){
  const v=group()[k],b=btn(parent,'',()=>pick(i),'card'+(i===selected?' selected':''));
  el('strong',b,`${String(i+1).padStart(2,'0')}   ${v?.on||v?.label||k}`);
  if(tab==='rules'){
    b.draggable=true;
    b.ondragstart=e=>e.dataTransfer.setData('application/x-quest-rule',String(i));
    b.ondragover=e=>{if(e.dataTransfer.types.includes('application/x-quest-rule'))e.preventDefault()};
    b.ondrop=e=>{
      e.preventDefault();
      const src=e.dataTransfer.getData('application/x-quest-rule');
      if(!/^\d+$/.test(src)||+src>=group().length||+src===i)return;
      edit(()=>{const [item]=group().splice(+src,1);group().splice(i,0,item);selected=i});
    };
    if(v.if)el('small',b,'IF  '+v.if);
    for(const effect of v.do){
      const [name,d]=Object.entries(effect)[0];
      const desc=({set:()=>`${d.target} ← ${d.value}`,fork:()=>`→ task.${d.task} (+${d.hours} h)`,
        join:()=>`${d.tasks.join(' + ')} → signal.${d.signal}`,emit:()=>`→ signal.${d}`,
        objective:()=>`${d.id} · ${d.status}`,place:()=>`→ note.${d.id}`})[name];
      const line=el('div',b,(zh?labels[name]||name:name)+'   '+(typeof desc==='function'?desc():d));
      const event=({set:()=>`change.${d.target.split('.').at(-1)}`,fork:()=>`task.${d.task}`,join:()=>`signal.${d.signal}`,emit:()=>`signal.${d}`,place:()=>`note.${d.id}`})[name]?.();
      if(event)pack.quest.rules.forEach((r,j)=>{
        if(r.on!==event)return;
        const link=el('a',line,` ↳ ${j+1}`);
        link.href='#rule-'+j;link.style.color='var(--gold)';link.title=event;
        link.onclick=e=>{e.preventDefault();e.stopPropagation();pick(j);document.querySelectorAll('.card')[j].scrollIntoView({block:'nearest'})};
      });
    }
  }else if(tab==='scenes'){
    v.forEach((s,j)=>{
      const line=el('div',b,`${j+1}. ${t(...QuestActions.types[s.kind])}  ${s.actors?.join(' + ')||s.actor||s.name||''}${s.target||s.other||s.place?' → '+(s.target||s.other||s.place):''}`);
      if(s.role)line.textContent+=' · '+t('绑定 ','Role: ')+s.role;
      line.onclick=e=>{e.stopPropagation();pick(i);$('#step-'+j).scrollIntoView({block:'nearest'})};
    });
    if(!v.length)el('small',b,t('尚无动作','No actions yet'));
  }else if(tab==='roles'&&QuestActions.spawns(pack).some(s=>s.role===k)){
    el('div',b,t('已绑定 NPC · ','Bound NPC · ')+QuestActions.spawns(pack).find(s=>s.role===k).name);
  }else el('div',b,typeof v==='string'?v:JSON.stringify(v));
}
function render(refresh=true){
  window.dispatchEvent(new Event('quest-render'));
  const nav=$('nav'),list=$('article'),box=$('aside');
  for(const node of refresh?[nav,list,box]:[nav,list])node.replaceChildren();
  for(const [id,cn,en] of [['lang','English','中文'],['fresh','新建','New'],['open','导入','Import'],['undo','撤销','Undo'],['check','检查','Check']])$('#'+id).textContent=t(cn,en);
  $('#undo').disabled=!stack.length;
  el('h3',nav,'NTR Framework · 0.5.0');el('p',nav,pack.id+' · '+pack.version);
  for(const [k,n] of Object.entries(names))btn(nav,t(...n),()=>switchTab(k),tab===k?'selected':'');
  el('p',nav,t('编辑后离开输入框即可应用。下载 JSON 保留草稿。','Changes apply on blur. Save JSON to keep a draft.'));
  const project=!!Object.keys(pack.scenes||{}).length;
  $('#save').textContent=project?t('项目 JSON ↓','Project JSON ↓'):'JSON ↓';
  message(project?t('项目 JSON 用于继续编辑 · MO2 ZIP 包含可运行的场景文件','Project JSON for editing · MO2 ZIP includes playable scene files'):t('本地编辑 · 发布前请运行 packcheck','Local editing · Run packcheck before publishing'));
  const bar=el('div',list,'','bar');el('h2',bar,t(...names[tab]));
  if(tab==='meta'){
    if(refresh){
    field(box,'id',pack.id,s=>{pack.id=s;if(pack.title)pack.title.owner=s});
    prop(box,pack,'version');prop(box,pack,'author',{optional:true});
    prop(box,pack,'defaultLocale',{choices:Object.keys(pack.texts)});
    }
    el('p',list,'SKSE/Plugins/NTRFrameworkPacks/'+pack.id+'/manifest.json');
    el('pre',list,JSON.stringify(pack.texts,null,2));return;
  }
  if(tab==='source'){
    const f=el('textarea',list,QuestModel.serialize(pack));f.rows=30;
    btn(box,t('应用源码','Apply JSON'),()=>edit(()=>{const project=QuestModel.load(f.value);window.dispatchEvent(new Event('quest-switch'));pack=project}),'primary');
    el('p',box,t('请先应用再切换页面或导出。','Apply before switching tabs or exporting.'));return;
  }
  btn(bar,t('＋ 新增','＋ Add'),()=>edit(add),'primary');
  if(tab==='scenes'){
    btn(bar,graphMode?t('步骤列表','Step list'):t('分支流程图','Flowchart'),()=>{graphMode=!graphMode;linkFrom=-1;render(false)});
    if(graphMode){
      const menu=el('details',list);
      el('summary',menu,t('＋ 添加动作','＋ Add action'));palette(menu);
    }else palette(list);
  }else linkFrom=-1;
  if(tab==='rules')el('p',list,t('拖动卡片调整顺序。点击 ↳ 编号跳到关联规则。','Drag cards to reorder. Follow ↳ to a linked rule.'));
  const entries=keys();selected=Math.min(selected,Math.max(0,entries.length-1));
  if(graphMode&&tab==='scenes'&&entries.length)flow(list,entries[selected],group()[entries[selected]]);
  else entries.forEach((k,i)=>card(list,k,i));
  if(!refresh)return;
  if(entries.length)inspector(box,group(),entries[selected]);
  else el('p',list,tab==='scenes'?t('直接点上方动作即可创建场景。','Pick an action above to create a scene.'):t('点击新增开始。','Click Add to start.'));
}
function download(bytes,name){
  const type=name.endsWith('.zip')?'application/zip':'application/json';
  const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([bytes],{type}));a.download=name;
  document.body.append(a);a.click();a.remove();setTimeout(()=>URL.revokeObjectURL(a.href),5000);
  if(name.endsWith('.json')||!Object.keys(pack.scenes||{}).length)dirty=false;
}
$('#check').onclick=()=>attempt(()=>{
  const errors=QuestModel.check(pack);
  message(errors.length?errors.join(' · '):t('基础引用检查通过。表达式和类型请用 packcheck 验证。','Basic references OK. Use packcheck for expression and type checks.'),!!errors.length);
});
$('#lang').onclick=()=>{zh=!zh;render()};
$('#fresh').onclick=()=>edit(()=>{window.dispatchEvent(new Event('quest-switch'));pack=QuestModel.sample();tab='meta';selected=0});
$('#open').onclick=()=>$('#file').click();
$('#file').onchange=async e=>{
  const file=e.target.files[0];if(!file)return;
  e.target.value='';
  if(file.size>1048576)return message('1 MiB',true);
  const raw=await file.text();
  attempt(()=>edit(()=>{const project=QuestModel.load(raw);window.dispatchEvent(new Event('quest-switch'));pack=project;tab='rules';selected=0}));
};
$('#undo').onclick=()=>{if(stack.length){window.dispatchEvent(new Event('quest-undo'));pack=stack.pop();dirty=true;render()}};
$('#save').onclick=()=>attempt(()=>{
  const json=QuestModel.serialize(pack);
  if(new TextEncoder().encode(json).length>1048576)throw Error('1 MiB');
  download(json,Object.keys(pack.scenes||{}).length?pack.id+'.quest.json':'manifest.json');
});
$('#zip').onclick=()=>attempt(()=>download(QuestModel.zip(pack),pack.id+'.zip'));
window.onbeforeunload=e=>{if(dirty){e.preventDefault();e.returnValue=''}};
render();
