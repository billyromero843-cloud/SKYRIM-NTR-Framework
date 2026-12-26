'use strict';
// Run locally with Node 22+. No project paths, shell commands or credentials in the model API.
const http=require('node:http');
const path=require('node:path');
const fs=require('node:fs');
const os=require('node:os');
const {spawn,execFile}=require('node:child_process');
const {promisify}=require('node:util');
const model=require('./model.js');
const actions=require('./actions.js');
const assistant=require('./assistant.js');
const provider=require('./provider.js');
const {createSession,serveStdio}=require('./mcp.cjs');
const checker=[
  path.join(__dirname,'../packcheck.exe'),
  path.join(__dirname,'../../target/x86_64-pc-windows-msvc/release/examples/packcheck.exe')
].find(f=>fs.existsSync(f));

async function verify(project){
  if(!checker)throw Error('packcheck.exe missing / 请使用完整的作者工具包');
  const p=assistant.validate(project);
  const {manifest,files}=actions.compile(p);
  const root=await fs.promises.mkdtemp(path.join(os.tmpdir(),'quest-check-'));
  const tmp=path.join(root,p.id); // model.check restricts this to a single lowercase pack ID
  try{
    await fs.promises.mkdir(path.join(tmp,'scenes'),{recursive:true});
    await fs.promises.writeFile(path.join(tmp,'manifest.json'),model.serialize(manifest));
    for(const [name,data] of Object.entries(files)){
      if(!/^scenes\/(actors|scene_[a-zA-Z0-9_]+)\.json$/.test(name))throw Error('Invalid scene path');
      await fs.promises.writeFile(path.join(tmp,name),JSON.stringify(data));
    }
    let stdout;
    try{({stdout}=await promisify(execFile)(checker,[tmp,'--json'],{timeout:12000,windowsHide:true}))}
    catch(e){stdout=e.stdout}
    let report;
    try{report=JSON.parse(stdout)}catch{throw Error('packcheck failed to run / 无法运行 packcheck')}
    if(!report.ok||report.packs?.length!==1||report.packs[0].id!==p.id){
      const errors=(report.diagnostics||[]).slice(0,6).map(x=>[x.pointer,x.message,x.hint].filter(Boolean).join(' '));
      throw Error('packcheck: '+(errors.join('\n')||'invalid quest').replaceAll(tmp,'<pack>').slice(0,1800));
    }
    return {ok:true,warnings:report.warnings||[]};
  }finally{await fs.promises.rm(root,{recursive:true,force:true})}
}

const assets=['index.html','actions.js','model.js','editor.js','assistant.js','provider.js','ai-panel.js','ai-panel.css'];
async function start({mcp=false}={}){
  let origin,session,checking=false,generating=false;
  const server=http.createServer(async(req,res)=>{
    const json=(code,data)=>{res.writeHead(code,{'Content-Type':'application/json'});res.end(JSON.stringify(data))};
    res.setHeader('Cache-Control','no-store');
    res.setHeader('X-Content-Type-Options','nosniff');
    res.setHeader('Referrer-Policy','no-referrer');
    res.setHeader('Content-Security-Policy',"default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'");
    if('http://'+req.headers.host!==origin)return json(403,{error:'Host'});
    try{
      if(req.method==='GET'){
        if(req.url==='/favicon.ico'){res.writeHead(204);res.end();return}
        const asset=req.url==='/'?'index.html':req.url.slice(1);
        if(!assets.includes(asset))return json(404,{error:'Not found'});
        const type={'.html':'text/html','.js':'text/javascript','.css':'text/css'}[path.extname(asset)];
        const data=await fs.promises.readFile(path.join(__dirname,asset));
        res.writeHead(200,{'Content-Type':type+'; charset=utf-8'});res.end(data);return;
      }
      if(req.method!=='POST'||req.headers.origin!==origin||req.headers['x-quest-editor']!=='1'||
          req.headers['content-type']!=='application/json')return json(403,{error:'Origin'});
      let size=0;
      const chunks=[];
      for await(const chunk of req){
        if((size+=chunk.length)>4194304)return json(413,{error:'Request too large'});
        chunks.push(chunk);
      }
      let data;
      try{data=JSON.parse(Buffer.concat(chunks).toString('utf8'))}catch{throw Error('Invalid JSON')}
      if(req.url==='/session')return json(200,{mcp,checker:!!checker});
      if(req.url==='/models')return json(200,{names:await provider.models(data,AbortSignal.timeout(15000))});
      if(req.url==='/sync'&&mcp)return json(200,session.sync(data));
      if(req.url==='/check'){
        if(checking)throw Error('packcheck busy');
        checking=true;
        try{return json(200,await verify(data.project))}finally{checking=false}
      }
      if(req.url==='/generate'){
        if(generating)throw Error('API busy / 正在生成');
        generating=true;
        const abort=new AbortController();
        res.on('close',()=>abort.abort());
        try{
          const signal=AbortSignal.any([abort.signal,AbortSignal.timeout(300000)]);
          const raw=await provider.generate(data,signal);
          return json(200,{raw});
        }finally{generating=false}
      }
      json(404,{error:'Not found'});
    }catch(e){
      if(!res.destroyed)json(400,{error:e.message.slice(0,2000)});
    }
  });
  await new Promise((resolve,reject)=>server.once('error',reject).listen(0,'127.0.0.1',resolve));
  origin='http://127.0.0.1:'+server.address().port;
  session=createSession(origin,verify);
  return {origin,server,session};
}

if(require.main===module){
  const mcp=process.argv.includes('--mcp');
  start({mcp}).then(({origin,server,session})=>{
    console.error('NTR Quest Editor: '+origin+'\nKeep this window open. Ctrl+C to stop.');
    if(mcp)serveStdio(session,()=>server.close());
    if(process.argv.includes('--open')){
      const command=process.platform==='win32'?'explorer.exe':process.platform==='darwin'?'open':'xdg-open';
      spawn(command,[origin],{stdio:'ignore'}).on('error',()=>console.error('Open '+origin)).unref();
    }
  }).catch(e=>{console.error(e.message);process.exitCode=1});
}
module.exports={start,verify};
