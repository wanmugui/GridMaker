"""Generate an original three-map integration fixture from the local roster, then replay it."""
import csv,json,subprocess,sys
from pathlib import Path

root=Path(__file__).resolve().parent.parent
cli=Path(sys.argv[1]).resolve() if len(sys.argv)>1 else root/'GridScene.exe'
out=root/'Audit/预言之下-验收'
out.mkdir(exist_ok=True)
def dump(file,obj):
    file.write_text(json.dumps(obj,ensure_ascii=False,indent=2),encoding='utf8')
def call(cmd,data,actions='',fail=''):
    p=subprocess.run([cli,cmd,'-',actions],input=json.dumps(data,ensure_ascii=False).encode(),capture_output=True,timeout=30)
    if fail:
        assert p.returncode and fail in (p.stderr+p.stdout).decode(),(actions,fail,p.stderr,p.stdout[:200])
        return
    assert not p.returncode,(actions,(p.stderr+p.stdout).decode()[:400])
    return json.loads(p.stdout)
def cond(k,n=1,op='ge'):
    return dict(key=k,op=op,n=n)
def setv(k,n=1,op='set'):
    return cond(k,n,op)
def choice(label,**kw):
    return dict(label=label,**kw)
def page(name,text,*ops,**kw):
    return dict(name=name,text=text,options=ops,**kw)
def cell(*pages):
    return dict(id='normal',pages=pages)
with (root/'Audit/预言之下-14位交友角色核对表.csv').open(encoding='utf-8-sig') as f:
    actors=[dict(id='AutoEvent'+a['主要文本事件编号（按提及频次）'],name=a['角色名']) for a in csv.DictReader(f)]
assert len(actors)==14
ids=[a['id'] for a in actors]
aliases=['AutoEvent102070122','AutoEvent102070126','AutoEvent102070134']
actors.extend(dict(id=k,name='待核对 '+k[-3:],count=False) for k in aliases)
db=[dict(id='d1',kind='sw',name='已处理封锁',init=0),dict(id='d2',kind='sw',name='击败守卫',init=0),dict(id='d3',kind='item',name='爆破包',init=1),dict(id='d4',kind='gear',name='护腕',slot='手部',init=1),dict(id='d5',kind='var',name='路线',init=0)]
goals=[dict(id='entry',name='打开封锁',when=[cond('d1')]),dict(id='boss',name='击败守卫',when=[cond('d2')]),dict(id='all',name='全员出战',optional=True,when=[cond('support:'+k) for k in ids])]
quest=dict(actors=actors,seed=107,levelXp=10,initial=dict(hp=8,max=8,attack=2,defense=0,points=1),
    common=[dict(id='open',name='解除封锁',when=[cond('d1',0,'eq')],do=[setv('d1')])],
    goals=goals,endings=[dict(id='full',name='并肩抵达',when=goals[-1]['when']),
    dict(id='solo',name='独自归航',when=[cond('friends',0,'eq')]),dict(id='team',name='同行者',when=[cond('friends')])])
leave=choice('继续前进')
legend={
 'p':cell(page('准备','将起始点数用于哪项能力？',
     *[choice(t,do=[setv('points',1,'sub'),setv(k,1,'add')]) for k,t in [('attack','提升攻击'),('defense','提升防御')]],when=[cond('points')])),
 'a':cell(page('封锁线','装备护腕可以交涉。也可以战斗，或用爆破包开侧路。',
    choice('正面突破',enemy=dict(hp=5,attack=2,xp=10),clip='EventStateBattle',common='open',do=[setv('d5',1)],terrain=[dict(z=1,x=4,y=2)]),
    choice('炸开南侧通道',common='open',do=[setv('d3',1,'sub'),setv('d5',2)],terrain=[dict(z=1,x=3,y=3)]),
    choice('出示护腕',when=[cond('d4',2,'eq')],common='open',do=[setv('d5',3)],terrain=[dict(z=1,x=4,y=2)]),
    when=[cond('d1',0,'eq')]),
    page('已放行','通道已打开。',leave,when=[cond('d1')])),
 'u':cell(page('联络台','呼叫已经加入的同伴？',choice('集合',type='支援',result='名单已确认'),leave)),
 'v':cell(page('守卫','攻击不足可先返回联络台。',choice('应战',enemy=dict(hp=9,attack=3,xp=10,limit=5),clip='EventStateBattle',do=[setv('d2')],yes=2),
    choice('强行突围',enemy=dict(hp=100,attack=20,limit=1),clip='EventStateBattle',do=[setv('d2')]),leave,when=[cond('d2',0,'eq')]),
    page('通道恢复','出口已解锁。',leave,trigger='jump'))}
for sym,a in zip('bcdefghijklmno',actors):
    legend[sym]=dict(id=a['id'],text='信号接通。邀请我加入行动吗？',options=[
        choice('邀请同行',type='交友',result=a['name']+' 已加入',clip='EventStatePlayerOn_Event'),
        choice('暂别',type='离开')])
def rows(*lines):
    return ['#'*17]+[line.ljust(17,'#') for line in lines]+['#'*17]
spec=dict(title='信号接力 · 角色与结局验收',db=db,quest=quest,legend=legend,
    maps=[dict(name='封锁区',rows=rows('Spa#..','###..')),dict(name='联络走廊',rows=rows('.bcdefghijklmno.','')),dict(name='出口站',rows=rows('.uvE',''))],
    links=[dict(mode='walk',**{'from':[1,6,2],'to':[2,1,2]}),dict(mode='portal',**{'from':[2,16,2],'to':[3,1,2]})])
dump(out/'信号接力.scene.json',spec)
path=out/'信号接力.grid.json'
import tempfile
with tempfile.TemporaryDirectory(dir=out) as folder:
    tmp=Path(folder)/'build.json'
    call('build',spec,str(tmp))
    doc=json.loads(tmp.read_text(encoding='utf8'))
    call('check',doc)
    tmp.replace(path)
fight='R,1,R,1,R,R,R'
detour='R,1,R,2,D,R,R,U,R'
gear='use:d4,R,1,R,3,R,R,R'
def route(prefix,n):
    return prefix+(',R,1'*n)+(',R,2'*(14-n))+',R,R,'+('1' if n else '2')+',R'
results={}
for name,prefix,n,end in [('全员',fight,14,'full'),('绕路',detour,0,'solo'),('装备交涉',gear,1,'team'),('缺席一人',fight,13,'team'),('回访',fight.replace('R,1,R,1,','R,1,R,1,L,2,R,1,'),14,'full')]:
    actions=route(prefix,n)+',1,1,R'
    r=call('play',doc,actions)
    assert r['won'] and r['ending_id']==end and r['stats'].get('supporters',0)==n,(name,r['stats'],r['ending_id'])
    assert r['stats']['d2']==1 and r['stats']['level']>=2
    results[name]=dict(actions=actions,ending=end,supporters=n,stats=r['stats'])
full=route(fight,14)
for suffix in [',SAVE,1,LOAD,1,1,R',',1,BACK,1,1,R',',2,BACK,1,1,R']:
    assert call('play',doc,full+suffix)['stats']==results['全员']['stats']
lost=call('play',doc,full+',2')
assert not lost['won'] and not lost['ending_id'] and lost['stats']['d2']==0 and lost['stats']['hp']==0
call('play',doc,full+',3,R','受阻')
call('play',doc,'R,1,R,3','条件未满足')
dump(out/'路线验收.json',results)
print('PASS',list(results),'快存、读档、回溯、战败、跳关拦截、装备限制')
