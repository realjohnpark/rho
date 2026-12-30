"""memload.py DIR RHO TAG [n=150 kb=8000 parts=40000 talkers=20 secs=240 quiet=120 closed=420]: large chats are opened, some work, all rest, all are closed; then all once more. Daemon memory at each step, per byte of loaded transcript, and what it gives back"""
import sys,os,time,threading,glob,re
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(n=150,kb=8000,parts=40000,talkers=20,secs=240,quiet=120,closed=420); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub("D[0].wait(60); return r.returncode","D[0].wait(60); FILL(); return r.returncode"); sub("def down(b):","import side\nFILL=lambda: side.FILL()\ndef down(b):")
sub("content=[dict(type='text',text=text)]","content=[dict(type='text',text=text)]+([dict(type='text',text='word '*(%d*1024//%d//5)) for _ in range(%d)] if text=='first words 0' else [])"%(O['kb'],O['parts'],O['parts']))
idof=lambda f: re.search(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f-]{22}',os.path.basename(os.path.dirname(f)))[0]; FS=[]; files=lambda: sorted(glob.glob(X+'/s/s-home/sessions/*/*/session.jsonl'))
def fill():
    if FS: return
    fs=files(); big=max(fs,key=os.path.getsize); t=open(big).read(); i=idof(big); FS.extend(fs)
    for f in fs:
        if f!=big: open(f,'w').write(t.replace(i,idof(f)))
side.FILL=fill; s=side.Side(X+'/s',B,O['n'],0,dict(LD_PRELOAD=f'{HERE}/cores.so')); ids=[idof(f) for f in FS]; s.ids=ids; size=lambda: sum(os.path.getsize(f) for f in FS); print('SIZE',TAG,f'{len(FS)} chats, {size()/2**30:.2f} GB of transcripts',flush=True); BASE=[None]; OUT={}; PEAK=[0]; stop=[]
def rss():
    d=dict(l.split(':',1) for l in open(f'/proc/{s.pid}/status')); return int(d['RssAnon'].split()[0])/1024,int(d['Threads'])
def watch():
    while not stop:
        try: PEAK[0]=max(PEAK[0],rss()[0])
        except OSError: return
        time.sleep(.5)
threading.Thread(target=watch,daemon=True).start()
ALL=[]; R0=side.R
class Kept(R0):
    def __init__(s_,g): R0.__init__(s_,g); ALL.append(s_)
side.R=Kept
def loaded():   # what the daemon's log says it unloaded so far, and the machine's memory
    n=sum(l.count('unloaded idle session') for f in glob.glob(X+'/s/s-home/logs/daemon.log*') for l in open(f,errors='replace')); m={l.split(':')[0]:int(l.split()[1])>>10 for l in open('/proc/meminfo')}; return f'chats unloaded so far {n}, connections open {sum(not c.dead for c in ALL)}, machine free {m["MemAvailable"]} MB, swapped {m["SwapTotal"]-m["SwapFree"]} MB'
def at(k,what):
    m,t=rss(); b=size(); BASE[0]=BASE[0] or m; OUT[k]=m; print(f'MEM {TAG} | {k} {what} | RssAnon {m:.0f} MB, most since the last line {PEAK[0]:.0f} MB, above the start {m-BASE[0]:.0f} MB = {(m-BASE[0])*2**20/b:.2f} bytes per byte of transcript | threads {t} | {loaded()}',flush=True); PEAK[0]=m
time.sleep(20); at('0','started, nothing open')
for rnd in (1,2):
    cs=[side.R(s.g) for _ in range(12)]; t=time.time(); bad=[]
    def op(k):
        for x in ids[k::12]:
            try: cs[k].call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),300)
            except Exception as e: bad.append(repr(e)[:100])
    s.par(op,range(12)); took=time.time()-t; time.sleep(20); at(f'{rnd}a',f'all opened in {took:.0f} s, errors {len(bad)} {bad[:1]}')
    s.stop=False; s.PH=f'work{rnd}'; th=[threading.Thread(target=s.talk,args=(f'r{rnd}',k,ids[k::O['talkers']],'',3),daemon=True) for k in range(O['talkers'])]; [x.start() for x in th]; time.sleep(O['secs']); s.stop=True; [x.join(200) for x in th]; at(f'{rnd}b',f'after {O["secs"]} s of work, {len(s.sent)} prompts so far')
    time.sleep(O['quiet']); at(f'{rnd}c',f'{O["quiet"]} s idle, all still open'); [c.close() for c in list(ALL)]; ALL.clear(); t=time.time()
    if rnd==1: s.hold.close()
    for w in (60,150,300,O['closed']): time.sleep(max(0,t+w-time.time())); at(f'{rnd}d{w}',f'{w} s after all were closed')
lost=[w for w in s.sent if w not in s.first]; s.show(('work1','work2')); stop.append(1); f=f'{rnd}d{O["closed"]}'; print(f'SUM {TAG} open {OUT["1a"]:.0f}, after work {OUT["1b"]:.0f}, closed {OUT["1d"+str(O["closed"])]:.0f}, open again {OUT["2a"]:.0f}, after work {OUT["2b"]:.0f}, closed {OUT[f]:.0f} MB; given back after closing {100*(1-(OUT[f]-BASE[0])/max(1,OUT["2b"]-BASE[0])):.0f} % | prompts {len(s.sent)}, never asked {len(lost)}, errors {dict(s.err)}',flush=True)
import subprocess; subprocess.run(['timeout','90',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); os._exit(0)
