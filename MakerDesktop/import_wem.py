"""Decode only files explicitly exported in HollowTV_Index.csv. Keep event aliases."""
import csv,sys,subprocess,wave,hashlib,json,shutil,concurrent.futures
from pathlib import Path
root=Path(__file__).resolve().parent.parent
src=Path(sys.argv[1])
cli=root/'Audit/vgm-r2168/vgmstream-cli.exe'
out=root/'Audio'
index=src/'HollowTV_Index.csv'
shutil.copyfile(index,root/'事件参考/HollowTV_Index.csv')
def convert(row):
 event,eid,wid,file,size,bank,status,kind,track=row
 rec=dict(event=event,id=eid,wem=wid,source=file,bank=bank,status=status,kind=kind,track=track,file='')
 if not file:return rec
 p=src/file
 assert p.parent==src and p.stem.endswith('_'+wid) and p.stat().st_size==int(size),file
 wav=out/(p.stem+'.wav')
 if not wav.exists():
  tmp=wav.with_suffix('.part.wav')
  a=subprocess.run([cli,'-i','-o',tmp,p],capture_output=True)
  if a.returncode or not tmp.exists():rec.update(status='解码失败');return rec
  tmp.rename(wav)
 with wave.open(str(wav),'rb') as w:
  rec.update(file=wav.name,seconds=round(w.getnframes()/w.getframerate(),3),hz=w.getframerate(),channels=w.getnchannels(),sha256=hashlib.sha256(p.read_bytes()).hexdigest())
 return rec
with index.open(encoding='utf-8-sig') as f:rows=list(csv.reader(f))[1:]
with concurrent.futures.ThreadPoolExecutor(max_workers=5) as pool:data=list(pool.map(convert,rows))
(root/'事件参考/音频库.json').write_text(json.dumps(data,ensure_ascii=False,indent=1),encoding='utf8')
print('rows',len(data),'decoded',sum(bool(a['file']) for a in data),'distinct',len({a['sha256']for a in data if a['file']}))
print([(a['wem'],a.get('seconds'))for a in data if a['kind']=='BGM'])
