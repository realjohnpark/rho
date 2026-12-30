"""restarts.py DIR OLD NEW KIND [n=3000] [reps=60] [hogs=4]: `rho daemon restart` in place again and again on a busy machine, lists and saves until just before. KIND old: OLD onto OLD; new: NEW onto NEW; swap: OLD onto NEW and back. How often the command fails, and what the daemon's log says then. Not a pass or fail test. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; KIND=sys.argv[4]; K=dict(n=3000,reps=60,hogs=4,near=0,idle=0); K.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[5:])}); sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
LOG=H+'/logs/daemon.log'; HG=[]; res={}
CUT={}
def found(y,w):
    """a daemon that sees its file replaced may restart by itself meanwhile: the search is then asked again on a new connection"""
    global c
    try: return y in json.dumps(c.call('rho/session/search',dict(query=w)))
    except (RuntimeError,EOFError,OSError) as e:
        n=CUT[stopping,repr(e)[:110]]=CUT.get((stopping,repr(e)[:110]),0)+1
        if n<4: time.sleep(.5); f=open(LOG,errors='replace'); f.seek(at); print(f'CUT {stopping} {repr(e)[:110]}; its log since the file was replaced:'); print(''.join('   '+l[:220]+chr(10) for l in f.read().splitlines()[-8:]),flush=True)
        c=C(); return False
def load(secs):
    stop=threading.Event(); n=[0]
    def loop(f,gap):
        cc=C()
        while not stop.is_set():
            try: f(cc)
            except Exception: pass
            n[0]+=1; stop.wait(gap)
    th=[threading.Thread(target=loop,args=a) for a in ((lambda c: c.call('rho/session/list_detailed',dict(limit=1000)),.3),(lambda c: c.call('rho/session/list_detailed',dict(limit=100)),.2),(lambda c: c.call('rho/session/rename',dict(session=S[n[0]%len(S)],title=f't{n[0]}')),.05),(lambda c: c.call('rho/session/rename',dict(session=S[n[0]%len(S)],title=f't{n[0]}')),.05))]
    [t.start() for t in th]; time.sleep(secs); stop.set(); [t.join() for t in th]
try:
    put(OLD if KIND!='new' else NEW); c=up(B); S=[new(c,f'walnut{i}') for i in range(20)]; time.sleep(3); ck(down(B)==0,'set up')
    D0=os.path.dirname(glob.glob(H+f'/sessions/*/*{S[0]}/session.jsonl')[0]); t=open(D0+'/session.jsonl').read()
    for i in range(K['n']): u=str(uuid.uuid4()); d=D0.replace(S[0],u); os.mkdir(d,0o700); open(d+'/session.jsonl','w').write(t.replace(S[0],u))
    HG=[subprocess.Popen(['/bin/sh','-c','while :; do :; done']) for _ in range(K['hogs'])]; c=up(B); time.sleep(10)
    for i in range(K['reps']):
        load(.3 if K["idle"] else 2); to={'old':OLD,'new':NEW,'swap':NEW if i%2==0 else OLD}[KIND]; stopping='f9g' if KIND=='old' or KIND=='swap' and i%2==0 else 'f10'; put(to); p0=c.call('rho/daemon/status',{})['pid']; at=os.path.getsize(LOG); a=time.time()
        if K['idle']: time.sleep(.01*(i%130))   # an idle daemon that sees its file replaced restarts by itself, once a second
        if K['near']:   # as places.py: a full page walk, a new session with a turn, searches that must find it, then the restart at once
            cur=None
            while True:
                q_=c.call('rho/session/list_detailed',dict(limit=1000,**(dict(cursor=cur) if cur else {}))); cur=q_.get('next_cursor')
                if cur is None: break
            y=new(c,f'pecan{i}x'); wait(lambda: found(y,f'pecan{i}x'),60) or bad.append(f'search did not find {i}')
            if K['near']==2: threading.Thread(target=lambda: [new(C(),f'late{i} {j}') for j in range(5)],daemon=True).start(); time.sleep(.02*(i%8))
            a=time.time()
        r=subprocess.run([B,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=300); took=time.time()-a; c=C(); p1=c.call('rho/daemon/status',{})['pid']; out=(r.stdout+r.stderr).strip()
        k=(stopping+' stops','fails: '+out[-90:] if r.returncode else 'ends well','same process' if p0==p1 else 'new process'); res.setdefault(k,[]).append(took)
        if r.returncode or p0!=p1:
            print(f'--- {i} {k} after {took:.2f} s; the daemon log of it:'); f=open(LOG,errors='replace'); f.seek(at); print(''.join(l[:300] for l in f.readlines()[:25]),flush=True)
    print('CUT searches',CUT,flush=True)
    for k,v in sorted(res.items()): print('RES',KIND,k,f'{len(v)} x, median {sorted(v)[len(v)//2]:.2f} s, longest {max(v):.2f}',flush=True)
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    [h.kill() for h in HG]
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
