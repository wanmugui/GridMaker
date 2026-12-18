// Motion sheets are not idle icons. Use only the chip close-up from frame 22.
module.exports = pack => {
 const chip=pack.tiles.find(t=>t.id==='chip')
 const sheet=pack.sheets.find(s=>s[0]==='EventIconHollowItemChip')
 if(!pack.sheets.some(s=>s[0]==='ChipStill'))
   pack.sheets.push(['ChipStill',sheet[1],1,1,1,166,122,1,sheet[8],sheet[9],true,293,940])
 chip.art='ChipStill'
 chip.clip=sheet[0]
 chip.hint='晶片计入出口要求。静态图取自晶片演出末帧。'
 const star={...chip,id:'hollowStar',label:'金色圆章',art:'EventIcon_HollowStar',clip:'EventStateGetStar',hint:'独立计入金色圆章，不增加金币或晶片。',cell:{...chip.cell,t:'hollowStar'}}
 const art='EventIconStory01_ActivatedCrystal'
 const page={...pack.page,name:'侵蚀结晶',text:'前方是一片侵蚀结晶。',ref:art,options:[{...pack.choice,label:'离开'}]}
 const scene={id:'erosionCrystal',label:'侵蚀结晶',hint:'空洞场景。默认仅展示，可编辑事件页。',art,cell:{...chip.cell,t:'erosionCrystal',ref:art,name:page.name,pages17:[page]}}
 pack.tiles=pack.tiles.filter(t=>![star.id,scene.id].includes(t.id))
 const custom={id:'customPickup',label:'自定拾取',art:'EventIconQuestion',clip:'EventStateGetItem',hint:'绑定数据库道具，格子图也将显示在举起动作中。',cell:{...chip.cell,t:'customPickup',ref:'EventIconQuestion',itemId:''}}
 pack.tiles=pack.tiles.filter(t=>t.id!==custom.id)
 pack.tiles.push(star,scene,custom)
}
