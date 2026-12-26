'use strict';
(()=>{
  const panel=$('#ai'),toggle=$('#ai-toggle');
  const hosted=location.hostname==='127.0.0.1'&&location.protocol==='http:';
  let lang=zh,bridge=false,job=null,review=null,sharing=null,manualBase=null,repair=null;
  const translations=[];
  function local(node,cn,en,prop='textContent'){
    const update=()=>node[prop]=t(cn,en);
    translations.push(update);update();return node;
  }
  function control(parent,tag,id,cn,en){
    const label=el('label',parent);
    local(el('span',label),cn,en);
    const child=el(tag,label);child.id='ai-'+id;
    return child;
  }
  function button(parent,id,cn,en,fn,cls=''){
    const b=local(el('button',parent,'',cls),cn,en);
    b.id='ai-'+id;
    b.onclick=async()=>{try{await fn()}catch(e){status(e.message,true)}};
    return b;
  }
  function show(open){
    panel.hidden=!open;
    document.body.classList.toggle('ai-open',open);
    toggle.setAttribute('aria-expanded',String(open));
  }
  local(toggle,'✦ AI 助手','✦ AI Assistant');
  toggle.onclick=()=>show(panel.hidden);
  const top=el('div',panel,'','bar ai-top');
  local(el('h2',top,'','ai-title'),'✦ AI 创作助手','✦ Quest assistant');
  button(top,'close','收起','Close',()=>show(false));
  const current=el('small',panel);
  const shareBox=el('div',panel);shareBox.hidden=true;
  const shareLabel=el('label',shareBox);
  const share=el('input',shareLabel);share.type='checkbox';share.id='ai-share';
  local(el('span',shareLabel),'实时共享当前工程给 MCP 客户端','Live share this project with the MCP client');
  const shareStatus=el('p',shareBox);
  const connection=el('details',panel);
  local(el('summary',connection),'模型连接 · 本地或云端','Model connection · local or hosted');
  const preset=control(connection,'select','preset','服务','Provider');
  const services=[
    ['Ollama','http://127.0.0.1:11434/v1',''],
    ['LM Studio','http://127.0.0.1:1234/v1',''],
    ['OpenAI','https://api.openai.com/v1','gpt-4.1-mini'],
    ['DeepSeek','https://api.deepseek.com/v1','deepseek-chat'],
    ['OpenAI compatible','','']
  ];
  for(const [name] of services)el('option',preset,name);
  const url=control(connection,'input','url','API 地址（含 /v1）','API base URL (include /v1)');
  const model=control(connection,'input','model','模型名称（填实际可用的 ID）','Model ID (use a model you have)');
  const choices=el('select',connection);choices.id='ai-choices';choices.hidden=true;
  local(choices,'可用模型','Available models','ariaLabel');
  choices.onchange=()=>{model.value=choices.value;update()};
  const load=button(connection,'models','读取模型列表','List models',async()=>{
    const config={url:url.value.trim(),key:secret.value.trim()};
    const signal=AbortSignal.timeout(16000);
    load.disabled=true;
    try{
      const names=bridge?(await post('/models',config,signal)).names:await QuestProvider.models(config,signal);
      if(config.url!==url.value.trim())return;
      choices.replaceChildren();choices.hidden=false;
      el('option',choices,t('选择模型…','Choose a model…')).value='';
      for(const id of names)el('option',choices,id).value=id;
      if(names.length===1)model.value=names[0];
      else if(!names.includes(model.value))model.value='';
      choices.value=model.value;choices.focus();update();
      status(t(`已读取 ${names.length} 个模型，请选择。`,`Found ${names.length} models. Choose one.`));
    }finally{load.disabled=false}
  });
  const secret=control(connection,'input','key','API 密钥（本地可留空）','API key (optional for local models)');
  secret.type='password';secret.autocomplete='off';secret.spellcheck=false;
  preset.onchange=()=>{
    [,url.value,model.value]=services[preset.selectedIndex];
    secret.value='';choices.replaceChildren();choices.hidden=true;update();
  };
  url.oninput=()=>{secret.value='';choices.replaceChildren();choices.hidden=true;preset.selectedIndex=services.length-1;update()};
  model.oninput=()=>{choices.value=model.value;update()};
  local(el('p',connection),'密钥仅在本页内存中使用。更换地址会清空密钥。只填写可信服务。','Keys stay in page memory and are cleared on URL changes. Use a trusted service.');
  const transport=el('p',connection);
  const mode=control(panel,'select','mode','操作','Task');
  for(const [id,cn,en] of [['edit','修改当前工程','Edit current project'],['create','从零创建任务','Create a new quest'],
    ['en-US','翻译成英文','Translate to English'],['zh-CN','翻译成中文','Translate to Chinese']]){
    local(el('option',mode),cn,en).value=id;
  }
  const request=control(panel,'textarea','prompt','描述剧情或要改的部分','Describe a story or a specific change');
  request.rows=4;request.maxLength=12000;
  const disclosure=el('p',panel);
  const controls=el('div',panel,'','bar ai-controls');
  const generate=button(controls,'generate','生成预览','Generate preview',()=>run('generate'),'primary');
  const retry=button(controls,'retry','发送错误，请 AI 修正','Send error for repair',()=>run('repair'));
  const cancel=button(controls,'cancel','取消请求','Cancel',()=>{job?.abort();status(t('已取消','Cancelled'))});
  const clipboard=el('details',panel);
  local(el('summary',clipboard),'手动对接 · 复制提示词 / 粘贴 JSON','Manual · copy prompt / paste JSON');
  local(el('p',clipboard),'无需密钥。复制提示词到自己的 AI，把回复粘贴到下方。可在此修正未通过检查的回复。','No key needed. Copy the prompt to your AI and paste its response here. You can also correct a rejected reply.');
  const manual=el('div',clipboard,'','bar');
  const copy=button(manual,'copy','复制提示词','Copy prompt',async()=>{
    guardSource();
    manualBase=snapshot();
    const text=messages().map(m=>m.content).join('\n\n');
    fallback.hidden=true;
    try{await navigator.clipboard.writeText(text);status(t('提示词已复制','Prompt copied'))}
    catch{fallback.hidden=false;fallback.value=text;fallback.select();status(t('按 Ctrl+C 复制','Press Ctrl+C to copy'))}
  });
  const fallback=el('textarea',clipboard);fallback.hidden=true;fallback.readOnly=true;
  const raw=control(clipboard,'textarea','raw','AI 回复','AI reply');raw.rows=5;raw.spellcheck=false;
  raw.placeholder='{"operations":[…]}';
  const preview=button(clipboard,'preview','检查并预览','Check & preview',()=>run('paste'));
  const note=el('p',panel,'','ai-hint');note.id='ai-status';note.setAttribute('role','status');
  const result=el('div',panel);result.hidden=true;
  const summary=el('h3',result);
  const changes=el('div',result,'','ai-diff');
  const reviewBar=el('div',result,'','bar ai-controls');
  const accept=button(reviewBar,'accept','','',approve,'ai-primary');
  button(reviewBar,'reject','放弃','Discard',()=>finish(false));
  function status(text,bad=false){note.className=bad?'danger':'ai-hint';note.textContent=text}
  const snapshot=()=>JSON.stringify(pack);
  function guardSource(){
    if(tab==='source'&&$('article textarea')?.value!==QuestModel.serialize(pack))
      throw Error(t('请先应用源码，再使用 AI。','Apply pending source edits first.'));
  }
  function update(){
    let host='';
    try{host=new URL(QuestProvider.endpoint(url.value)).host}catch{}
    current.textContent=pack.id+' · '+(sharing?'MCP ●':bridge?'localhost':t('本地文件','Local file'))+
      (host?' → '+host:'')+(model.value?' · '+model.value:'');
    shareStatus.textContent=sharing?t('共享中，包括收起面板时。取消勾选可停止。','Sharing even while collapsed. Uncheck to stop.'):
      t('共享后，客户端可读工程、提出修改和请求导出。','Sharing allows reading, proposing edits and requesting export.');
    transport.textContent=bridge?t('通过本地连接程序请求模型，并用 packcheck 校验。','Local bridge active. Includes packcheck validation.'):
      t('浏览器直连，服务须支持跨域。遇到跨域限制可运行 Start-AI.cmd（需要 Node.js 22+）。','Direct browser requests require CORS. For a local relay, run Start-AI.cmd with Node.js 22+.');
    const creating=mode.value==='create',editing=mode.value==='edit';
    disclosure.textContent=creating?t('生成时仅发送要求和编辑器规范。应用将替换整个工程，请先保存。','Sends the request and editor contract only. Applying replaces this project. Save a copy first.'):
      editing?t('生成或复制提示词会包含整个当前工程。发送前请确认内容和服务地址。','Generation and copied prompts include the entire current project. Check the content and endpoint first.'):
      t('只发送要求与文本表；预览仅能修改目标语言。','Sends the request and text tables only. Changes are limited to the target language.');
    request.placeholder=creating?t('例如：在旅店接到一封信，决定交还或留下，写两个结局。','Example: Receive a letter at an inn. Return it or keep it for two different endings.'):
      editing?t('例如：给现有结局增加一条延迟一小时的回信，保留其他分支。','Example: Add a reply an hour after the ending. Keep other branches intact.'):
      t('可选：人名、语气、术语等要求','Optional: names, tone and terminology');
    const locked=!!job||!!review;
    for(const e of [mode,generate,preview,copy,preset,url,model,choices,secret,request,raw,load,retry])e.disabled=locked;
    retry.hidden=!repair||locked;
    cancel.hidden=!job;
    result.hidden=!review;
    if(review)accept.textContent=review.export?t('下载 MO2 ZIP','Download MO2 ZIP'):
      review.mode==='create'?t('确认替换工程','Replace project'):t('应用修改','Apply changes');
  }
  mode.onchange=()=>{manualBase=repair=null;raw.value='';fallback.hidden=true;status('');update()};
  async function post(path,data,signal,keepalive=false){
    const res=await fetch(path,{method:'POST',headers:{'Content-Type':'application/json','X-Quest-Editor':'1'},
      body:JSON.stringify(data),signal,keepalive,credentials:'omit',redirect:'error'});
    const body=await res.json();
    if(!res.ok)throw Error(body.error||String(res.status));
    return body;
  }
  function messages(){
    const instruction=request.value.trim()||(['zh-CN','en-US'].includes(mode.value)?'Translate all strings.':'');
    return QuestAssistant.messages(pack,instruction,mode.value);
  }
  function showDiff(r){
    summary.textContent=r.export?t('MCP 请求导出当前工程','MCP requests a download'):
      `${r.next.id} · ${r.changes.length} ${t('处变化','changes')} · ${Object.keys(r.next.scenes||{}).length} ${t('个场景','scenes')}`;
    changes.replaceChildren();
    for(const change of r.changes.slice(0,250)){
      const row=el('div',changes);
      el('strong',row,change.path);
      for(const [v,cls,sign] of [[change.before,'old','−'],[change.after,'new','+']]){
        if(v!==undefined)el('pre',row,sign+' '+JSON.stringify(v,null,2),cls);
      }
    }
    if(r.changes.length>250){
      const rest=el('details',changes);
      el('summary',rest,t('其余变化（JSON）','Remaining changes (JSON)'));
      el('pre',rest,JSON.stringify(r.changes.slice(250),null,2));
    }
    changes.scrollTop=0;
    update();note.scrollIntoView({block:'nearest'});
  }
  async function run(source,pending){
    if(job||review)return;
    guardSource();
    const base=snapshot(),kind=pending?.mode??mode.value;
    if(['paste','repair'].includes(source)&&manualBase&&manualBase!==base)throw Error(t('工程已变化，请重新复制提示词。','Project changed. Copy a fresh prompt.'));
    job=new AbortController();
    const controller=job,signal=AbortSignal.any([job.signal,AbortSignal.timeout(305000)]);
    update();
    let received=false;
    try{
      if(source==='generate'||source==='repair'){
        const config={url:QuestProvider.endpoint(url.value.trim()),key:secret.value.trim(),model:model.value,
          ollama:preset.selectedIndex===0,messages:messages()};
        if(source==='repair')config.messages.push({role:'assistant',content:raw.value},
          {role:'user',content:'Fix this validation error and return the complete corrected operations JSON for the original request: '+repair});
        if(!config.model.trim()){connection.open=true;throw Error(t('请填写模型名称','Enter a model ID'))}
        status(t('正在请求模型… ','Contacting ')+new URL(config.url).host);
        raw.value=bridge?(await post('/generate',config,signal)).raw:await QuestProvider.generate(config,signal);
        manualBase=base;received=true;repair=null;
      }
      status(t('正在校验…','Checking…'));
      const proposal=pending?.export?{next:QuestAssistant.validate(pack),changes:[]}:
        QuestAssistant.preview(JSON.parse(base),pending?.raw??raw.value,kind);
      const check=bridge?await post('/check',{project:proposal.next},signal):null;
      signal.throwIfAborted();
      if(base!==snapshot()||pending&&!sharing)throw Error(t('工程或共享状态已变化，请重试。','Project or sharing changed. Retry.'));
      review={...proposal,base,mode:kind,pending,export:!!pending?.export};
      if(pending){show(true);connection.open=false}
      clipboard.open=false;
      status((pending?'MCP · ':'')+(check?'✓ packcheck':t('✓ 基础与编译检查通过，发布前请另运行 packcheck。','✓ Basic and compile checks passed. Run packcheck before publishing.'))+
        (check?.warnings?.length?'\n'+check.warnings.join('\n'):''));
      showDiff(review);
    }catch(e){
      if(pending&&sharing)sharing.decision={id:pending.id,applied:false};
      if(!controller.signal.aborted){
        if(received){repair=e.message.slice(0,2000);clipboard.open=true}
        if(source==='paste')clipboard.open=true;
        if(!pending&&source!=='paste'&&!received)connection.open=true;
        status(e.message+(e instanceof TypeError&&!received?t(' · 检查地址、网络或运行 Start-AI.cmd',' · Check URL, network or run Start-AI.cmd'):''),true);
      }
    }finally{job=null;update()}
  }
  function finish(applied){
    if(review?.pending&&sharing)sharing.decision={id:review.pending.id,applied};
    review=null;changes.replaceChildren();raw.value='';fallback.value='';manualBase=repair=null;
    status(applied?t('已确认','Approved'):t('已放弃，工程未变。','Discarded. Project unchanged.'));
    update();
  }
  function approve(){
    guardSource();
    const r=review;
    if(!r||r.base!==snapshot())throw Error(t('预览已过期，请放弃后重新生成。','Stale preview. Discard and retry.'));
    if(r.export){$('#zip').click();finish(true);return}
    edit(()=>{
      pack=r.next;selected=0;linkFrom=-1;
      graphMode=Object.keys(pack.scenes||{}).length>0;
      tab=graphMode?'scenes':'rules';
    });
    finish(true);
    mode.value='edit';request.value='';update();
    status(t('已应用，可用顶部「撤销」恢复整组修改。','Applied. Undo restores the entire change set.'));
  }
  function stopShare(){
    const s=sharing;
    sharing=null;share.checked=false;
    if(s){
      clearInterval(s.timer);
      if(review?.pending)finish(false);
      post('/sync',{client:s.client,stop:true},AbortSignal.timeout(3000),true).catch(()=>{});
    }
    update();
  }
  async function sync(){
    const s=sharing;
    if(!s||s.busy)return;
    s.busy=true;
    try{
      const sent=snapshot(),decision=s.decision;
      const reply=await post('/sync',{client:s.client,revision:s.revision,decision,
        project:sent===s.sent?undefined:pack},AbortSignal.timeout(5000));
      if(s!==sharing)return;
      s.revision=reply.revision;s.sent=sent;
      if(decision===s.decision)s.decision=null;
      if(reply.pending&&sent===snapshot()&&!s.decision&&!job&&!review)await run('mcp',reply.pending);
    }catch(e){if(s===sharing){stopShare();status(e.message,true)}}
    finally{s.busy=false}
  }
  share.onchange=()=>{
    if(!share.checked)return stopShare();
    sharing={client:crypto.randomUUID(),timer:setInterval(sync,1200)};
    update();sync();
  };
  window.addEventListener('quest-render',()=>{
    if(lang!==zh){lang=zh;translations.forEach(fn=>fn())}
    update();
  });
  // The undo stack can include a different, previously imported private project.
  window.addEventListener('quest-undo',()=>{
    if(sharing){stopShare();status(t('撤销后已暂停 MCP 共享。','MCP sharing stopped on undo.'))}
  });
  window.addEventListener('quest-switch',()=>{
    stopShare();job?.abort();if(review)finish(false);
    raw.value='';fallback.value='';manualBase=repair=null;request.value='';status('');
  });
  window.addEventListener('pagehide',()=>{secret.value='';job?.abort();stopShare()});
  if(hosted)post('/session',{}).then(s=>{
    bridge=true;shareBox.hidden=!s.mcp;
    show(true);
    if(!s.checker)status(t('缺少 packcheck.exe，请使用完整的作者工具包。','Missing packcheck.exe. Use the complete author kit.'),true);
    update();
  }).catch(()=>status(t('本地连接程序不可用','Local bridge unavailable'),true));
  preset.onchange();
})();
