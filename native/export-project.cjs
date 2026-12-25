'use strict';
const fs=require('node:fs');
const model=require('../tools/quest-editor/model.js');
const [file,out]=process.argv.slice(2);
fs.writeFileSync(out,model.zip(model.load(fs.readFileSync(file,'utf8'))),{flag:'wx'});
