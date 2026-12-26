'use strict';
// Chat Completions transport, usable from file:// or the optional loopback bridge.
const QuestProvider=(()=>{
  function endpoint(value){
    let url;
    try{url=new URL(value)}catch{throw Error('API URL')}
    const local=['localhost','127.0.0.1','[::1]'].includes(url.hostname);
    if(url.username||url.password||url.search||url.hash||
       !(url.protocol==='https:'||local&&url.protocol==='http:'))
      throw Error('Use HTTPS or localhost. No credentials, query or fragment in API URL.');
    url.pathname=url.pathname.replace(/\/+$/,'');
    if(!url.pathname.endsWith('/chat/completions'))
      url.pathname=url.pathname.replace(/\/+$/,'')+'/chat/completions';
    return url.href;
  }
  async function request(dest,key,signal,body){
    if(typeof key!=='string'||key.length>4096||/[^\x21-\x7E]/.test(key))throw Error('Check API key / 请检查密钥');
    const headers={'Content-Type':'application/json'};
    if(key)headers.Authorization='Bearer '+key;
    const response=await fetch(dest,{method:body?'POST':'GET',headers,signal,redirect:'error',credentials:'omit',
      referrerPolicy:'no-referrer',cache:'no-store',body:JSON.stringify(body)});
    if(!response.ok){await response.body?.cancel();throw Error('API HTTP '+response.status)}
    let raw='',size=0;
    const decoder=new TextDecoder();
    for await(const chunk of response.body){
      if((size+=chunk.length)>4194304)throw Error('API response exceeds 4 MiB');
      raw+=decoder.decode(chunk,{stream:true});
    }
    try{return JSON.parse(raw+decoder.decode())}catch{throw Error('Expected JSON / 服务未返回 JSON')}
  }
  async function models({url,key=''},signal){
    const dest=endpoint(url).replace(/\/chat\/completions$/,'/models');
    const data=await request(dest,key,signal);
    const names=Array.isArray(data?.data)?data.data.map(m=>m?.id).filter(n=>typeof n==='string'&&
      n.length&&n.length<=160&&(!key||!n.includes(key))).slice(0,500):[];
    if(!names.length)throw Error('No models found / 无可用模型，请手填名称');
    return names;
  }
  async function generate({url,key='',model,messages,ollama=false},signal){
    if(typeof model!=='string'||!model.trim()||model.length>160)throw Error('Check model ID / 请检查模型名');
    const dest=endpoint(url),body={model:model.trim(),messages,stream:false};
    let result;
    if(ollama){
      const api=new URL(dest);
      if(!['127.0.0.1','localhost','[::1]'].includes(api.hostname))throw Error('Ollama: localhost only');
      const data=await request(api.origin+'/api/chat',key,signal,{...body,format:'json',think:false,options:{temperature:0.2}});
      result=data?.message?.content;
    }else{
      const data=await request(dest,key,signal,body);
      result=data?.choices?.[0]?.message?.content;
    }
    if(typeof result!=='string'||!result.trim()||key.length>=8&&result.includes(key))
      throw Error('Invalid Chat Completions response / 无有效模型回复');
    return result;
  }
  return {endpoint,generate,models};
})();
if(typeof module!=='undefined')module.exports=QuestProvider;
