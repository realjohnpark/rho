"""growth.py DIR BIN KIND [steps=a,b,c]: how long a session takes to open, attach, take a prompt and ask the model, as the home grows. KIND awake: every session stays loaded; asleep: unloaded 20 s after its last use, measured once all sleep; folders: only session folders on the disk, no job records. At the first and the last step: perf and system calls of the daemon while sessions only open, and while loaded ones only take prompts. Ends its daemon."""
import sys,os,statistics; BIN,KIND=os.path.abspath(sys.argv[2]),sys.argv[3]; K=dict(a.split('=') for a in sys.argv[4:]); sys.argv=[sys.argv[0],sys.argv[1],BIN]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; k="REQ.append((al,"; assert src.count(k)==1
src=src.replace(k,"AT.update((x,time.time()) for x in re.findall(r'gr-[a-z0-9-]+-end',last) if x not in AT); REQ.append((al,").replace("[b,'daemon','run']","[b,'daemon','run','--unload-idle-after','3600s' if KIND=='awake' else '20s']"); exec(compile("AT={}\n"+src,'trial','exec'))
STEPS=[int(x) for x in K.get('steps','0,1000,2000,4000,8000').split(',')]; NUM=[0]; LK=threading.Lock(); made=[0]
def tag(): 
    with LK: NUM[0]+=1; return f'gr-{NUM[0]}-end'
ms=lambda v,p=.5: 1000*sorted(v)[min(len(v)-1,int(len(v)*p))]
def par(n,conc,f):
    err=[]; it=iter(range(n)); L=threading.Lock()
    def w():
        c=C()
        while True:
            with L: i=next(it,None)
            if i is None: break
            try: f(c)
            except Exception as e: err.append(repr(e)[:160])
        c.s.close()
    th=[threading.Thread(target=w) for _ in range(conc)]; [t.start() for t in th]; [t.join() for t in th]
    if err: print('ERRORS',len(err),err[:2],flush=True)
def one(T=None):
    def f(c):
        t=tag(); a=time.time(); s=c.call('rho/session/new',dict(cwd=WS,environment={},setup={}))['session']; b=time.time(); c.call('rho/session/attach',dict(session=s,environment={},setup={})); d=time.time(); c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=t)])); e=time.time()
        if T is not None: T.append((b-a,d-b,e-d,t,e,s))
        with LK: made[0]+=1
        c.call('rho/session/detach',dict(session=s)) if DET else None
    return f
DET=True
def meas(n):
    for conc,k in ((1,40),(20,300)):
        T=[]; par(k,conc,one(T)); wait(lambda: all(x[3] in AT for x in T),60); q=[AT[x[3]]-x[4] for x in T if x[3] in AT]
        j=len(os.listdir(H+'/daemon/jobs')); fo=sum(1 for _ in glob.iglob(H+'/sessions/*/*/')); st=open(f'/proc/{D[0].pid}/status').read()
        print(f'GROW {KIND} step {n} | {conc:2} at a time | job records {j} | session folders {fo} | MB {int(re.search(r"RssAnon:\s+(\d+)",st)[1])>>10} | open {ms([x[0] for x in T]):.1f} (p90 {ms([x[0] for x in T],.9):.1f}) | attach {ms([x[1] for x in T]):.1f} | prompt {ms([x[2] for x in T]):.1f} (p90 {ms([x[2] for x in T],.9):.1f}) | then until the model is asked {ms(q):.1f} ms',flush=True)
def busy(secs,conc,f):
    stop=time.time()+secs; n=[0]; err=[]
    def w():
        c=C()
        while time.time()<stop:
            try: f(c); n[0]+=1
            except Exception as e: err.append(repr(e)[:120]); time.sleep(.01)
        c.s.close()
    th=[threading.Thread(target=w,daemon=True) for _ in range(conc)]; [t.start() for t in th]; return th,n,err
def look(n):
    T=[]; par(200,20,one(T)); S=[x[5] for x in T]; time.sleep(2); I=[0]
    def onlyopen(c): c.call('rho/session/new',dict(cwd=WS,environment={},setup={})); 
    def onlyprompt(c):
        with LK: I[0]+=1; s=S[I[0]%len(S)]
        try: prompt(c,s,tag())
        except RuntimeError as e:
            if 'progress' not in str(e): raise
    for name,f in (('open',onlyopen),('prompt',onlyprompt)):
        th,cnt,err=busy(9,8,f); time.sleep(1.5); a=cnt[0]; r=subprocess.run(['sudo','timeout','60','strace','-f','-c','-p',str(D[0].pid),'-o',X+'/st'],timeout=70) if 0 else None
        p=subprocess.run(['sudo','perf','record','-q','-F','499','--call-graph','dwarf,16384','-p',str(D[0].pid),'-o',X+f'/perf','--','sleep','5'],capture_output=True,text=True); b=cnt[0]; [t.join() for t in th]
        print(f'PERF {KIND} step {n} only {name}: {b-a} calls in 5 s, errors {len(err)} {err[:1]}',p.stderr[-200:] if p.returncode else '',flush=True)
        for t_,a_ in (('SELF',['--no-children','-g','none']),('WITH CALLEES',['--children','-g','none'])):
            r=subprocess.run(['sudo','timeout','900','perf','report','--stdio','--no-inline','-i',X+'/perf',*a_,'--percent-limit','0.7','-F',('overhead,sym' if t_=='SELF' else 'overhead_children,sym')],capture_output=True,text=True); L_=[re.sub(r'\s+',' ',l)[:170] for l in r.stdout.splitlines() if l.strip() and l[0]!='#']; print(f'-- {t_} ({name}, step {n})'); print('\n'.join(L_[:45 if t_=='SELF' else 170]) or r.stderr[-400:],flush=True)
        subprocess.run(['sudo','rm','-f',X+'/perf']); th,cnt,err=busy(60,8,f); time.sleep(1); import collections; DBG=os.environ['DEBUGFILE']; mp=[l.split() for l in open(f'/proc/{D[0].pid}/maps') if l.rstrip().endswith(BIN)]; base=int(mp[0][0].split('-')[0],16)-int(mp[0][2],16); lo,hi=base,max(int(m[0].split('-')[1],16) for m in mp); LK_=[]; N_=0; a=time.time()
        while time.time()-a<50:
            r=subprocess.run(['sudo','timeout','30','eu-stack','-q','-p',str(D[0].pid),'-n','120'],capture_output=True,text=True,errors='replace'); N_+=1
            for b_ in re.split(r'(?m)^TID ',r.stdout)[1:]:
                pc=[int(x,16) for x in re.findall(r'(?m)^#\d+\s+0x([0-9a-f]+)',b_)]; me_=tuple(x-base-(1 if q_ else 0) for q_,x in enumerate(pc) if lo<=x<hi); out=len(pc)>0 and not lo<=pc[0]<hi
                if me_: LK_.append((out,me_))
        [t.join() for t in th]; want=sorted({x for _,m in LK_ for x in m}); r=subprocess.run(['addr2line','-a','-f','-i','-C','-e',DBG],input='\n'.join(hex(x) for x in want),capture_output=True,text=True,errors='replace'); SY={}; cur=None; ls=r.stdout.splitlines(); q_=0
        while q_<len(ls):
            if ls[q_].startswith('0x') and ' ' not in ls[q_]: cur=int(ls[q_],16); SY[cur]=[]; q_+=1
            else: SY[cur].append((re.sub(r'::h[0-9a-f]{16}$','',ls[q_]),re.sub(r'^.*/crates/','',ls[q_+1] if q_+1<len(ls) else '').split(' (')[0])); q_+=2
        inc=collections.Counter(); st_=collections.Counter(); tot=0
        for out,m in LK_:
            fr=[f_ for x in m for f_ in SY.get(x,[])]; mine=[f'{n_.split("::<")[0].replace("rho_coding_agent::","")[-90:]} {l_}' for n_,l_ in fr if l_.startswith('rho')]
            if not mine: continue
            head=' '.join(n_ for n_,_ in fr[:14]); k_='WAITS FOR A LOCK' if 'lock_contended' in head else 'IDLE' if 'Condvar' in head or 'park' in head.lower() or 'Receiver' in head and 'recv' in head else 'RUNS'
            if k_=='IDLE': continue
            tot+=1; [inc.update([(k_,x)]) for x in set(mine)]; st_[k_+' | '+' < '.join(mine[:9])]+=1
        print(f'-- STACKS ({name}, step {n}): {N_} looks, {tot} stacks at work or waiting'); [print('STACK',v,k[:880]) for k,v in st_.most_common(25)]; print('-- INCLUSIVE'); [print('INC',v,*k) for k,v in inc.most_common(60)]; sys.stdout.flush()
        th,cnt,err=busy(8,8,f); time.sleep(1); a=cnt[0]; q=subprocess.Popen(['sudo','strace','-f','-q','-c','-p',str(D[0].pid),'-o',X+'/st'],stderr=subprocess.DEVNULL); time.sleep(5); b=cnt[0]; subprocess.run(['sudo','pkill','-INT','-x','strace']); q.wait(30); [t.join() for t in th]
        print(f'-- SYSTEM CALLS ({name}, step {n}): {b-a} calls of the client'); print('\n'.join(l for l in open(X+'/st').read().splitlines()[:16]),flush=True); time.sleep(2)
try:
    c=up(BIN); s0=new(c,'gr-first-end'); time.sleep(3)
    for i,n in enumerate(STEPS):
        if KIND=='folders':
            D0=os.path.dirname(glob.glob(H+f'/sessions/*/*{s0}/session.jsonl')[0]); t=open(D0+'/session.jsonl').read(); have=sum(1 for _ in glob.iglob(H+'/sessions/*/*/'))
            for _ in range(n-have): u=str(uuid.uuid4()); d=D0.replace(s0,u); os.mkdir(d,0o700); open(d+'/session.jsonl','w').write(t.replace(s0,u))
            c.call('rho/session/list_detailed',dict(limit=1000)); time.sleep(20)
        elif n>made[0]: a=time.time(); g=n-made[0]; par(g,20,one()); print(f'opened {g} in {time.time()-a:.0f} s',flush=True)
        KIND=='awake' or time.sleep(55)
        meas(n)
        if i in (0,len(STEPS)-1): look(n)
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    if D[0]:
        try: down(BIN)
        except BaseException as e: print('stop',repr(e)[:100]); D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
