'use strict';
window.magelight?.on('ntrMonitor', payload => {
  let s;
  try { s = typeof payload === 'string' ? JSON.parse(payload) : payload; } catch { return; }
  if (!s || !Number.isInteger(s.level)) return;
  const box = document.querySelector('main');
  box.hidden = s.level === 0;
  const labels = s.zh ? ['异常','旅行','追踪','模拟'] : ['Alert','Travel','Trace','Simulation'];
  document.querySelector('header').textContent =
    `NTR  /  L${s.level}   ·   Cell ${s.cell}   ·   UI ${s.queue}`;
  const hints = {
    'travel.conflict': 'AI 包不匹配', 'travel.stall': '移动停滞',
    'travel.end': '旅行未正常完成', 'esp': '检查任务和旅行包',
    'perf': '主线程耗时偏高', 'save.error': '存读档异常',
    'Log write failed': '无法写入日志'
  };
  ['warning','travel','npc','stats'].forEach((key,i) => {
    const text = typeof s[key] === 'string' ? s[key].slice(0,520) : '';
    const label = s.zh && !i ? hints[text.split(':')[0]] || labels[i] : labels[i];
    document.getElementById(key).textContent = text ? `${label}  ·  ${text}` : '';
  });
});
