"""Original synthesized audition bank. Never overwrite imported audio."""
from pathlib import Path
import math, random, wave, array
root=Path(__file__).resolve().parent.parent/'Audio'
root.mkdir(exist_ok=True)
sr=24000
rng=random.Random(27)
def start(d):
 global samples
 samples=[0.]*int(sr*d)
def voice(at,f,d,vol=.3,slide=0,air=0,soft=.003):
 phase=0
 for i in range(int(sr*d)):
  t=i/sr
  phase+=math.tau*(f+slide*(1-t/d)**3)/sr
  env=min(1,t/soft)*(1-t/d)**2
  samples[(int(sr*at)+i)%len(samples)]+=vol*env*((1-air)*(math.sin(phase)+.12*math.sin(2*phase))+air*rng.uniform(-1,1))
def save(name):
 target=root/(name+'.wav')
 if target.exists():return
 with wave.open(str(target),'wb') as w:
  w.setparams((1,2,sr,0,'NONE','NONE'))
  w.writeframes(array.array('h',(int(30700*math.tanh(x)) for x in samples)).tobytes())
for name,notes in {
 'step':[(0,105,.12,.46,145,.15),(.027,340,.062,.14,85,.68)],
 'block':[(0,95,.19,.38,48,.35),(.05,76,.16,.2)],
 'open':[(0,440,.16),(.048,660,.24),(.08,880,.25,.15)],
 'confirm':[(0,770,.08),(.032,1155,.125)],
 'cancel':[(0,520,.1),(.05,330,.17)],
 'switch':[(0,190,.105,.5,280,.28),(.059,440,.13,.2,50,.2)],
 'push':[(0,86,.29,.32,55,.55),(.14,96,.12,.4,72,.14)],
 'pickup':[(0,988,.22),(.06,1482,.32,.23)],
 'coin':[(0,1319,.22),(.075,1976,.38,.22),(.076,1981,.24,.1)],
 'spark':[(0,1568,.23,.18),(.058,2093,.32,.14),(.12,2637,.44,.1)],
 'portal':[(0,740,.55,.28,-620,.05,.04),(.08,1108,.6,.18,-660,.03,.07)],
 'hit':[(0,67,.42,.65,290,.3),(.012,181,.19,.24,330,.6)],
 'heal':[(0,523,.35),(.09,659,.4),(.18,784,.42,.22)],
 'win':[(i*.12,f,.58,.28) for i,f in enumerate([392,494,587,784,988])],
 'lose':[(i*.15,f,.56,.3) for i,f in enumerate([330,294,247,165])],
 'use':[(0,320,.14,.25,120,.1),(.07,640,.18,.23)],
 'door':[(0,165,.12,.35,210,.2),(.08,110,.44,.44,140,.35)]
}.items():
 start(max(n[0]+n[2] for n in notes)+.005)
 for n in notes:voice(*n)
 save(name)
for index,name in enumerate(['night-line','relay']):
 beat=[.625,.5][index]
 start(beat*32)
 for i in range(32):
  rootnote=[38,34,41,36,38,34,36,33][i//4]+index*2
  hz=lambda n:440*2**((rootnote+n-69)/12)
  t=i*beat
  if i%4==0:
   for n in [12,19,26]:voice(t,hz(n),beat*5,.095,0,0,.34)
  voice(t,hz([0,12,7,12][i%4]),beat*.91,.24,0,0,.012)
  if not i%2:voice(t,53,.19,.18,95)
  if i%4==2:voice(t,160,.15,.094,0,.86)
  voice(t+beat/2,1260,.064,.052,0,.93)
  if i%8 in (0,2,3,5,7):
   k=[31,26,24,31,26,36,31,26][(i+index*3)%8]
   voice(t,hz(k),beat*1.7,.128,0,0,.018)
   voice(t+beat*.75,hz(k),beat*1.6,.04,0,0,.03)
 save(name)
