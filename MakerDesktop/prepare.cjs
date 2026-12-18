const {chromium}=require('playwright'),fs=require('fs')
;(async()=>{let b=await chromium.launch({channel:'chrome',args:['--enable-unsafe-swiftshader']})
try{let p=await b.newPage();await p.goto(require('url').pathToFileURL(require('path').resolve('格间制作器.html')).href)
let pack=await p.evaluate(()=>({
 maps:[makerDemo17(),demo(2),demo(4),demo(5),demo(3)],
 tiles:keys.map(t=>({id:t,label:defs[t][0],hint:hints[t],cell:make(t),art:reference(make(t)),clip:defaultEvent(make(t))[0]?.local})),
 sheets:sheets.filter(a=>a[10]),bg:catalog14,events:Object.keys(rows16).map(id=>[rows16[id].slice(0,8).join(' '),preset16(id)]),
 page:M17.newPage(1),choice:M17.opt('新选项')
}))
// Pickup idle is a 16-column transparent sheet, not the Bangboo reward sequence.
const idleCoin='Item_Collect_Coin'
pack.sheets.push([idleCoin,'HollowTV/Screen/HollowAnimFlow/Item_Collect_Coin.png',48,13,16,122,122,196,2048,2048,true])
const coin=pack.tiles.find(t=>t.id==='coin')
coin.art=coin.cell.ref=idleCoin
for (const map of pack.maps) for(const layer of [map.cells,...(map.others||[])]) for(const c of layer) if(c.t==='coin'&&c.ref==='EventIconGetCoin') c.ref=idleCoin
require('./item-bindings.cjs')(pack)
fs.writeFileSync('MakerDesktop/library.json',JSON.stringify(pack));console.log(JSON.stringify(pack.maps[0]).slice(0,310),pack.tiles.map(x=>x.id).join(' '))
}finally{await b.close()}})()
