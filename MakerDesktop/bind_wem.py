"""Map exact event names to decoded files. Matching by substring is deliberately avoided."""
from pathlib import Path
import json,csv
base=Path(__file__).resolve().parent
out=base.parent/'事件参考'
data=json.loads((out/'音频库.json').read_text(encoding='utf8'))
def write(p,d):p.write_text(json.dumps(d,ensure_ascii=False,indent=2),encoding='utf8')
mapping={}
def bind(target,label,name,level='事件名对应'):
 rows=[x for x in data if x['file'] and (x['event']=='Play_UI_Maze_'+name or x['wem']==name)]
 assert len(rows)==1,(target,name)
 r=rows[0]
 r.update(target=target,label=label,level=level)
 mapping[target]=r['file']
for line in """step 移动 Move
block 撞墙轻档 Bumpwall_S
switch 踩下按钮 Step_Button
push 推箱 Pushbox
coin 增加金币 Addcoin_1
door 解锁 Door_Unlock
open 事件开始 PreEvent
portal 传送短音 Teleport_1
heal 治疗 Heal
win 抵达终点 Goal
lose 体力耗尽 Feedback_Todie
key 获得钥匙 Feedback_Key_Get
trap 陷阱 Trap_Thorn
floorChange 升降换层 Switchfloor
buy 商店购买 Buy
combat 选择迎战 Combatenter
hit 受到伤害 HpDown_Low
chest 打开宝箱 Treasure_Open
vault 消耗金币 Feedback_Coin_Spend
toggle 重置开关 Feedback_ToggleSwitch
purify 减少压力 Stressdown
erosion 侵蚀结晶场景 Icon_ActivatedCrystallization
slot 抽奖 Slot_Tap""".splitlines():bind(*line.split())
for line in """pickup 通用道具 Icon_Getitem_1
confirm 通用确认 Slot_Select
spark 拾取闪光 BadgeGet
cancel 退出交互 Camera_Default_Down
use 使用道具 Feedback_ActiveItem_Token
battleHit 战斗动作 Hit_Enemy
crack 易碎地面 Feedback_GroundSubsidence
catapult 弹射 Springshot
star 金色圆章 Icon_Item
music 默认音乐·黑客活动32秒片段 1053266307
second 演示第二图·夏日活动片段 880001855""".splitlines():bind(*line.split(),'候选替代')
for k,n in [('EventStateGetCoin@15','Icon_Getcoin'),('EventStateGetKey@24','Icon_Key')]:
 bind(k,'动画候选·未叠加',n,'备选未启用')
with (out/'音频事件对应表.csv').open('w',encoding='utf-8-sig',newline='') as f:
 w=csv.writer(f);w.writerow('编辑器触发键 用途 匹配依据 类型 事件名 事件ID WEM_ID SoundBank_ID MusicTrack_ID 状态 秒数 文件名 原始文件 SHA256'.split())
 for a in sorted(data,key=lambda x:(not x.get('target'),x['kind']!='BGM',x['event'])):
  w.writerow([a.get(k,'')for k in ['target','label','level','kind','event','id','wem','bank','track','status','seconds','file','source','sha256']])
write(base/'sound-links.json',{k:v for k,v in mapping.items()if '@' not in k})
s=json.loads((out/'夜间中继站.json').read_text(encoding='utf8'))
s['title']='索引原声演示'
s['audio']={'music':mapping['music'],'maps':{'1':mapping['second']},'bgm':38,'sfx':80,'master':75}
for x in ['C','D']:
 t=s['legend'][x];t.pop('stepSound',None);t.pop('sound',None)
for o in s['legend']['C']['pages'][0]['options']:o.pop('sound',None)
s['legend']['C']['pages'][0]['options'][1]['sound']=mapping['cancel']
write(out/'索引原声演示.json',s)
print(len(mapping),len(set(mapping.values())))
