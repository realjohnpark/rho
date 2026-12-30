"""memory.py DIR RHO TAG [awake= talkers= kb= parts= secs= rest= after= arenas= ms= period= stall=]: large conversations, many prompting; memory, arena heaps and threads at the peak and after. arenas=N sets MALLOC_ARENA_MAX, 0 leaves the choice to the program."""
import sys,os,time,threading,subprocess,re,glob,statistics
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(awake=900,talkers=800,kb=800,parts=4000,secs=780,rest=15,after=300,arenas=0,ms=200,period=260,stall=180); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub("D[0].wait(60); return r.returncode","D[0].wait(60); FILL(); return r.returncode"); sub("def down(b):","import side\nFILL=lambda: side.FILL()\ndef down(b):")
sub("content=[dict(type='text',text=text)]","content=[dict(type='text',text=text)]+([dict(type='text',text='word '*(%d*1024//%d//5)) for _ in range(%d)] if text=='first words 0' else [])"%(O['kb'],O['parts'],O['parts']))
FILLED=[0]
def fill():
    if FILLED[0]: return
    FILLED[0]=1; fs=sorted(glob.glob(X+'/s/s-home/sessions/*/*/session.jsonl')); big=max(fs,key=os.path.getsize); idof=lambda f: re.search(r'[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f-]{22}',os.path.basename(os.path.dirname(f)))[0]; t=open(big).read(); i=idof(big); print('conversation MB %.2f, sessions %d'%(len(t)/1e6,len(fs)),flush=True)
    for f in fs:
        if f!=big: open(f,'w').write(t.replace(i,idof(f)))
side.FILL=fill; CTL=X+'/slow.ctl'; side.slow(CTL,0)
env=dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/sessions/')
if O['arenas']: env['MALLOC_ARENA_MAX']=str(O['arenas'])
import json,signal; T0=time.time(); PH=['set-up']; M=[]; TH={}; s=None
def mems():
    for ph in ('rest','prompting','after'):
        v=[m for m in list(M) if m[0]==ph]
        if v: print(f'MEM {TAG} | {ph} | threads most {TH.get(ph)}, last {v[-1][1]} | RssAnon MB most {max(m[2] for m in v)}, last {v[-1][2]} | arena heaps most {max(m[3] for m in v)}, last {v[-1][3]} | in them MB most {max(m[4] for m in v)}, last {v[-1][4]}',flush=True)
def asked(): return (len(s.sent),sum(w not in s.first for w in list(s.sent))) if s else (0,0)
def minute():   # numbers as they come: a run that is cut off has still said something
    while PH[0]!='end':
        time.sleep(60)
        try: n=len(glob.glob(X+'/s/s-home/sessions/*/*/session.jsonl')); print(f'NOW {TAG} {time.time()-T0:.0f} s | {PH[0]} | sessions {n} | threads, RssAnon MB, heaps, in them MB {M[-1][1:] if M else None} | accepted, not yet asked {asked()}',flush=True)
        except Exception as e: print('NOW',TAG,repr(e)[:100],flush=True)
def cut(*_):
    print(f'CUT {TAG} by the time limit after {time.time()-T0:.0f} s in phase {PH[0]}; accepted, not yet asked {asked()}',flush=True); mems(); sys.stdout.flush(); os._exit(3)
def stray(*_):   # only the limit below ends the run: a TERM from elsewhere is written down
    print(f'STRAY TERM {TAG} after {time.time()-T0:.0f} s in phase {PH[0]}, parent {os.getppid()}, newest processes here:',flush=True); os.system("ps -eo pid,ppid,etimes,args --sort=etimes | cut -c1-140 | head -8")
if os.environ.get('LIMIT'): signal.signal(signal.SIGALRM,cut); signal.alarm(int(os.environ['LIMIT'])); signal.signal(signal.SIGTERM,stray)
else: signal.signal(signal.SIGTERM,cut)
threading.Thread(target=minute,daemon=True).start()
s=side.Side(X+'/s',B,O['awake'],O['awake'],env); PH[0]='rest'
def look():
    st=dict(l.split(':',1) for l in open(f'/proc/{s.pid}/status')); th=int(st['Threads']); rss=int(st['RssAnon'].split()[0])>>10; heaps=ar=0; on=False
    for l in open(f'/proc/{s.pid}/smaps'):
        m=re.match(r'([0-9a-f]+)-([0-9a-f]+) (\S+) \S+ \S+ (\d+)\s*(.*)$',l)
        if m: on=m[3]=='rw-p' and m[4]=='0' and not m[5] and int(m[1],16)%(64<<20)==0 and int(m[2],16)-int(m[1],16)<=64<<20; heaps+=on
        elif on and l.startswith('Rss:'): ar+=int(l.split()[1])
    return PH[0],th,rss,heaps,ar>>10
def sample():
    while PH[0]!='end':
        try: M.append(look())
        except OSError: return
        time.sleep(5)
threading.Thread(target=sample,daemon=True).start()
def threads():
    while PH[0]!='end':
        try: TH[PH[0]]=max(TH.get(PH[0],0),len(os.listdir(f'/proc/{s.pid}/task')))
        except OSError: return
        time.sleep(.5)
threading.Thread(target=threads,daemon=True).start(); time.sleep(20)
import diag; CP=[diag.cpu(s.pid)]; PH[0]=s.PH='prompting'; side.slow(CTL,O['ms'],(O['period'],O['stall'])); T=O['talkers']; [threading.Thread(target=s.talk,args=('t',k,s.ids[k::T],'',O['rest']),daemon=True).start() for k in range(T)]; time.sleep(O['secs'])
s.stop=True; side.slow(CTL,0); CP.append(diag.cpu(s.pid)); PH[0]=s.PH='after'; t0=time.time(); early=None
while time.time()-t0<max(O['after'],900):
    time.sleep(2); left=sum(w not in s.first for w in list(s.sent)); th=len(os.listdir(f'/proc/{s.pid}/task'))
    if early is None and time.time()-t0>=O['after']: early=(left,th); print(f'AT {O["after"]} s {TAG}: not yet asked {left}, threads {th}, CPU so far {diag.cpu(s.pid)-CP[1]:.1f} s',flush=True)
    if early and not left and th<400: break
print(f'BACK {TAG} after at most {time.time()-t0:.0f} s' if not left and th<400 else f'NOT BACK {TAG} after {time.time()-t0:.0f} s',flush=True)
lost=[w for w in s.sent if w not in s.first]; PH[0]='end'
def failed_turns():   # words whose turn ended visibly at the model, with the word kept in the transcript: Rho gave up after its retries. All else that was not asked was left lying
    J={}; o=set()
    for f in glob.glob(X+'/s/s-home/daemon/jobs/*.json'):
        try: j=json.load(open(f)); J.setdefault(j.get('session'),[]).append(json.dumps(j.get('state')))
        except (OSError,ValueError): pass
    for w in lost:
        x=s.where.get(w); f=glob.glob(f'{X}/s/s-home/sessions/*/*{x}/session.jsonl')
        if f and w in open(f[0],errors='replace').read() and any('failed' in j and 'provider' in j for j in J.get(x,[])): o.add(w)
    return o
GAVE=failed_turns(); LEFT=[w for w in lost if w not in GAVE]; print(f'NOT ASKED {TAG}: {len(lost)} of {len(s.sent)}, turn failed at the model {len(GAVE)}, LEFT LYING {len(LEFT)} {[(w,s.where.get(w)) for w in LEFT[:5]]}',flush=True)
rp=sorted(ms for _,ms in side.RETRY); wt=sorted(s.first[w]-s.sent[w] for w in s.sent if w in s.first)
if wt: print(f'LATE {TAG} | from accepted to asked: median {wt[len(wt)//2]:.0f} s, p99 {wt[int(len(wt)*.99)]:.0f} s, slowest {wt[-1]:.0f} s | failed model calls asked again {len(rp)}, longest pause {rp[-1]/1000 if rp else 0:.0f} s, still to come at the end of the stalls {sum(a>t0-300 for a,_ in side.RETRY)}',flush=True)
CP.append(diag.cpu(s.pid)); print(f'CPU {TAG} while prompting {CP[1]-CP[0]:.0f} s of {O["secs"]} s, after that {CP[2]-CP[1]:.1f} s',flush=True); late=len(os.listdir(f'/proc/{s.pid}/task'))
print('VERDICT',TAG,'CAME BACK' if not lost and late<400 else 'DID NOT COME BACK','threads',late,'accepted',len(s.sent),'lost',len(lost),flush=True)
if lost or late>=400 or os.environ.get('FORCE'):
    try: diag.run(s,B,CTL,HERE,os.environ.get('DBGF'))
    except BaseException as e: import traceback; traceback.print_exc()
R={ph:[m for m in M if m[0]==ph] for ph in ('rest','prompting','after')}; mems()
s.show(['prompting']); print('CURVE',TAG,[(m[1],m[2],m[3]) for m in R['prompting']][::6])
bad={k:v for k,v in s.err.items() if 'turn in progress' not in k}; print(f'{"FAIL" if LEFT or bad else "PASS"} {TAG} prompts accepted {len(s.sent)}, turn failed at the model {len(GAVE)}, left lying {len(LEFT)}, errors',dict(s.err)); print('PASS' if TH['prompting']>1000 else 'FAIL',TAG,'over 1000 threads:',TH['prompting'])
a=time.time(); r=subprocess.run(['timeout','120',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); print('STOP rc',r.returncode,f'{time.time()-a:.1f} s',(r.stderr or r.stdout).decode(errors='replace').strip()[-300:].replace('\n',' / '),'| still alive',os.path.exists(f'/proc/{s.pid}'),flush=True); subprocess.run(['pkill','-KILL','-f','^'+B]); sys.stdout.flush(); os._exit(0)
