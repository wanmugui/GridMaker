import json,csv,collections,re
from pathlib import Path
import os,subprocess
os.chdir(Path(__file__).resolve().parents[1])
out=Path('Audit/预言之下-验收')
out.mkdir(exist_ok=True)
read=lambda p:list(csv.DictReader(Path(p).open(encoding='utf-8-sig')))
friends=read('Audit/预言之下-14位交友角色核对表.csv')
events={a['id']:a for a in json.loads(Path('事件参考/catalog.json').read_text(encoding='utf8'))['events'] if '预言之下' in a['task']}
lib=json.loads(Path('MakerDesktop/library.json').read_text(encoding='utf8'))
templates={a[1]['id']:a[1] for a in lib['events'] if a[1]['id'] in events}

roster={'AutoEvent'+r['主要文本事件编号（按提及频次）']:r['角色名'] for r in friends}
def choice(k,t):
    return str(next(i for i,o in enumerate(templates[k]['options'],1) if o['type']==t))
possible=[k for k,v in templates.items() if any(o['type']=='交友' for o in v['options'])]
with (out/'事件覆盖.csv').open('w',encoding='utf-8-sig',newline='') as f:
    w=csv.writer(f)
    w.writerow('事件 分类 名称 文本键数 名单角色 图标 入场 对话动画 正文 选项 条件数 跳转数'.split())
    for k,a in events.items():
        v=templates[k]
        ops=v['options']
        w.writerow([k,a['group'],v['name'],a['keyCount'],roster.get(k,''),v['ref'],v['enter'],v['speak'],v['text'],' / '.join(o['label'] for o in ops),sum(bool(o.get('when')) for o in ops),sum(bool(o.get('next')) for o in ops)])
runs={}
def probe(title,ids,actions):
    chars='abcdefghijklmnopq'[:len(ids)]
    row='S'+chars
    end=len(row)==18
    if not end: row+='E'
    wall='#'*len(row)
    spec=dict(title=title,legend=dict(zip(chars,ids)),maps=[dict(name='验证走廊',rows=[wall,row,wall[:-1]+'E' if end else wall])])
    seq=','.join(actions+['D' if end else 'R'])
    p=subprocess.run(['./GridScene.exe','play','-',seq],input=json.dumps(spec,ensure_ascii=False).encode(),capture_output=True,timeout=20)
    result=json.loads(p.stdout) if not p.returncode else dict(error=(p.stderr or p.stdout).decode().strip())
    stats=result.get('stats',{})
    missing=[v for k,v in roster.items() if not stats.get('friend:'+k)] if 'stats' in result else None
    runs[title]=dict(scene=spec,actions=seq,missing=missing,result=result)
    print(title,stats.get('friends',0) if missing is not None else '-',len(missing) if missing is not None else '-',result.get('won'),str(result.get('error',''))[:100])
def route(title,ids,skip=False,support=True):
    actions=[]
    for k in ids:
        actions+=['R',choice(k,'离开' if skip else '交友')]
    if support:
        k='AutoEvent102070105'
        ids=ids+[k]
        actions+=['R',choice(k,'离开' if skip else '支援')]
    probe(title,ids,actions)
r=list(roster)
extra=next(k for k in possible if k not in roster)
route('全部名单',r)
route('缺一人',r[:-1])
route('缺一人加候选',r[:-1]+[extra])
route('仅候选',[extra])
route('仅一人',r[:1])
route('无人支援',[])
route('全选离开',r,True)
route('重复交友',r[:1]*2)
route('全部候选',possible,support=False)
for key in ['friends','friend:'+r[0],'hp']:
    probe('条件 '+key,[dict(id='normal',pages=[dict(when=[dict(key=key,op='ge',n=1)],options=[dict(label='通过')])])],['R']+(['1'] if key=='hp' else []))
(out/'新版实测.json').write_text(json.dumps(runs,ensure_ascii=False,indent=2),encoding='utf8')

for case,count in [('全部名单',14),('缺一人',13),('缺一人加候选',13),('仅一人',1),('全部候选',14)]:
    assert runs[case]['result']['stats']['friends']==count,case
for case in ['仅候选','无人支援','重复交友']:
    assert '条件未满足' in runs[case]['result'].get('error',''),case
for case,row in runs.items():
    if case.startswith('条件 '):
        assert row['result'].get('won'),case
assert runs['全选离开']['result']['ending_id']=='exit'
print('PASS 12 个关系与默认出口用例')
