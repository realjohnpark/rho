"""crash.py DIR RHO TAG [gb=1 rounds=8 hogs=4 n=60 rate=12]: kill -9 while many background commands are being started, then a start. Four kinds in turn: hold = how long is the lock still held after the daemon is gone; bare = one `daemon run` at once, does it stay down; service = as our unit starts it (1 s, wait for the lock, run, again if it ends); control = the test holds the lock for 3 s, so bare must stay down and service must come up"""
import sys,os,time,threading,json,re,subprocess,fcntl,random,collections,statistics
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(gb='1',rounds='8',hogs='4',n='60',rate='12',waits='0'); O.update(dict(a.split('=') for a in sys.argv[4:])); gb,rounds,n,rate=int(O['gb']),int(O['rounds']),int(O['n']),float(O['rate']); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side; random.seed(7)
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
def calls(k): ASKED[0]+=1; return [dict(index=i,id=f'call_{k}_{i}_{ASKED[0]}',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='service',command='exec sleep 12')))) for i in range(10)]
ASKED=[0]
sub("            sp=re.search(","            br=re.search(r'BGRUN (\\d+)',last)\n            if br and q.get('tools') and q['messages'][-1]['role']!='tool':\n                ev({'role':'assistant','content':'starting. ','tool_calls':CALLS(int(br[1]))}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return\n            sp=re.search(")
sub("[web_search]","[behavior]\\npermission_mode = \"bypass\"\\n[web_search]"); sub("X=os.path.abspath(sys.argv[1]);","CALLS=None; X=os.path.abspath(sys.argv[1]);")
s=side.Side(X+'/d',B,n,n,dict(LD_PRELOAD=f'{HERE}/ballast.so {HERE}/cores.so',BALLAST=X+'/gb')); g=s.g; g['CALLS']=calls; H=g['ENV']['RHO_HOME']; LOCK=H+'/daemon/daemon.lock'; assert os.path.exists(LOCK)
open(X+'/run.sh','w').write('''lock=$1/daemon/daemon.lock
while :; do sleep 1; if [ -e "$lock" ] && ! flock -sn "$lock" true; then echo WAITED; flock -s "$lock" true; fi; "$2" daemon run; echo "ENDED rc $?"; done
''')
hog=[subprocess.Popen(['sh','-c','while :; do :; done']) for _ in range(int(O['hogs']))]; num=0; HELD=[]; BARE=collections.Counter(); SVC=[]; CT={}; NOTE=[]; HITS=[]; LEFT=[]
def answers(limit):
    t=time.time()
    while time.time()-t<limit:
        try: c=side.R(g); c.call('rho/daemon/status',{},20); return c
        except Exception: time.sleep(.05)
def gone(fd):
    a=time.time()
    while time.time()-a<120:
        try: fcntl.flock(fd,fcntl.LOCK_SH|fcntl.LOCK_NB); fcntl.flock(fd,fcntl.LOCK_UN); return time.time()-a
        except BlockingIOError: time.sleep(.0005)
    return 999
def holders():
    me=os.stat(LOCK); out=[]
    for p in filter(str.isdigit,os.listdir('/proc')):
        try:
            if int(p)!=os.getpid() and any(os.path.samestat(me,os.stat(f'/proc/{p}/fd/{f}')) for f in os.listdir(f'/proc/{p}/fd')): st=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split(); out.append((int(p),'parent '+st[1],st[0],open(f'/proc/{p}/cmdline').read().replace('\0',' ')[:70]))
        except OSError: pass
    return out
def stuck(p):
    w=collections.Counter()
    for t_ in os.listdir(f'/proc/{p}/task'):
        try: w[open(f'/proc/{p}/task/{t_}/wchan').read()]+=1
        except OSError: pass
    return f'threads {dict(w)}, has the lock file open: {holders()}, log: '+' / '.join(l[:160] for f in side.glob.glob(H+'/**/daemon*.log*',recursive=True)[:1] for l in open(f,errors='replace').read().splitlines()[-3:])
def pid_now(): return json.load(open(H+'/daemon/daemon.json'))['pid']
def bare():
    f=open(X+'/bare.out','w'); t=time.time(); p=subprocess.Popen([B,'daemon','run'],env=g['ENV'],cwd=X,stdout=f,stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,start_new_session=True)
    while time.time()-t<60:
        if p.poll() is not None: return p,None,'EXITED rc %s: %s | lock file open in %s'%(p.returncode,open(X+'/bare.out').read()[-160:].strip(),holders())
        try:
            if pid_now()==p.pid: c=side.R(g); c.call('rho/daemon/status',{},20); return p,time.time()-t,''
        except Exception: pass
        time.sleep(.05)
    why='HUNG 60 s: '+stuck(p.pid); p.kill(); p.wait(); return p,None,why
def kids(p): return [int(x) for x in subprocess.run(['pgrep','-P',str(p)],capture_output=True,text=True).stdout.split()]
def service():
    f=open(X+'/svc.out','w'); t=time.time(); p=subprocess.Popen(['bash',X+'/run.sh',H,B],env=g['ENV'],cwd=X,stdout=f,stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,start_new_session=True); c=answers(180); o=open(X+'/svc.out').read(); c or print('SERVICE DOWN',TAG,[(q,stuck(q)[:700]) for q in kids(p.pid)],flush=True); return p,(time.time()-t if c else None),o.count('WAITED'),o.count('ENDED')
D=g['D']; kinds=[k for _ in range(rounds) for k in ('hold','bare','service')]+['control bare','control service']
for r,kind in enumerate(kinds):
    c=answers(180)
    if not c: print('FAIL',TAG,r,'no daemon to begin with'); break
    pid=pid_now(); ps=[s.ids[k::12] for k in range(12)]
    def att(ks):
        for x in ks:
            try: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60)
            except Exception as e: NOTE.append(repr(e)[:90])
    s.par(att,ps); a=time.time()
    for q in ('/gb','/gb.is'):
        try: os.remove(X+q)
        except OSError: pass
    open(X+'/gb.new','w').write(str(gb)); os.rename(X+'/gb.new',X+'/gb')
    while time.time()-a<300:
        try:
            if int(open(X+'/gb.is').read() or 0)>=gb: break
        except (OSError,ValueError): pass
        time.sleep(.1)
    os.remove(X+'/gb'); before=ASKED[0]
    rss=int(re.search(r'VmRSS:\s+(\d+)',open(f'/proc/{pid}/status').read())[1])/2**20; fd=os.open(LOCK,os.O_RDWR); own=D[0] if D[0].pid==pid else None; sup=D[0] if not own else None; pf=os.pidfd_open(pid)
    if sup: os.kill(sup.pid,19)   # our unit's shell must not start one by itself
    def arm(): return subprocess.Popen([HERE+'/killer',str(pid),'1.4'],stdout=open(X+'/k.out','w'))
    def start(i):
        try: c.call('rho/session/prompt',dict(session=s.ids[i%n],environment={},content=[dict(type='text',text=f'BGRUN {i}')],queue=True),60)
        except Exception: pass
    import select
    def load():
        while not end:
            threading.Thread(target=start,args=(numb[0],),daemon=True).start(); numb[0]+=1; time.sleep(1/rate)
    end=[]; numb=[num]; lt=threading.Thread(target=load); lt.start(); time.sleep(3+random.random()*2); kl=arm(); q=select.poll(); q.register(pf,select.POLLIN); q.poll(120000); a=time.time()   # ready as soon as the daemon is gone
    end.append(1)
    if own: own.wait()
    else: os.kill(sup.pid,9); sup.wait()
    died=time.time()-a; HITS.append(None); os.close(pf); asked=ASKED[0]-before; line=f'R {TAG} {r} {kind}: {rss:.1f} GB, {asked*10} starts asked for'
    if kind=='hold': h=gone(fd); HELD.append(h*1000); line+=f', lock held {h*1000:.1f} ms more'; D[0],t,why=bare()
    elif kind=='bare' or kind=='control bare':
        if kind[0]=='c':
            fcntl.flock(fd,fcntl.LOCK_EX)
            if O['waits']=='1': threading.Timer(3,lambda f=os.dup(fd): (fcntl.flock(f,fcntl.LOCK_UN),os.close(f))).start()   # a build that waits while the recorded daemon is dead
        p,t,why=bare(); up=t is not None; line+=f', '+(f'answers after {t:.1f} s' if up else f'STAYS DOWN: {why[:900]}, lock held {gone(fd)*1000 if kind[0]!="c" else -1:.0f} ms more')
        if kind[0]=='c': CT['bare']=(up and t>2.9) if O['waits']=='1' else not up; fcntl.flock(fd,fcntl.LOCK_UN)
        else: BARE['up' if up else why.split()[0].lower()]+=1
        D[0]=p if up else bare()[0]
        if kind[0]=='c':   # beside a daemon that lives, a second one must give up at once
            t2=time.time(); q2=subprocess.run(['timeout','30',B,'daemon','run'],env=g['ENV'],cwd=X,capture_output=True,text=True,stdin=subprocess.DEVNULL); CT['second']=q2.returncode==1 and 'already running' in q2.stderr+q2.stdout and pid_now()==D[0].pid; line+=f', a second daemon beside it: rc {q2.returncode} after {time.time()-t2:.2f} s'
    else:
        if kind[0]=='c': fcntl.flock(fd,fcntl.LOCK_EX); threading.Timer(3,lambda f=os.dup(fd): (fcntl.flock(f,fcntl.LOCK_UN),os.close(f))).start()
        p,t,w,e=service(); line+=f', service answers after {t if t is None else round(t,1)} s, waited for the lock {w}, starts that ended {e}'; D[0]=p
        if kind[0]=='c': CT['service']=t is not None and w>0
        else: SVC.append((t,w,e))
    os.close(fd); lt.join(); num=numb[0]; kl.wait(70); ko=open(X+'/k.out').read().strip(); HITS[-1]='seen,' in ko; m_=re.search(r'for ([\d.]+) ms',ko); m_ and LEFT.append(float(m_[1])); print(line+' | '+ko,flush=True)
h=sorted(HELD); print(f'HELD {TAG} {gb} GB: median {statistics.median(h):.1f} longest {h[-1]:.1f} ms, over 50 ms {sum(x>50 for x in h)} of {len(h)}' if h else f'HELD {TAG} none',flush=True)
print(f'BARE {TAG} {gb} GB: exited {BARE["exited"]}, hung {BARE["hung"]}, came up {BARE["up"]} of {sum(BARE.values())}'); down=sum(t is None for t,_,_ in SVC)
print(f'SERVICE {TAG} {gb} GB: stay down {down} of {len(SVC)}, longest {max([t or 999 for t,_,_ in SVC] or [0]):.1f} s, waited for the lock {sum(w>0 for _,w,_ in SVC)}, first start ended {sum(e>0 for _,_,e in SVC)} | notes {collections.Counter(NOTE).most_common(2)}')
print(f'HIT {TAG} {gb} GB: a child was just being started at the kill in {sum(map(bool,HITS))} of {len(HITS)} rounds; it stayed that way for median {statistics.median(LEFT or [0]):.1f} longest {max(LEFT or [0]):.1f} ms'); ok=sum(map(bool,HITS))>=len(HITS)//2 and len(SVC)==rounds and sum(BARE.values())==rounds and not down and not BARE['hung'] and CT.get('bare') and CT.get('service') and CT.get('second') and (O['waits']=='0' or BARE['up']==rounds); print('CONTROL',TAG,CT); print('PASS' if ok else 'FAIL',TAG,'every start as our service does it comes up, and the check sees a held lock',flush=True)
[h_.kill() for h_ in hog]; subprocess.run(['pkill','-KILL','-f','^bash '+X]); subprocess.run(['pkill','-KILL','-f','^'+B+' ']); os._exit(0)
