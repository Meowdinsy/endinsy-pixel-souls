"""Synthetic DS roulette integration check against an isolated Linux executable.

Usage: python3 ds/research/qa-wide-http.py /path/to/compiled/endinsy-pixel-souls
Requires free local port 17847. No game files or memory are accessed.
"""
import os,subprocess,sys,time,json,tempfile,shutil,urllib.request,pathlib
SOURCE_ROOT=pathlib.Path(__file__).resolve().parents[2]
root=pathlib.Path(tempfile.mkdtemp(prefix='eps-real-wide-'))
bin=root/'endinsy-pixel-souls';shutil.copy2(sys.argv[1],bin)
BASE='http://127.0.0.1:17847';opener=urllib.request.build_opener(urllib.request.ProxyHandler({}));checks=0
def request(path,data=None):
 req=urllib.request.Request(BASE+path,data=None if data is None else data.encode(),headers={'X-Endinsy-Local':'1','Origin':BASE,'Content-Type':'text/plain'})
 with opener.open(req,timeout=4) as r:return json.loads(r.read())
def get(game):return request('/state/'+game)
def act(game,cmd,val=''):
 st=get(game);return request('/action/'+cmd+'?game='+game+'&profile='+st['profileId'],val)
def owns_listener(p):
 # Fail closed if another process gets the port between preflight and startup.
 # Linux-only check: listener socket inode must belong to our child.
 if p.poll() is not None:return False
 try:
  sockets={line.split()[9] for line in pathlib.Path('/proc/net/tcp').read_text().splitlines()[1:] if line.split()[1]=='0100007F:45B7' and line.split()[3]=='0A'}
  return bool(sockets.intersection(link[8:-1] for fd in pathlib.Path(f'/proc/{p.pid}/fd').iterdir() for link in [os.readlink(fd)] if link.startswith('socket:[')))
 except (OSError,IndexError):return False
def start():
 p=subprocess.Popen([str(bin),'ui'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,env={**os.environ,'EPS_LANGUAGE_FILE':str(root/'lang.txt')})
 for i in range(40):
  try:
   if owns_listener(p):
    get('ds1')
    return p
  except Exception:
   if p.poll() is not None:raise RuntimeError(p.stdout.read().decode())
   time.sleep(.15)
 raise RuntimeError('No server')
def stop(p):
 if not owns_listener(p):
  if p.poll() is None:p.terminate();p.wait(timeout=6)
  return
 request('/action/stop','');p.wait(timeout=6)
import socket
with socket.socket() as check_port:
 try:check_port.bind(('127.0.0.1',17847))
 except OSError as e:raise SystemExit('Port 17847 must be free before running this isolated check') from e
p=start()
def ok(condition,label):
 global checks
 if not condition:raise AssertionError(label)
 checks+=1
try:
 ids={}
 profiles={}
 for game in ['ds1','ds3']:
  st=act(game,'character/create',game+':0\tQA '+game);ids[game]=[c['id'] for c in st['cards']]
  profiles[game]=st['profileId']
  ok(st['wideHistory']==[],'empty profile')
  # purposefully out of roster order
  seq=[ids[game][5],ids[game][1],ids[game][9]]
  for n,id in enumerate(seq):
   st=act(game,'toggle',str(id)+':1');ok(st['count']==n+1,'real flags count');ok(st['wideHistory']==seq[:n+1],'chronological wins')
  st=act(game,'toggle',str(seq[-1])+':1');ok(st['wideHistory']==seq,'idempotent')
  st=act(game,'toggle',str(seq[1])+':0');ok(st['count']==2 and st['wideHistory']==[seq[0],seq[2]],'undo/removal')
  st=act(game,'toggle',str(seq[1])+':1');ok(st['wideHistory']==[seq[0],seq[2],seq[1]],'manual remark at end')
  ok(st['wideHistoryApproximate']==False,'observed chronology exact')
  st=act(game,'show-deaths','0');ok(st['showDeaths']==False and st['wideHistory']==[seq[0],seq[2],seq[1]],'settings do not mutate history')
 expected={g:get(g)['wideHistory'] for g in ids}
 ok(expected['ds1'] != expected['ds3'],'independent games')
 stop(p);p=start()
 for game in ids:
  st=get(game);ok(st['wideHistory']==expected[game],'persistent across server restart');ok(st['count']==3,'count persistent')
  old=st['profileId'];st=act(game,'new');ok(st['count']==0 and st['wideHistory']==[] and st['profileId']!=old,'new run resets')
  st=act(game,'profile',game+':'+old);ok(st['wideHistory']==expected[game] and st['count']==3,'prior profile restored')
 for game,fixture in [('ds1','ds/research/fixtures/synthetic_log_610000004_1.txt'),('ds3','ds/research/ds3-fixtures/620000003.txt')]:
  st=act(game,'folder',str((SOURCE_ROOT / fixture).resolve()));ok(st['random'] and st['count']==0,'synthetic randomizer selected')
  groups={}
  for c in st['cards']:groups.setdefault(c['arena'],[]).append(c)
  pair=next(g for g in groups.values() if len(g)>1)
  arena=pair[0]['arena']
  st=act(game,'toggle',str(arena)+':1');ok(st['count']==1,'one arena victory in phase group')
  ok(len(set(st['wideHistory']))==len(st['wideHistory']),'phase history unique')
  if game=='ds3':ok(set(c['id'] for c in pair).issubset(st['wideHistory']),'both mapped phases observed as completed')
  st=act(game,'new');ok(st['wideHistory']==[] and st['count']==0,'new seed resets history')
 def raw(path):
  with opener.open(BASE+path,timeout=4) as response:return response.read()
 for game in ['ds1','ds3']:
  for layout in ['above','icons','stats','']:
   path='/obs?part=wide&game='+game+('&layout='+layout if layout else '')
   ok(raw(path)==(SOURCE_ROOT/'ds/web/index.html').read_bytes(),'embedded OBS HTML: '+game+'/'+layout)
 for name in ['app.js','style.css']:
  ok(raw('/'+name)==(SOURCE_ROOT/'ds/web'/name).read_bytes(),'embedded resource: '+name)
 print('ACTUAL SERVER:',checks,'assertions')
finally:
 if p.poll() is None:stop(p)
 shutil.rmtree(root)
