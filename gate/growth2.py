"""growth2.py DIR BIN open|wake NAME steps=a,b: one binary, sessions asleep. open: how long an open takes at N sessions, the daemon's CPU per open and, with a binary that times it, the registry lock per caller and open. wake: how long a sleeping session takes to be attached and asked with N folders in its directory, CPU and file lookups per wake. Ends its daemon."""
import sys,os; HERE_=os.path.dirname(os.path.abspath(__file__)); WHAT,NAME=sys.argv[3],sys.argv[4]; sys.argv=[sys.argv[0],sys.argv[1],sys.argv[2],'asleep' if WHAT=='open' else 'folders',*sys.argv[5:]]
__file__=HERE_+'/growth.py'; g=open(__file__).read(); exec(compile(g[:g.index('def look(n)')],'growth','exec'))
LT=X+'/locktimes'; ENV['LOCK_TIMES']=LT
def cpu(): v=open(f'/proc/{D[0].pid}/stat').read().rsplit(')',1)[1].split(); return (int(v[11])+int(v[12]))*10.
def locks():
    time.sleep(1.3)
    try: return {l.split()[0]:[int(x) for x in l.split()[1:]] for l in open(LT)}
    except OSError: return {}
def opens(n):
    c=C(); q=lambda: c.call('rho/session/new',dict(cwd=WS,environment={},setup={})); [q() for _ in range(5)]; time.sleep(1)
    a=cpu(); b0=time.time(); time.sleep(5); idle=(cpu()-a)/(time.time()-b0); i0=locks(); time.sleep(3.7); i1=locks(); K_=120; a=cpu(); l0=i1; T=[]; s=time.time()
    for _ in range(K_): t=time.time(); q(); T.append(time.time()-t)
    d=time.time()-s; z=cpu()-a-idle*d; l1=locks(); print(f'G2 {NAME} open step {n} | one at a time {ms(T):.1f} (p90 {ms(T,.9):.1f}) ms | CPU {z/K_:.1f} ms per open (idle {idle:.0f} ms/s)',flush=True); tot=0
    for k in sorted(l1,key=lambda k:-(l1[k][2]-l0.get(k,[0,0,0])[2]))[:14]:
        x=[p-q_ for p,q_ in zip(l1[k],l0.get(k,[0,0,0]))]; y=[p-q_ for p,q_ in zip(i1.get(k,[0,0,0]),i0.get(k,[0,0,0]))]; w=d+1.3; h=(x[2]-y[2]*w/5.)/K_/1e6; print(f'G2LOCK {NAME} step {n} | {k:18} | {x[0]/K_:.2f} times per open | held {h:.3f} ms per open | waited {x[1]/K_/1e6:.3f} ms per open',flush=True); tot+=0 if k=='forget_ended_runs' else h
    if l1: print(f'G2LOCKSUM {NAME} step {n} | held {tot:.2f} ms per open',flush=True)
    c.s.close()
def wakes(n):
    T0=[]; par(60,10,one(T0)); S=[x[5] for x in T0]; fo=sum(1 for _ in glob.iglob(H+'/sessions/*/*/')); R=[]; Z=[]
    for _ in range(4):
        time.sleep(50); c=C(); a=cpu(); s0=time.time()
        for s in S:
            t=tag(); x=time.time(); c.call('rho/session/attach',dict(session=s,environment={},setup={})); y=time.time(); c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=t)])); w=time.time(); wait2(t); R.append((y-x,w-y,AT[t]-w,AT[t]-x)); c.call('rho/session/detach',dict(session=s))
        Z.append((cpu()-a)/len(S)); c.s.close()
    m=lambda i,p=.5: ms([r[i] for r in R],p); print(f'G2 {NAME} wake folders {fo} | wake until the model is asked {m(3):.1f} (p90 {m(3,.9):.1f}) ms | attach {m(0):.1f} (p90 {m(0,.9):.1f}) | prompt {m(1):.1f} | then asked {m(2):.1f} | CPU per wake '+' '.join(f'{z:.1f}' for z in Z)+f' ms | {len(R)} wakes',flush=True)
    time.sleep(50); q=subprocess.Popen(['sudo','strace','-f','-q','-c','-e','trace=statx,openat,newfstatat','-p',str(D[0].pid),'-o',X+'/st'],stderr=subprocess.DEVNULL); time.sleep(4); c=C()
    for s in S[:20]: t=tag(); c.call('rho/session/attach',dict(session=s,environment={},setup={})); c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=t)])); wait2(t,60)
    subprocess.run(['sudo','pkill','-INT','-x','strace']); q.wait(60); v={l.split()[-1]:int(l.split()[3])/20 for l in open(X+'/st') if l.split() and l.split()[-1] in('statx','openat')}; print(f'G2CALLS {NAME} wake folders {fo} | per wake',v,flush=True)
def wait2(t,s=30):
    e=time.time()+s
    while t not in AT:
        if time.time()>e: raise RuntimeError('the model was not asked')
        time.sleep(.0005)
try:
    c=up(BIN); s0=new(c,'gr-first-end'); time.sleep(3)
    for n in STEPS:
        if WHAT=='wake':
            D0=os.path.dirname(glob.glob(H+f'/sessions/*/*{s0}/session.jsonl')[0]); t=open(D0+'/session.jsonl').read(); have=sum(1 for _ in glob.iglob(H+'/sessions/*/*/'))
            for _ in range(n-60-have): u=str(uuid.uuid4()); d=D0.replace(s0,u); os.mkdir(d,0o700); open(d+'/session.jsonl','w').write(t.replace(s0,u))
            c.call('rho/session/list_detailed',dict(limit=1000)); time.sleep(10); wakes(n)
        else: par(max(0,n-made[0]),20,one()); time.sleep(55); opens(n); meas(n)
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    if D[0]:
        try: down(BIN)
        except BaseException as e: print('stop',repr(e)[:100]); D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
