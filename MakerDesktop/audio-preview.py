"""Offline listening example from the same scene actions and bank."""
from pathlib import Path
import subprocess,json,wave,numpy as np
root=Path(__file__).resolve().parent.parent
scene=root/'事件参考/索引原声演示.json'
cfg=json.loads(scene.read_text(encoding='utf8'))['audio']
play=json.loads(subprocess.check_output([str(root/'GridScene.exe'),'play',str(scene),'R,R,R,R,R,1,R,R,R']))
assert play['won']
sr=24000
mix=np.zeros(13*sr)
def add(k,t,vol,stop=13):
 with wave.open(str(root/'Audio'/k)) as w:
  assert w.getsampwidth()==2
  data=np.frombuffer(w.readframes(w.getnframes()),dtype='<i2').astype(float).reshape(-1,w.getnchannels()).mean(axis=1)
  data=np.interp(np.arange(0,len(data),w.getframerate()/sr),np.arange(len(data)),data)
 i=int(t*sr);n=min(int(stop*sr)-i,len(data))
 mix[i:i+n]+=data[:n]*vol
add(cfg['music'],0,.24,6)
add(cfg['maps']['1'],6,.24,11.6)
for step,t in zip(play['trace'],[.7,2.3,5.1,6,7.3,8.6,10,10.8,11.6]):
 for k in step['sounds']:add(k,t,.60)
spark=json.loads((root/'MakerDesktop/sound-links.json').read_text(encoding='utf8'))['spark']
add(spark,2.3+14/24,.60)
add(spark,8.6+18/32,.60)
mix[-sr//2:]*=np.linspace(1,0,sr//2)
with wave.open(str(root/'事件参考/索引原声试听.wav'),'wb') as w:
 w.setparams((1,2,sr,0,'NONE','NONE'))
 w.writeframes(mix.clip(-32767,32767).astype('<i2').tobytes())
print('peak',max(abs(mix)),'rms',float(np.sqrt(np.mean(mix*mix))))
