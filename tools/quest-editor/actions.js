'use strict';
// Editor sequences compile to the existing API 0.5 graph format.
const QuestActions=(()=>{
  const types={
    travel:['NPC 前往地点','Send NPC to destination'],
    location:['等待进入地点','Wait for location'],
    near:['等待靠近目标','Wait for proximity'],
    face:['转身面向人物','Face actor'],
    look:['注视人物','Look at actor'],
    dialogue:['人物对白','Dialogue'],
    delay:['等待一段时间','Delay'],
    sexlab:['启动 SexLab 场景','Start SexLab scene'],
    spawn:['生成临时 NPC','Spawn temporary NPC'],
    permanent:['生成永久任务 NPC','Spawn persistent quest NPC'],
    move:['移动 NPC','Move NPC'],
    battle:['战斗并按条件停战','Fight until condition'],
    stat:['等待人物属性','Wait for actor stat'],
    assign:['场景内赋值','Set variable'],waitExpr:['等待表达式','Wait for expression'],
    when:['条件分支','If / else'],choice:['二选一对白框','Two-way choice'],
    mark:['跳转标记','Label'],jump:['跳转','Jump'],call:['调用子场景','Call subscene'],
    direct:['AI 与动作演出','AI and performance'],sit:['在座椅坐下','Sit on chair'],
    inventory:['物品操作','Inventory'],cell:['等待指定区域','Wait for cell'],position:['按坐标偏移移动','Move by offset'],
    parallel:['多人并行动作','Parallel actions'],release:['释放人物控制','Release actor'],
    whenStat:['人物属性分支','Branch on actor stat']
  };
  const locations={LOC_INN:'旅店',LOC_TAVERN:'酒馆',LOC_HOME:'住宅',LOC_TEMPLE:'神殿',LOC_CASTLE:'城堡',LOC_DUNGEON:'地牢',LOC_WORK:'工作场所',LOC_CAMP:'营地'};
  const labels={
    victory:['防守方获胜','Defender won'],defeat:['防守方落败','Defender down'],timeout:['战斗超时','Combat timed out'],
    escaped:['离场','Left area'],interrupted:['战斗中断','Combat interrupted'],
    done:['完成','Completed'],failed:['失败或超时','Failed or timed out'],
    unavailable:['适配器不可用','Adapter unavailable'],skipped:['玩家跳过','Skipped by player']
  };
  const messages={
    title:['场景','Scene'],ok:['知道了','OK'],
    failed:['行动未能完成。请检查人物、目标位置和行动条件。','The action could not finish. Check the actors, destination and conditions.'],
    unavailable:['所需的旅行或 SexLab 适配器不可用。','The required travel or SexLab adapter is unavailable.'],
    confirm:['要启动这次 SexLab 场景吗？','Start this SexLab scene?'],
    yes:['启动','Start'],skip:['跳过','Skip']
  };
  const ident=s=>typeof s==='string'&&/^[a-zA-Z_][a-zA-Z_0-9]{0,47}$/.test(s)&&!(s in Object.prototype)&&!['true','false','prototype'].includes(s);
  const reference=s=>typeof s==='string'&&/^[^:/\\|\0\r\n]+\.(?:esm|esp|esl):(?:0x)?[0-9a-f]{1,8}$/i.test(s)
    && parseInt(s.split(':')[1],16)>0 && parseInt(s.split(':')[1],16)<=0xffffff;
  function canonical(s){
    if(!reference(s))return s;
    const [plugin,form]=s.split(':');
    const ref=plugin.toLowerCase()+':'+parseInt(form,16).toString(16);
    return ref==='skyrim.esm:14'?'player':ref;
  }
  const spawns=p=>Object.values(p.scenes||{}).flat().filter(s=>s.kind==='permanent'||s.kind==='spawn');
  const residents=p=>spawns(p).filter(s=>s.kind==='permanent');
  const npcRef=s=>(s.kind==='permanent'?'npc:':'temp:')+s.name;
  const actorRef=s=>s.role?'role:'+s.role:npcRef(s);
  const roleMap=p=>new Map(spawns(p).filter(s=>s.role).map(s=>['role:'+s.role,s]));
  function replaceActor(steps,from,to){
    for(const step of steps){
      for(const k of ['actor','other'])if(step[k]===from)step[k]=to;
      if(step.actors)step.actors=step.actors.map(a=>a===from?to:a);
      if(step.kind==='parallel')replaceActor(step.lanes,from,to);
    }
  }
  function bindRole(p,s,role){
    if(role&&(!Object.hasOwn(p.quest.roles,role)||spawns(p).some(x=>x!==s&&x.role===role)))throw Error('人物不存在或已绑定 / Missing or assigned role');
    const scope=s.kind==='permanent'?Object.values(p.scenes).flat():Object.values(p.scenes).find(steps=>steps.includes(s));
    const old=actorRef(s);
    if(role)s.role=role;else delete s.role;
    replaceActor(scope,old,actorRef(s));
    replaceActor(scope,npcRef(s),actorRef(s));
  }
  function create(kind,p,steps=[]){
    const bound=roleMap(p);
    const role=Object.keys(p.quest.roles).find(k=>!p.quest.roles[k].identity&&!bound.has('role:'+k));
    const spawned=steps.filter(s=>s.kind==='spawn').map(s=>'temp:'+s.name);
    const owned=steps.findLast(s=>s.kind==='spawn'||s.kind==='permanent');
    const resident=residents(p)[0];
    const generated=owned||resident;
    const actor=generated?actorRef(generated):role?'role:'+role:'';
    let n=1;while(spawned.includes('temp:guest'+n))n++;
    let m=1;while(residents(p).some(s=>s.name==='resident'+m))m++;
    return {kind,...({
      travel:{actor,target:'player',radius:180,maxZ:100,seconds:180},
      near:{actor:'player',target:'nearby:door',radius:240,maxZ:120,hours:12},
      location:{actor:'player',place:'LOC_INN',hours:24},
      face:{actor,other:'player'},look:{actor,other:'player'},
      dialogue:{actor,text:p.title?.key||'',seconds:4},
      delay:{hours:0.1},sexlab:{actors:['player',actor],hours:6},
      spawn:{name:'guest'+n,base:'Skyrim.esm:01750C',text:p.title?.key||'',target:'player'},
      permanent:{name:'resident'+m,base:'Skyrim.esm:01750C',text:p.title?.key||'',target:'player'},
      move:{actor:generated?actor:'',target:'nearby:seat'},
      battle:{actor:'player',actors:[steps.findLast(s=>s.kind==='spawn')?actorRef(steps.findLast(s=>s.kind==='spawn')):''],hits:5,health:30,seconds:90,protect:true,countBlocked:false,requireAll:false},
      stat:{actor,stat:'health',op:'ge',percent:50,hours:1},
      whenStat:{actor:actor||'player',stat:'health',op:'ge',percent:50,to:''},
      assign:{variable:Object.keys(p.quest.variables)[0]||'',expression:'0'},
      waitExpr:{expression:'!world.combat',hours:1},
      when:{expression:'!world.combat',to:''},
      choice:{prompt:'title',yes:'',no:'',to:''},
      mark:{label:'point'+(steps.filter(s=>s.kind==='mark').length+1)},
      jump:{to:''},call:{scene:Object.keys(p.scenes||{}).find(id=>p.scenes[id]!==steps)||''},
      direct:{actor:generated?actor:'',cue:'hold'},sit:{actor:spawned.at(-1)||'',target:'nearby:seat'},
      release:{actor},
      parallel:{lanes:[0,1].map(i=>{
        const source=steps.filter(x=>x.kind==='spawn'||x.kind==='permanent')[i];
        return {actor:source?actorRef(source):'',cue:'face',other:'player'};
      }),seconds:120,radius:180,maxZ:100},
      inventory:{actor:'player',item:'Skyrim.esm:00000F',mode:'check',count:1},
      cell:{actor:'player',cell:'Skyrim.esm:',hours:12},position:{actor:generated?actor:'',target:'player',x:140,y:0}
    })[kind]};
  }
  function expand(p,id){
    const flat=[],path=new Set();
    let serial=0;
    function visit(name,prefix){
      if(path.has(name)||path.size>=8||!Object.hasOwn(p.scenes,name))throw Error(`子场景缺失、递归或过深 / Invalid subscene: ${name}`);
      path.add(name);
      for(const s of p.scenes[name]){
        if(flat.length>=128||serial>128)throw Error('展开超过 128 步 / Expanded scene exceeds 128 steps');
        if(s.kind==='call'){visit(s.scene,'@'+(++serial)+'.');continue}
        if(prefix&&['spawn','permanent'].includes(s.kind))throw Error(`请在主场景生成 NPC / Spawn in caller: ${name}`);
        const step={...s};
        if(s.kind==='mark')step.label=prefix+s.label;
        if(s.to)step.to=prefix+s.to;
        flat.push(step);
      }
      path.delete(name);
    }
    visit(id,'');return flat;
  }
  function results(steps,p){
    if(p)try{steps=expand(p,Object.keys(p.scenes).find(k=>p.scenes[k]===steps))}catch{}
    const out=['done','failed'];
    if(steps.some(s=>s.kind==='battle'))out.push('victory','defeat','timeout','escaped','interrupted');
    if(steps.some(s=>['travel','sexlab'].includes(s.kind)||s.kind==='parallel'&&s.lanes.some(l=>l.cue==='travel')))out.push('unavailable');
    if(steps.some(s=>s.kind==='sexlab'))out.push('skipped');
    return out;
  }
  function check(p){
    const errors=[],ids=new Set();
    const scenes=p.scenes||{};
    const bound=roleMap(p),assigned=new Set();
    for(const s of spawns(p)){
      if(s.role===undefined)continue;
      if(!ident(s.role)||!Object.hasOwn(p.quest.roles,s.role)||assigned.has(s.role))errors.push(`${s.name}: 绑定人物不存在或重复 / Missing or duplicate role: ${s.role}`);
      assigned.add(s.role);
    }
    for(const [key,role] of Object.entries(p.quest.roles)){
      if(!ident(key)||['world','player','event','near','busy','objective'].includes(key)||role.npc!==undefined)errors.push(`quest.roles.${key}`);
    }
    if(Object.keys(p.quest.roles).length>32)errors.push('最多 32 个人物 / Max 32 roles');
    const npcs=new Set();
    for(const s of residents(p)){
      if(!ident(s.name)||s.name.startsWith('spawn_')||npcs.has(s.name))errors.push(`永久 NPC 标识无效或重复 / Invalid or duplicate NPC ID: ${s.name}`);
      npcs.add(s.name);
    }
    if(npcs.size>32)errors.push('最多 32 名永久任务 NPC / Max 32 persistent NPCs');
    if(Object.keys(scenes).length>64)errors.push('最多 64 个场景 / Max 64 scenes');
    for(const [id,steps] of Object.entries(scenes)){
      if(!ident(id)||ids.has(id.toLowerCase()))errors.push(`场景 ID 无效或重复 / Scene ID: ${id}`);
      ids.add(id.toLowerCase());
      if(!p.quest.rules.some(r=>r.do.some(e=>e.scene===id))&&!Object.values(scenes).some(v=>v.some(s=>s.kind==='call'&&s.scene===id)))errors.push(`${id}: 未关联启动规则 / Link a rule or create an F8 launch button`);
      if(!Array.isArray(steps)||!steps.length||steps.length>48){errors.push(`${id}: 1–48 steps`);continue}
      const spawned=new Set();
      try{expand(p,id)}catch(e){errors.push(id+': '+e.message)}
      const marks=new Map();
      steps.forEach((s,i)=>{
        if(s.kind==='mark'){
          if(!ident(s.label)||marks.has(s.label))errors.push(`${id}: invalid label ${s.label}`);
          marks.set(s.label,i);
        }
      });
      const reachable=new Set(),queue=[0];
      while(queue.length){
        const i=queue.pop(),s=steps[i];
        if(!s||reachable.has(i))continue;
        reachable.add(i);
        if(s.kind!=='jump')queue.push(i+1);
        if(s.to)queue.push(marks.get(s.to));
      }
      if(reachable.size!==steps.length)errors.push(id+': 存在不可达步骤 / Unreachable steps');
      const resolve=v=>bound.has(v)?npcRef(bound.get(v)):canonical(v);
      const declaredHere=new Set(steps.filter(s=>s.kind==='permanent').map(s=>s.name));
      steps.forEach((s,i)=>{
        const bad=msg=>errors.push(`${id} #${i+1}: ${msg}`);
        if(!s||!Object.hasOwn(types,s.kind)){bad('未知动作 / Unknown action');return}
        const range=(k,min,max)=>{if(!Number.isFinite(s[k])||s[k]<min||s[k]>max)bad(`${k}: ${min}–${max}`)};
        const actor=(v,player=true)=>{
          if(bound.has(v)){
            const source=bound.get(v);
            if(source.kind==='spawn'&&!steps.slice(0,i).includes(source))bad(`临时人物仅在本场生成后可用 / Temporary role out of scope: ${v}`);
            v=npcRef(source);
          }
          if(player&&v==='player')return;
          if(typeof v==='string'&&v.startsWith('npc:')&&npcs.has(v.slice(4))){
            if(declaredHere.has(v.slice(4)))bad('请把生成永久 NPC 移到引用之前 / Place the NPC before using it');
            return;
          }
          if(typeof v==='string'&&v.startsWith('role:')){
            const k=v.slice(5);
            if(Object.hasOwn(p.quest.roles,k)&&!p.quest.roles[k].identity)return;
          }
          if(spawned.has(v)||reference(v)&&canonical(v)!=='player')return;
          bad(`请选择游戏人物 / Invalid actor: ${v||'—'}`);
        };
        if(['travel','near','spawn','permanent','move','position','sit'].includes(s.kind)&&
           !['player','nearby:door','nearby:seat'].includes(s.target)&&!reference(s.target))bad('需要目标引用 / Target: Plugin.esp:FormID');
        if(['travel','near','move'].includes(s.kind)&&canonical(s.actor)===canonical(s.target))bad('人物和目的地相同 / Self target');
        if(['location','near','sexlab','delay'].includes(s.kind))range('hours',0.001,8760);
        if(['spawn','permanent','dialogue'].includes(s.kind)&&(!Object.hasOwn(p.texts[p.defaultLocale],s.text)||!p.texts[p.defaultLocale][s.text]?.trim()))bad('texts.'+s.text);
        switch(s.kind){
          case 'release':actor(s.actor,false);break;
          case 'parallel':{
            range('seconds',1,1800);range('radius',1,4096);range('maxZ',1,120);
            if(!Array.isArray(s.lanes)||s.lanes.length<2||s.lanes.length>5){bad('2–5 lanes');break}
            if(new Set(s.lanes.map(l=>resolve(l.actor))).size!==s.lanes.length)bad('人物重复 / Duplicate parallel actor');
            if(s.lanes.filter(l=>l.cue==='travel').length>2)bad('最多两路寻路 / Two travel slots');
            for(const l of s.lanes){
              actor(l.actor,false);
              if(l.cue==='travel'){
                if(!['player','nearby:seat','nearby:door'].includes(l.target)&&!reference(l.target))bad('travel target');
                if(resolve(l.actor)===canonical(l.target))bad('self target');
              }else if(['face','look'].includes(l.cue)){
                actor(l.other);if(resolve(l.actor)===resolve(l.other))bad('self target');
              }else if(!['hold','resume','draw','sheathe','wave','clap','stopIdle','clearLook'].includes(l.cue)
                 ||(!spawned.has(resolve(l.actor))&&!String(resolve(l.actor)).startsWith('npc:')))bad('指令需要任务 NPC / Cue requires a spawned NPC');
            }
            break;
          }
          case 'inventory':
            actor(s.actor);range('count',1,1000);
            if(!reference(s.item)||!Number.isInteger(s.count)||!['check','give','take'].includes(s.mode))bad('item or mode');
            break;
          case 'cell':
            actor(s.actor);range('hours',0.001,8760);if(!reference(s.cell))bad('CELL: Plugin:FormID');break;
          case 'direct':case 'position':case 'sit':
            actor(s.actor,false);
            if(!spawned.has(resolve(s.actor))&&(s.kind==='sit'||!String(resolve(s.actor)).startsWith('npc:')))bad('需要已生成的人物 / Spawn an NPC first');
            if(s.kind==='direct'&&!['hold','resume','draw','sheathe','wave','clap','stopIdle','clearLook'].includes(s.cue))bad('cue');
            if(s.kind==='position')for(const k of ['x','y']){range(k,-600,600);if(!Number.isInteger(s[k]))bad(k)}
            if(s.kind==='sit'&&s.target!=='nearby:seat'&&!reference(s.target))bad('seat');
            break;
          case 'mark':case 'call':break;
          case 'assign':case 'waitExpr':
            if(!s.expression?.trim())bad('expression');
            if(s.kind==='waitExpr')range('hours',0.001,8760);
            else if(!Object.hasOwn(p.quest.variables,s.variable?.split('.').at(-1)))bad('variable');
            break;
          case 'choice':case 'when':case 'whenStat':case 'jump':{
            if(s.kind==='choice')for(const k of [s.prompt,s.yes,s.no])if(!p.texts[p.defaultLocale][k])bad('text: '+k);
            if(s.kind==='when'&&!s.expression?.trim())bad('expression');
            if(s.kind==='whenStat'){
              actor(s.actor);range('percent',0,100);
              if(!Number.isInteger(s.percent)||!['health','stamina','magicka'].includes(s.stat)||!['ge','le'].includes(s.op))bad('stat');
            }
            const dest=marks.get(s.to);
            if(!(dest>i))bad('请选择后面的标记 / Select a later label');
            if(steps.slice(i+1,dest).some(x=>['spawn','permanent'].includes(x.kind)))bad('不可跳过生成 / Cannot skip a spawn');
            break;
          }
          case 'battle':{
            actor(s.actor);
            if(!Array.isArray(s.actors)||!s.actors.length||s.actors.length>5){bad('1–5 attackers');break}
            if(new Set([...s.actors,s.actor].map(resolve)).size!==s.actors.length+1)bad('重复战斗人物 / Duplicate fighter');
            for(const v of s.actors)if(!spawned.has(resolve(v)))bad('攻击方须为本场临时 NPC / Spawn temporary attackers first');
            for(const [k,min,max] of [['hits',0,1000],['health',0,100],['seconds',1,600]]){
              range(k,min,max);if(!Number.isInteger(s[k]))bad(k+' integer');
            }
            if(!s.hits&&!s.health)bad('需要停战条件 / Set a stop condition');
            for(const k of ['protect','countBlocked','requireAll'])if(typeof s[k]!=='boolean')bad(k);
            break;
          }
          case 'stat':
            actor(s.actor);range('hours',0.001,8760);range('percent',0,100);
            if(!Number.isInteger(s.percent)||!['health','stamina','magicka'].includes(s.stat)||!['ge','le'].includes(s.op))bad('stat');
            break;
          case 'travel':actor(s.actor,false);range('seconds',1,1800);range('radius',1,4096);range('maxZ',1,120);break;
          case 'location':actor(s.actor);if(!Object.hasOwn(locations,s.place))bad('location');break;
          case 'near':actor(s.actor);range('radius',1,4096);range('maxZ',1,1024);break;
          case 'move':
            actor(s.actor,false);
            if(!spawned.has(resolve(s.actor))&&!String(resolve(s.actor)).startsWith('npc:'))bad('请选择任务生成的 NPC / Choose a spawned NPC');
            break;
          case 'face':case 'look':actor(s.actor,false);actor(s.other);if(resolve(s.actor)===resolve(s.other))bad('需要两位不同人物 / Use distinct actors');break;
          case 'dialogue':actor(s.actor);range('seconds',0.5,60);break;
          case 'permanent':
            if(!reference(s.base))bad('NPC base: Plugin.esm:FormID');
            declaredHere.delete(s.name);break;
          case 'spawn':
            if(!reference(s.base))bad('NPC base: Plugin.esm:FormID');
            if(!ident(s.name)||spawned.has('temp:'+s.name))bad('临时人物 ID / NPC ID');
            spawned.add('temp:'+s.name);break;
          case 'sexlab':
            if(!Array.isArray(s.actors)||s.actors.length<1||s.actors.length>5){bad('1–5 actors');break}
            s.actors.forEach(v=>actor(v));
            if(new Set(s.actors.map(resolve)).size!==s.actors.length)bad('参与者不能重复 / Duplicate actors');
            break;
        }
      });
    }
    for(const r of p.quest.rules){
      if(r.on.startsWith('scene.')){
        const [,id,result,...rest]=r.on.split('.');
        if(!Object.hasOwn(scenes,id)||rest.length||!results(scenes[id],p).includes(result))errors.push(`→ ${r.on}`);
      }
      for(const e of r.do)if('scene' in e&&!Object.hasOwn(scenes,e.scene))errors.push(`→ scene.${e.scene}`);
      for(const e of r.do)if('dismissNpc' in e&&!npcs.has(e.dismissNpc))errors.push(`→ dismissNpc: ${e.dismissNpc}`);
    }
    if(!errors.length){
      const writes=Object.keys(scenes).reduce((n,key)=>n+expand(p,key).filter(s=>s.kind==='assign').length,0);
      if(p.quest.rules.length+writes>256)errors.push('规则和场景赋值合计超过 256 / Rules plus scene writes exceed 256');
    }
    return errors;
  }
  function compile(p){
    const manifest=structuredClone(p),files={},resources=[];
    delete manifest.scenes;
    const scenes=Object.entries(p.scenes||{});
    const bound=roleMap(p);
    if(!scenes.length)return {manifest,files};
    manifest.graphs=[];
    const text=key=>({owner:p.id,key});
    const ui=k=>{
      let key='editor_'+k;
      while(Object.values(p.texts).some(dict=>Object.hasOwn(dict,key)))key+='_';
      for(const [lang,dict] of Object.entries(manifest.texts))dict[key]=messages[k][lang.startsWith('zh')?0:1];
      return text(key);
    };
    let signalIndex=0;
    for(const [id] of scenes){
      const steps=expand(p,id),marks=new Map();
      const nodes=[],bindings=new Map();
      const node=(name,type,data,rest={})=>nodes.push({id:name,action:{type,data},...rest});
      let cursor=0;
      const next=()=>`step${cursor}`;
      const add=(type,data)=>{const name=next();cursor++;node(name,type,data,{next:next(),on_error:'failure'})};
      const branch=(predicate,if_false)=>{const name=next();cursor++;node(name,'branch',{predicate,if_true:next(),if_false})};
      const actor=(v,cross=false)=>{
        const key=bound.has(v)?npcRef(bound.get(v)):canonical(v);
        if(!bindings.has(key)){
          const slot=v==='player'?'player':'actor'+bindings.size;
          if(v.startsWith('npc:'))add('quest_npc',{id:v.slice(4),slot,allow_other_cell:cross});
          else add('bind_actor',v==='player'?{slot}:{slot,reference:v.replace(':0X',':0x'),allow_other_cell:cross});
          bindings.set(key,slot);
        }
        return bindings.get(key);
      };
      const target=reference=>{const slot='target'+cursor;add('bind_ref',{slot,reference:reference.replace(':0X',':0x')});return slot};
      const reserved=new Set();
      const reserve=slot=>{
        if(slot==='player'||reserved.has(slot))return;
        add('reserve_actor',{actor_slot:slot});
        reserved.add(slot);
      };
      const wait=(operation_slot,status,timeout_hours)=>add('wait_operation',{operation_slot,status,timeout_hours});
      const button=k=>({id:k,text:ui(k)});
      steps.forEach((s,i)=>{
        const op='op'+i;
        switch(s.kind){
          case 'release':{
            const slot=actor(s.actor);
            add('release_actor',{actor_slot:slot});reserved.delete(slot);break;
          }
          case 'parallel':{
            if(s.lanes.some(l=>l.cue==='travel'))branch('capability:travel','unavailable');
            const lanes=s.lanes.map(l=>{
              const slot=actor(l.actor,l.cue==='travel');reserve(slot);
              return {actor_slot:slot,cue:l.cue,target_slot:l.cue==='travel'?target(l.target):['face','look'].includes(l.cue)?actor(l.other):null};
            });
            add('parallel',{lanes,radius:s.radius,max_z:s.maxZ,seconds:s.seconds});break;
          }
          case 'inventory':add('inventory',{actor_slot:actor(s.actor),item:s.item,mode:s.mode,count:s.count});break;
          case 'cell':add('wait_until',{predicate:`cell:${actor(s.actor,true)}:${s.cell}`,timeout_hours:s.hours});break;
          case 'position':add('position',{actor_slot:actor(s.actor),target_slot:target(s.target),x:s.x,y:s.y});break;
          case 'direct':case 'sit':{
            const slot=actor(s.actor);reserve(slot);
            add('stage',{actor_slot:slot,cue:s.cue||'sit',target_slot:s.kind==='sit'?target(s.target):null});break;
          }
          case 'assign':{
            let signal;
            do{signal='editorSet'+(++signalIndex)}while(manifest.quest.rules.some(r=>r.on==='signal.'+signal));
            manifest.quest.rules.push({on:'signal.'+signal,do:[{set:{target:s.variable,value:s.expression}}]});
            add('quest_signal',{signal});break;
          }
          case 'waitExpr':add('wait_until',{predicate:'quest:'+s.expression,timeout_hours:s.hours});break;
          case 'mark':
            marks.set(s.label,next());
            // Bind again at joins: a skipped arm may have supplied the only binding.
            for(const [key,slot] of bindings)if(!slot.startsWith('npc'))bindings.delete(key);
            reserved.clear();
            add('delay',{game_hours:0});break;
          case 'choice':
            add('message_box',{title:text(p.title?.key||s.prompt),body:text(s.prompt),choices:[{id:'yes',text:text(s.yes)},{id:'no',text:text(s.no)}],timeout_hours:1});
            branch('choice:yes','@'+s.to);break;
          case 'when':branch('quest:'+s.expression,'@'+s.to);nodes.at(-1).on_error='failure';break;
          case 'whenStat':branch(`stat:${actor(s.actor)}:${s.stat}:${s.op}:${s.percent}`,'@'+s.to);nodes.at(-1).on_error='failure';break;
          case 'jump':add('delay',{game_hours:0});nodes.at(-1).next='@'+s.to;break;
          case 'battle':{
            const attackers=s.actors.map(v=>actor(v)),defender=actor(s.actor);
            [...attackers,defender].forEach(reserve);
            add('encounter',{attackers,defender,hits:s.hits,health:s.health,seconds:s.seconds,protect:s.protect,count_blocked:s.countBlocked,require_all:s.requireAll});
            for(const result of ['victory','defeat','timeout','escaped','interrupted']){
              const name=next();cursor++;
              node(name,'branch',{predicate:'battle:'+result,if_true:result,if_false:next()},{on_error:'failure'});
            }
            break;
          }
          case 'stat':add('wait_until',{predicate:`stat:${actor(s.actor)}:${s.stat}:${s.op}:${s.percent}`,timeout_hours:s.hours});break;
          case 'travel':{
            branch('capability:travel','unavailable');
            const slot=actor(s.actor,true);
            reserve(slot);
            add('request_travel',{actor_slot:slot,target_slot:target(s.target),operation_slot:op,radius:s.radius,max_z:s.maxZ,timeout_seconds:s.seconds});
            wait(op,'completed',24);break;
          }
          case 'location':
            add('wait_until',{predicate:`location:${actor(s.actor,true)}:${s.place}`,timeout_hours:s.hours});break;
          case 'near':
            add('wait_until',{predicate:`near:${actor(s.actor,true)}:${target(s.target)}:${s.radius}:${s.maxZ}`,timeout_hours:s.hours});break;
          case 'delay':add('delay',{game_hours:s.hours});break;
          case 'face':case 'look':{
            const slot=actor(s.actor);
            reserve(slot);
            add('stage',{actor_slot:slot,cue:s.kind,target_slot:actor(s.other)});break;
          }
          case 'dialogue':add('dialogue_line',{actor_slot:actor(s.actor),text:text(s.text),duration_seconds:s.seconds});break;
          case 'permanent':case 'spawn':{
            const persistent=s.kind==='permanent';
            const local=persistent?s.name:s.role?`spawn_${manifest.graphs.length}_${i}`:`spawn_${id}_${i}`;
            const slot='npc'+i,definition=p.id+':'+local;
            if(s.role){
              const role=manifest.quest.roles[s.role];
              // Keep the original nearby selector in the editable project for unbinding.
              delete role.filter;delete role.references;
              role.npc=local;
            }
            const [plugin,hex]=s.base.split(':');
            resources.push({type:'npc',id:definition,name:text(s.text),template:{plugin,formId:parseInt(hex,16)},lifetime:persistent?'persistent':'scene'});
            if(persistent)add('quest_npc',{id:s.name,slot,target:s.target.replace(':0X',':0x'),allow_other_cell:true});
            else add('place_resource',{slot,definition,target_slot:target(s.target)});
            add('delay',{game_hours:0.01});
            bindings.set(npcRef(s),slot);break;
          }
          case 'move':add('move_within_cell',{actor_slot:actor(s.actor),target_slot:target(s.target)});break;
          case 'sexlab':{
            branch('capability:sexlab','unavailable');
            add('message_box',{title:ui('title'),body:ui('confirm'),choices:[button('yes'),button('skip')],timeout_hours:1});
            nodes.at(-1).on_error='skipped';
            branch('choice:yes','skipped');
            const slots=s.actors.map(v=>actor(v));
            slots.forEach(reserve);
            add('request_sex_lab_scene',{scene:`${p.id}:${id}_${i}`,actor_slots:slots,operation_slot:op});
            wait(op,'running',1);wait(op,'ended',s.hours);break;
          }
        }
      });
      for(const n of nodes){
        if(n.next?.startsWith('@'))n.next=marks.get(n.next.slice(1));
        if(n.action.data.if_false?.startsWith('@'))n.action.data.if_false=marks.get(n.action.data.if_false.slice(1));
      }
      node(next(),'end',{result:'done'});
      const outcomes=results(steps);
      for(const result of outcomes.slice(2))if(!['skipped','unavailable'].includes(result))node(result,'end',{result});
      if(outcomes.includes('skipped'))node('skipped','end',{result:'skipped'});
      if(outcomes.includes('unavailable'))node('unavailable','notify',{text:ui('unavailable')},{next:'off',on_error:'failure'});
      if(outcomes.includes('unavailable'))node('off','end',{result:'unavailable'});
      // Acknowledging the fallback clears the runner's fault before the result event.
      node('failure','message_box',{title:ui('title'),body:ui('failed'),choices:[button('ok')],timeout_hours:1},{next:'failed',on_error:'failed'});
      node('failed','end',{result:'failed'});
      const path=`scenes/scene_${id}.json`;
      manifest.graphs.push(path);
      files[path]={id:`${p.id}:${id}`,entry:'step0',nodes};
    }
    if(resources.length){
      manifest.resources=['scenes/actors.json'];
      files[manifest.resources[0]]={schemaVersion:1,definitions:resources};
    }
    return {manifest,files};
  }
  return {types,locations,labels,create,results,check,compile,ident,residents,spawns,actorRef,npcRef,bindRole,replaceActor};
})();
if(typeof module!=='undefined')module.exports=QuestActions;
