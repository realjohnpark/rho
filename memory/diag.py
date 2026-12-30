"""diag: a daemon that did not come back after the simulated stalls: hung, starved, or is the rig itself dead? Reads, and asks `rho daemon status`."""
import os,time,subprocess,glob,json,collections,urllib.request,threading,sys
import side
def cpu(p): v=open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split(); return (int(v[11])+int(v[12]))/100
def io(p): return {l.split(':')[0]:int(l.split(':')[1]) for l in open(f'/proc/{p}/io')}
def busy(): v=[int(x) for x in open('/proc/stat').readline().split()[1:9]]; return sum(v)-v[3]-v[4],sum(v)
X_OF=lambda g: g['X']
def run(s,B,CTL,HERE,DBG):
    g=s.g; H=g['H']; P=s.pid; say=lambda *a: print('DIAG',*a,flush=True)
    # the rig
    c=side.slow(CTL,0); say('RIG stall: delay_us %d period_us %d stall_us %d, sleeping in a slowed flush %d'%(c[1],c[8],c[9],c[5]))
    a=time.time(); r=subprocess.run([sys.executable,'-c',f"import os;p={H!r}+'/daemon/jobs/.probe';f=os.open(p,os.O_CREAT|os.O_WRONLY,0o600);os.write(f,b'x');os.fsync(f);os.close(f);os.rename(p,p+'2');os.unlink(p+'2')"],env=dict(os.environ,LD_PRELOAD=HERE+'/slowflush.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/sessions/'),timeout=200); say(f'RIG write+fsync+rename in the job folder: {time.time()-a:.2f} s, rc {r.returncode}')
    port=g['srv'].server_address[1]; a=time.time()
    try: q=urllib.request.Request(f'http://127.0.0.1:{port}/v1/chat/completions',data=json.dumps(dict(model='m',messages=[dict(role='user',content='probe')])).encode(),headers={'content-type':'application/json'}); b=urllib.request.urlopen(q,timeout=60).read(); say(f'RIG model answers in {time.time()-a:.2f} s, right: {b"ANSWERED" in b}; threads of the rig {threading.active_count()}')
    except Exception as e: say('RIG MODEL DEAD',repr(e))
    for name,q in (('daemon',P),('rig',os.getpid())):
        try:
            l=[x for x in open(f'/proc/{q}/limits') if 'Max processes' in x][0].split()[2]; print('DIAG LIMIT',name,'Max processes',l,'cgroup',open(f'/proc/{q}/cgroup').read().split(':')[2].strip()[-90:],flush=True)
        except OSError as e: print(e)
    d='/sys/fs/cgroup'+open('/proc/self/cgroup').read().split('::')[1].strip()
    while len(d)>len('/sys/fs/cgroup'): say('LIMIT',d[-60:],*[f'{k} '+open(f'{d}/pids.{k}').read().strip() for k in ('max','current','peak','events') if os.path.exists(f'{d}/pids.{k}')]); d=os.path.dirname(d)
    say('LIMIT maps of the daemon',sum(1 for _ in open(f'/proc/{P}/maps')),'of',open('/proc/sys/vm/max_map_count').read().strip(),'| "temporarily unavailable" in its log and output',sum(open(f,errors='replace').read().count('temporarily unavailable') for f in glob.glob(H+'/logs/*')+glob.glob(X_OF(g)+'/daemon.out')))
    # the daemon
    c0,i0,b0,t0=cpu(P),io(P),busy(),time.time(); time.sleep(20); c1,i1,b1=cpu(P),io(P),busy(); say(f'DAEMON over {time.time()-t0:.0f} s: CPU {c1-c0:.2f} s, written {i1["wchar"]-i0["wchar"]} bytes, read {i1["rchar"]-i0["rchar"]}; machine busy {100*(b1[0]-b0[0])/max(1,b1[1]-b0[1]):.0f} %, load {open("/proc/loadavg").read().split()[0]}, cpu.stat {open("/sys/fs/cgroup/cpu.stat").read().split()[:6] if os.path.exists("/sys/fs/cgroup/cpu.stat") else ""}')
    st=collections.Counter()
    for t in glob.glob(f'/proc/{P}/task/*'):
        try: st[(open(t+'/stat').read().rsplit(')',1)[1].split()[0],open(t+'/wchan').read())]+=1
        except OSError: pass
    say('threads by state and place',st.most_common(8))
    a=time.time()
    try: r=subprocess.run([B,'daemon','status'],env=g['ENV'],capture_output=True,text=True,timeout=60); say(f'rho daemon status: rc {r.returncode} in {time.time()-a:.1f} s: {(r.stdout+r.stderr).strip()[:200]!r}')
    except subprocess.TimeoutExpired: say('rho daemon status: NO ANSWER in 60 s')
    n=time.time(); new=[f for f in glob.glob(H+'/**/*',recursive=True) if os.path.isfile(f) and n-os.path.getmtime(f)<60]; say('files changed in the last minute',len(new),[f.replace(H,'')[:70] for f in new[:5]])
    con=collections.Counter(); hexp='%04X'%port
    for l in open(f'/proc/{P}/net/tcp').read().splitlines()[1:]:
        v=l.split()
        if v[2].endswith(':'+hexp): con[{'01':'established','02':'syn sent','08':'close wait','06':'time wait'}.get(v[3],v[3])]+=1
    say('connections to the model',dict(con))
    lost=[w for w in s.sent if w not in s.first]; J={}
    for f in glob.glob(H+'/daemon/jobs/*.json'):
        try: j=json.load(open(f)); J.setdefault(j.get('session'),[]).append(j)
        except (OSError,ValueError): pass
    where=collections.Counter(); ex={}
    for w in lost:
        x=s.where.get(w); f=glob.glob(f'{H}/sessions/*/*{x}/session.jsonl'); inf=bool(f) and w in open(f[0],errors='replace').read()[-400000:]; js=json.dumps(sorted(str(j.get('state')) for j in J.get(x,[]))); turn=any((j.get('turn') or {}).get('began') for j in J.get(x,[])); qf=any(w in open(p,errors='replace').read() for p in glob.glob(f'{H}/daemon/queues/*{x}*')); k=(f'in the session file {inf}',f'job on disk {js}',f'turn began {turn}',f'in a queue file {qf}'); where[k]+=1; ex.setdefault(k,w)
    say('ACCEPTED, NEVER ASKED',len(lost)); [say('   ',n,k) for k,n in where.most_common(12)]
    r=subprocess.run([sys.executable,HERE+'/stackdump.py',str(P),DBG,'30'],timeout=900) if DBG else None
    time.sleep(90); say('later: threads',len(os.listdir(f'/proc/{P}/task')),'lost',len([w for w in s.sent if w not in s.first]),f'CPU since {cpu(P)-c1:.2f} s')
    [say('LOG',l[:260]) for l in open(H+'/logs/daemon.log',errors='replace').read()[-9000:].splitlines()[-30:]]
