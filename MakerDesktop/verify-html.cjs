const {chromium}=require('playwright'),assert=require('assert'),fs=require('fs')
;(async()=>{const browser=await chromium.launch({channel:'chrome',args:['--enable-unsafe-swiftshader']})
try{
const p=await browser.newPage();await p.goto(require('url').pathToFileURL(require('path').resolve('../格间制作器.html')).href)
await p.setInputFiles('#open','../Audit/DesktopDemo.json')
await p.waitForFunction(()=>doc.w===10&&doc.h===6,null,{timeout:3000})
let info=await p.evaluate(()=>[doc.title,doc.cells[23].pages17.length,doc.mk17.db.length,doc.cells[28].route17.z,doc.cells[0].bg])
console.log(info);assert.deepEqual(info.slice(1,4),[3,4,1]);assert(info[4])
}finally{await browser.close()}})()
