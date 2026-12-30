"""drain.py DIR RHO TAG [awake=1000] [busy=0] [ms=0] [opens=0] [gitsleep=20] [hogs=0] [stacks=0] [hook=0]: one `rho daemon restart` with that many sessions awake, `busy` of them mid-answer, `opens` new sessions with a worktree under way. In place or not, and what took how long. Synthetic; ends its daemon."""
import json,sys,os,time,threading,subprocess,re,collections,shutil,glob,signal
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(awake=1000,busy=0,ms=0,opens=0,gitsleep=20,hogs=0,stacks=0,hook=0,kb=0,parts=500,mmap=0,workers=0,late=0,stall=0,kind=0,steers=0,closed=0,how=0,per=0,dur=0,early=0); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X+'/gb'); open(X+'/gb/git','w').write(f'#!/bin/sh\ncase "$*" in *"worktree add"*) [ -e {X}/slowgit ] && sleep {O["gitsleep"]};; esac\nexec /usr/bin/git "$@"\n'); os.chmod(X+'/gb/git',0o755)
import side
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
HOOK='\n[[hook]]\nid = "s"\non = "session_started"\ncommand = ["/bin/true"]\ntimeout = "5s"\n' if O['hook'] else ''
sub('\\n[web_search]\\nmode = "off"\\n','\\n[web_search]\\nmode = "off"\\n[behavior]\\ncredential_store = "file"\\npermission_mode = "bypass"\\n[mcp.servers.t]\\ntransport = "stdio"\\ncommand = "'+HERE+'/mcp"\\n')
sub("PATH='/usr/bin:/bin'","PATH="+repr(X+'/gb:/usr/bin:/bin'))
CTL=X+'/slow.ctl'; side.slow(CTL,0)
if O['kb']:
    # one big conversation, copied into every session's file while the daemon is down
    sub("D[0].wait(60); return r.returncode","D[0].wait(60); FILL(); return r.returncode")
    def fill():
        global FILLED
        if FILLED: return
        FILLED=1; fs=sorted(glob.glob(X+'/s/s-home/sessions/*/*/session.jsonl')); big=max(fs,key=os.path.getsize); idof=lambda f: re.search(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f-]{22}',os.path.basename(os.path.dirname(f)))[0]; t=open(big).read(); i=idof(big); print('big file MB %.1f'%(len(t)/1e6),'lines',t.count(chr(10)),flush=True)
        for f in fs:
            if f!=big: open(f,'w').write(t.replace(i,idof(f)))
    FILLED=0; side.FILL=fill; sub("def down(b):","import side\nFILL=lambda: side.FILL()\ndef down(b):")
    sub("content=[dict(type='text',text=text)]","content=[dict(type='text',text=text)]+([dict(type='text',text='word '*(%d*1024//%d//5)) for _ in range(%d)] if text=='first words 0' else [])"%(O['kb'],O['parts'],O['parts']))
s=side.Side(X+'/s',B,O['awake']+O['closed'],O['awake'],dict(LD_PRELOAD=HERE+'/slowflush.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_STALL=['flush','all','all'][O['kind']],SLOWFLUSH_PATH='/daemon/jobs'+(',/sessions/' if O['kind']==2 else ''),**(dict(TOKIO_WORKER_THREADS=str(O['workers'])) if O['workers'] else {}),**(dict(MALLOC_MMAP_THRESHOLD_='131072') if O['mmap'] else {}))); g=s.g; WS=g['WS']; LOG=g['H']+'/logs/daemon.log'
if HOOK: open(g['H']+'/hooks.toml','w').write(HOOK)
G=['git','-c','user.name=t','-c','user.email=t@example.invalid','-C',WS]; open(WS+'/f.txt','w').write('x\n')
for a in (['init','-q','-b','main'],['add','f.txt'],['commit','-qm','one']): subprocess.run(G+a,check=True)
def busy(ks):
    r=side.R(g)
    for x in ks: r.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn'))); r.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text='HOLDME please')]))
s.par(lambda k: busy(s.ids[:O['busy']][k::12]),range(12)); time.sleep(10)
inp=lambda: s.g['REQ'] and 0
print('RssAnon MB',int(re.search(r'RssAnon:\s+(\d+)',open(f'/proc/{s.pid}/status').read())[1])//1024,'threads',len(os.listdir(f'/proc/{s.pid}/task')),'servers',int(subprocess.run(['pgrep','-c','-P',str(s.pid)],capture_output=True,text=True).stdout),'load %.0f'%os.getloadavg()[0],flush=True)
H=[subprocess.Popen(['/bin/sh','-c','while :; do :; done']) for _ in range(O['hogs'])]
side.slow(CTL,O['ms'],(O['per'],O['dur'])); ops=[]
if O['opens']:
    open(X+'/slowgit','w').close()
    def new(i):
        t=time.time()
        try: r=side.R(g); x=r.call('rho/session/new',dict(cwd=WS,environment={},setup=dict(idle_wake='turn'),worktree=True)); ops.append((time.time()-t,'opened'))
        except Exception as e: ops.append((time.time()-t,type(e).__name__+' '+str(e)[:70]))
    [threading.Thread(target=new,args=(i,),daemon=True).start() for i in range(O['opens'])]; time.sleep(2)
late=[]; sent=collections.Counter()
if O['late']+O['steers']+O['closed']:
    # prompts begin with slow flushes, so that their turns save them; then everything the kind names hangs until `stall` seconds after the restart is asked for
    def ask(x,what):
        try:
            r=side.R(g)
            if what!='closed': r.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')))
            sent[what]+=1
            if what=='steer': r.call('rho/session/steer',dict(session=x,text='steer me'))
            else: r.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text='HOLDME late')]))
            w='answered'
        except Exception as e: w=type(e).__name__+' '+str(e)[:110]
        late.append((time.time(),what+' '+w))
    go=lambda xs,what: [threading.Thread(target=ask,args=(x,what),daemon=True).start() for x in xs]
    lc=s.ids[O['busy']:O['busy']+O['late']]; now=time.time(); O['early'] or (side.slow(CTL,1500),go(lc,'prompt'),time.sleep(7))
    side.slow(CTL,O['ms'],(time.time(),O['stall']+2)); O['early'] and go(lc,'prompt'); go(s.ids[:O['steers']],'steer'); go(s.closed,'closed'); time.sleep(2); print('sent',dict(sent),'answered before the restart',collections.Counter(w for _,w in late),flush=True)
start=os.stat(LOG).st_size if os.path.exists(LOG) else 0; T0=time.time(); utc=lambda t: time.strftime('%H:%M:%S',time.gmtime(t))+'.%03d'%(t%1*1000)
state=[]; END=[0]
def watch():
    """the kernel state of the daemon's threads, each half second"""
    P=f'/proc/{s.pid}/task'
    while not END[0]:
        c=collections.Counter()
        try:
            for i in os.listdir(P):
                try: f=open(f'{P}/{i}/stat').read(); st=f.rsplit(') ',1)[1][0]; w=open(f'{P}/{i}/wchan').read() if st!='R' else 'cpu '+open(f'{P}/{i}/comm').read().strip(); c[w]+=1
                except OSError: pass
            u=open(f'/proc/{s.pid}/stat').read().rsplit(') ',1)[1].split(); rss=int((re.search(r'RssAnon:\s+(\d+)',open(f'/proc/{s.pid}/status').read()) or [0,0])[1])//1024; state.append((time.time()-T0,rss,(int(u[11])+int(u[12]))/100,dict(c.most_common(5))))
        except OSError: break
        time.sleep(.25)
threading.Thread(target=watch,daemon=True).start()
def stacks():
    while 'stopped serving' not in open(LOG,errors='replace').read()[start:]: time.sleep(.05)
    time.sleep(O['stacks']/10); a=time.time(); q=subprocess.run(['eu-stack','-i','-n','64','-p',str(s.pid)],capture_output=True,text=True,timeout=300); open(X+'/stacks.txt','w').write(q.stdout); print(f'stacks taken in {time.time()-a:.1f} s, {len(q.stdout)} bytes',q.stderr[-200:],flush=True)
if O['stacks']: K=threading.Thread(target=stacks,daemon=True); K.start()
seen=[None]; FREE=[None]
def free():
    import fcntl
    f=os.open(g['H']+'/daemon/daemon.lock',os.O_RDWR)
    while time.time()-T0<280:
        try: fcntl.flock(f,fcntl.LOCK_SH|fcntl.LOCK_NB); FREE[0]=time.time()-T0; fcntl.flock(f,fcntl.LOCK_UN); return
        except OSError: time.sleep(.01)
if O['how']: threading.Thread(target=free,daemon=True).start()
def back():
    # from outside: when somebody asks and gets an answer from the next daemon
    while time.time()-T0<280:
        try:
            if any(w in open(LOG,errors='replace').read()[start:] for w in ('stopped serving',)):
                c=g['C'](); c.call('rho/daemon/status',{}); seen[0]=time.time()-T0; return
        except Exception: pass
        time.sleep(.2)
BK=threading.Thread(target=back,daemon=True); BK.start()
if O['how']==1:
    # as systemd does it: SIGTERM, wait, one second, start
    q0=s.pid; os.kill(q0,signal.SIGTERM); g['D'][0].wait(280); gone=time.time()-T0; time.sleep(1); g['up'](B); r=subprocess.CompletedProcess([],0,'stopped after %.1f s'%gone,'')
elif O['how']==2:
    # `rho daemon stop`, until the process is gone
    q0=s.pid; r=subprocess.run([B,'daemon','stop'],env=g['ENV'],capture_output=True,text=True,timeout=300); told=time.time()-T0; g['D'][0].wait(280); gone=time.time()-T0; time.sleep(1); g['up'](B); r=subprocess.CompletedProcess([],r.returncode,'the command came back after %.1f s, stopped after %.1f s'%(told,gone)+' '+(r.stdout+r.stderr).strip()[-150:],'')
else: r=subprocess.run([B,'daemon','restart'],env=g['ENV'],capture_output=True,text=True,timeout=300)
took=time.time()-T0; BK.join(30); print('command rc',r.returncode,'after %.1f s'%took,(r.stdout+r.stderr).strip()[-200:],flush=True)
if O['stacks']: K.join(300)
print('LOCKFREE',TAG,'how',O['how'],FREE[0] and round(FREE[0],2),flush=True); time.sleep(3); END[0]=1; side.slow(CTL,0); [h.kill() for h in H]
try: alive=open(f'/proc/{s.pid}/cmdline').read()!=''
except OSError: alive=False
t=re.sub(r'\x1b\[[0-9;]*m','',open(LOG,errors='replace').read()[start:]).splitlines(); at=lambda w: next((l[11:23] for l in t if w in l),None)
sec=lambda h: None if h is None else (int(h[:2])*3600+int(h[3:5])*60+float(h[6:]))-(lambda z: int(z[:2])*3600+int(z[3:5])*60+float(z[6:]))(at('restart requested') or utc(T0))
R={k:sec(at(w)) for k,w in dict(stopped='stopped serving',gave_up='did not save and close',listening='daemon listening',exec='re-executing the rho').items()}
if state: top=max(x[1] for x in state[:8]); print(f'GONE {TAG} how={O["how"]} memory {top} MB | below a tenth of it, or the process gone, at {next((round(x[0],1) for x in state if x[1]<top*.1),round(state[-1][0],1))} s | {(r.stdout or "").strip()[:120]}',flush=True)
c=collections.Counter(); e=collections.Counter()
for l in t:
    if 'task cancelled' in l: c[int(sec(l[11:23]))]+=1
    if 'Child exited' in l: e[int(sec(l[11:23]))]+=1
ck=lambda w: sum(w in l for l in t)
print(f'RESULT {TAG} IN PLACE {alive and R["gave_up"] is None} | stopped serving {R["stopped"]} s | drain {None if None in (R["stopped"],) else round((R["exec"] or R["gave_up"] or R["stopped"])-R["stopped"],1)} s | gave up {R["gave_up"]} | re-executed {R["exec"]} | listening {R["listening"]} | disk slow {ck("disk is slow")} | turn ends lost {ck("cannot take turn_ended")} | command {took:.1f} s',flush=True)
J=collections.Counter(); SV=0
for f in glob.glob(g['H']+'/daemon/jobs/*.json'):
    try: j=json.load(open(f)); J[json.dumps(j.get('state'))[:30]]+=1
    except Exception: J['unreadable']+=1
for x in s.ids[:O['busy']]:
    for f in glob.glob(g['H']+f'/sessions/*/*{x}/session.jsonl'): SV+='working. ' in open(f,errors='replace').read()
kind=lambda x: 'mid-answer' if x in s.ids[:O['busy']] else 'just prompted' if x in s.ids[O['busy']:O['busy']+O['late']] else 'at rest'; EX={}
for f in glob.glob(g['H']+'/daemon/jobs/*.json'):
    j=json.load(open(f)); k=(kind(j.get('session')),json.dumps(j.get('state'))); EX.setdefault(k,[0,j]); EX[k][0]+=1
for k,(n,j) in sorted(EX.items()): u=j.get('turn') or {}; print(f'STATES {TAG} {k[0]}: {n} x state {k[1]} | example turn began={u.get("began",False)} message={"yes" if u.get("message") else "no"} continues_after_restart={u.get("continues_after_restart",False)} outcome={j.get("outcome")} resume_after_restart={j.get("resume_after_restart",False)}',flush=True)
m=[re.search(r'sessions=(\d+)',l) for l in t if 'the restart interrupted turns' in l]
print(f'AFTER {TAG} next daemon answers at {seen[0] and round(seen[0],1)} s | turns under way {O["busy"]}, half answers in their transcripts {SV} | marked to go on by themselves {sum(int(x[1]) for x in m if x)} | job records {dict(J)}',flush=True)
print('servers told to stop per second',dict(sorted(c.items())),'| exited',dict(sorted(e.items())))
print('LOG',*[l[11:23]+' '+l[28:190] for l in t if 'rmcp' not in l and 'stopped' in l+'stopped' and (at('stopped serving') or '')<=l[11:23]][:14],sep='\n    ')
if ops: print('opens',len(ops),collections.Counter(re.sub(r'[0-9a-f]{8}','#',w)[:90] for _,w in ops).most_common(4),'longest %.1f'%max(q for q,_ in ops),'| asked for but never slow' if max(q for q,_ in ops)<O['gitsleep']/2 else '','| worktrees left',len(glob.glob(g['H']+'/worktrees/*')))
if sent:
    q=collections.defaultdict(list); [q[re.sub(r'[0-9a-f]{8}-[0-9a-f-]+','#',w)].append(a-T0) for a,w in list(late)]; print('LATE',dict(sent),'answered',len(late),*[f'{len(v)} {w}: {min(v):.1f} to {max(v):.1f} s' for w,v in q.items()],sep='\n    ')
last=None
for a,rss,cpu,w in state:
    if last is None or a-last>=(.25 if a<4 else 1) and a<40: last=a; print(f'  +{a:.1f} s anon {rss} MB cpu {cpu:.1f} s',w)
subprocess.run([B,'daemon','stop'],env=g['ENV'],capture_output=True,timeout=120); subprocess.run(['pkill','-KILL','-f','^'+B]); sys.stdout.flush(); os._exit(0)
