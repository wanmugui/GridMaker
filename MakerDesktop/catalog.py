"""Rebuild the editor, AI and reference indexes from the same local sources."""
from pathlib import Path
import csv,json,collections
here=Path(__file__).resolve().parent
root=here.parent
out=root/'事件参考'
out.mkdir(exist_ok=True)
def read(p): return p.read_text(encoding='utf-8-sig')
lib=json.loads(read(here/'library.json'))
tiles={a['id']:a for a in lib['tiles']}
fields='group id trigger requires params reads effect repeat example related'.split()
rules=[]
for line in read(here/'rules.txt').splitlines():
 if not line or line.startswith('#'):continue
 assert len(line.split('|'))==len(fields),line
 r=dict(zip(fields,line.split('|')))
 a=tiles[r['id']]
 r.update(label=a['label'],art=a.get('art',''),clip=a.get('clip',''),related=r['related'].split(','),source='编辑器规则')
 rules.append(r)
assert len(rules)==42 and set(tiles)=={r['id'] for r in rules}
names={r['id']:r['label'] for r in rules}
def table(n):
 with (root/'Audit'/n).open(encoding='utf-8-sig',newline='') as f:return list(csv.DictReader(f))
events={r['类别']+r['事件编号']:r for r in table('任务事件核对.csv')}
entities={r['实体编号']:r for r in table('实体交互核对.csv')}
people={r['主要文本事件编号（按提及频次）']:r for r in table('预言之下-14位交友角色核对表.csv')}
groups={'调查':'通用调查','交友':'关系与支援','支援':'关系与支援','交谈':'对话','机关':'联动机关','救援':'救援','战斗':'战斗','金币门':'付费门','上层':'换层','下层':'换层','交易':'交易','宝箱':'拾取','补给':'补给','抽奖':'抽奖','判定':'随机判定'}
extra={'交友':'记录本事件为好友','支援':'需好友，按好友数回血','机关':'翻转同频道开关','救援':'晶片 +1','金币门':'打开同频道开关','上层':'前往上一编号的高层地图（层号 +1）','下层':'前往低层地图（层号 −1）','判定':'随机成功额外获得 1 金币','抽奖':'随机获得 0、1、3 金币','离开':'保留事件'}
extra['上层']='前往层号 +1 的地图'
def effect(a):
 parts=[k+f'{a[f]:+d}' for k,f in [('体力','hp'),('金币','coins')] if a.get(f)]
 if a['type'] in extra:parts.append(extra[a['type']])
 return '，'.join(parts) or '仅显示结果，无数值变化'
sheets={a[0]:a for a in lib['sheets']}
def animation(k):
 a=sheets.get(k)
 return dict(id=k,frames=a[7] if a else 0,path=a[1] if a else '',present=bool(a and (root/a[1]).is_file()))
for a in rules:a['animations']=[animation(k) for k in dict.fromkeys([a['art'],a['clip']]) if k]
use={
'交友':('同一完整编号仅可交友一次','放在支援格前。复制同编号会共享好友标记。'),
'支援':('至少有一名好友','在战斗后放置，按好友总数恢复体力，不限定具体人物。'),
'机关':('与目标闸板使用相同频道','配合 gate 控制捷径。多个同频道机关会翻转同一开关。'),
'金币门':('金币够支付，设置目标频道','前置 coin，后接同频道 gate，支付后通电。'),
'战斗':('建议体力高于战斗消耗','前置 heal 或绕行路线，体力耗尽时没有战利品。'),
'交易':('金币满足所选价格','前置 coin，测试余额不足时选项是否禁用。'),
'调查':('需作者补写内容','仅用作调查点。需要线索计数时改用 normal 多页事件，设置变量后再判断。'),
'交谈':('填写对白正文','在岔路提示方向。按任务进度改变台词时使用条件事件页。'),
'救援':('可到达救援格','与需要晶片的 exit 配合，检查救援数量是否足够。'),
'判定':('保留失败后的路线','作为可选奖励，避免把随机收入设成唯一开门资金。'),
'补给':('留意体力上限','放在陷阱或战斗之后，分别测试满血和受伤状态。'),
'抽奖':('满足选项费用','提供可跳过的奖励，另设保证通关的金币来源。'),
'宝箱':('可到达宝箱','安排在支路末端，检查回访是否能重复领取。')}
for k,side in [('上层','下一张'),('下层','上一张')]:use[k]=(side+'地图存在，目标有同频道升降机或同坐标空通路','在目标地图另设返回路线，地图顺序决定方向。')
templates=[]
for _,q in lib['events']:
 id=q['id'];v=events[id];p=people.get(v['事件编号'],{})
 src=[entities[k] for k in v['同号实体或行为脚本'].split(',') if k in entities]
 kind=q['options'][0]['type']
 evidence={'AutoEvent1029':'弹窗键 CoinDoor','AutoEvent1011016':'弹窗键 HollowMapUp','AutoEvent102160103':'弹窗键 HollowMapDown'}.get(id)
 basis=evidence or ('交友核对表' if p else '文本提示' if v['文本提示'] else '实体注释' if src else '词频线索' if v['人物或高频词'] else '仅有文本键')
 r=dict(id=id,group=groups[kind],task=v['候选任务'],prefix=v['前缀'],name=q['name'],basis=basis,hint=v['文本提示'],terms=v['人物或高频词'],entities=[{k:x[k] for k in ['实体编号','注释','行为脚本','状态机','交互图集编号']} for x in src],atlas=v['交互图集编号'],keyCount=int(v['文本键数']),friendKey=p.get('交友提示文本键',''),supportKey=p.get('最终支援文本键',''),repeat=q['repeat'],trigger='踏入后选择',options=[dict(label=a['label'],kind=a['type'],effect=effect(a),clip=a['clip'],key=a['key']) for a in q['options']],art=q['ref'],enter=q['enter'],speak=q['speak'],source='通用占位' if kind=='调查' else '推定试玩规则')
 r['requires'],r['example']=use[kind]
 r['animations']=[animation(k) for k in dict.fromkeys([r['art'],r['enter'],r['speak'],*(a['clip'] for a in r['options'])]) if k]
 templates.append(r)
assert len(templates)==len(events)==994
catalog=dict(tiles=rules,events=templates)
(out/'catalog.json').write_text(json.dumps(catalog,ensure_ascii=False,separators=(',',':')),encoding='utf8')
def md(name,lines):(out/name).write_text('\n'.join(lines)+'\n',encoding='utf8')
lines=['# 格间 Maker · 事件参考','', '42 类基础格控制通行和结算。994 条任务模板绑定在普通事件格上，同一类玩法可有多条任务记录。所有效果都是编辑器规则。事件编号、文本键和实体注释来自本地表格，不代表已经还原原始对白、分支或专属动画。','', '## 常见搭配','', '- 付费门用 coin + vault。钥匙门用 key + door。远程开关用 lever + gate，门和开关设相同 channel。','- 推箱谜题用 box + plate + gate。箱子正前方必须留出可推动的落点。','- 跨图步行用 floor + route17；同图瞬移用两个同频道 portal；跨层用 lift。','- 可重复对话用 talk；一次抉择用 choice；需要变量、装备、先扣后判或多次互动时使用 normal 的多页事件。','', '## 分类目录','']
for kind in dict.fromkeys(a['group'] for a in rules):
 lines+=['### '+kind,'','|格子|编号|触发|次数|复用示例|','|---|---|---|---|---|']
 lines+=['|'+ '|'.join(a[k] for k in ('label','id','trigger','repeat','example'))+'|' for a in rules if a['group']==kind];lines+=['']
lines+=['## 任务模板分类','','按首个选项分组。复合事件的其余选项也列在各自记录中。通用调查只有可编辑的占位行为，制作正式剧情前请补充对白和结算。','']
for group in dict.fromkeys(t['group'] for t in templates):
 rows=[t for t in templates if t['group']==group];lines+=['- ['+group+' · '+str(len(rows))+'](任务-'+group+'.md)']
 page=['# 任务模板 · '+group,'','所列任务名为候选关系，图集和效果为编辑器试玩配置。实体编号、脚本编号只用于追溯。','']
 for t in rows:
  page+=['## '+t['id']+'　'+t['name'],'',t['task']+' · '+t['basis']+' · '+t['source']+' · '+('重复' if t['repeat'] else '完成后移除')+' · '+str(t['keyCount'])+' 个文本键','', '常态 '+t['art']+'　进入 '+t['enter']+'　图集编号 '+(t['atlas'] or '待核'),'']
  page+=['首选项前提 · '+t['requires'],'','复用 · '+t['example'],'']
  for x in t['entities']:page.append('- 实体 '+x['实体编号']+' '+x['注释']+'　脚本 '+x['行为脚本']+'　状态机 '+x['状态机'])
  for a in t['options']:page.append('- '+a['label']+' → '+a['effect']+'　'+a['clip']+'　'+a['key'])
  page+=['','动效 · '+'、'.join(a['id']+'（'+(str(a['frames'])+' 帧' if a['present'] else '缺文件')+'）' for a in t['animations']),'']
 md('任务-'+group+'.md',page)
lines+=['','## 基础格详解','']
for a in rules:
 lines+=['### '+a['label']+'　'+a['id'],'','- '+a['trigger']+' · '+a['repeat']+' · 前提为 '+a['requires'],'- 参数 '+a['params'],'- 读取 '+a['reads'],'- 结算 '+a['effect'],'- 示例 '+a['example'],'- 相关格 '+ '、'.join(names[k]+' ('+k+')' for k in a['related']),'- 常态 '+(a['art'] or '无独立图集')+'　动作 '+(a['clip'] or '随状态或选项变化'),'']
md('事件手册.md',lines)
print(len(rules),collections.Counter(r['group'] for r in templates))
