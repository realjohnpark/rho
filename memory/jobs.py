"""jobs.py DIR RHO TAG [jobs= running= talkers= watchers= secs=]: that many session jobs in the registry, `running` of them in a turn, some turns coming and going; how long lists, status, the job list and a page's first requests take. Shows 192 cores to the program."""
import sys,os,time,threading,subprocess,statistics,collections
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(jobs=5700,running=1200,talkers=80,watchers=12,secs=400,ms=200); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub('while not HOLD.wait(.3)','while not HOLD.wait(5)'); sub('timeout=90)','timeout=400)'); sub('D[0].wait(60)','D[0].wait(400)'); sub('if time.time()-t>60: raise','if time.time()-t>400: raise')
CTL=X+'/slow.ctl'; side.slow(CTL,0); t0=time.time()
s=side.Side(X+'/s',B,O['jobs'],O['running']+O['talkers'],dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,MALLOC_ARENA_MAX='64')); g=s.g; print('made in %.0f s'%(time.time()-t0),flush=True)
HOLDERS,TALK=s.ids[:O['running']],s.ids[O['running']:]
def hold(k):
    r=side.R(g)
    for x in HOLDERS[k::12]: r.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn'))); r.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text='HOLDME please')]))
    s.rs.append(r)
s.rs=[]; s.par(hold,range(12)); time.sleep(15); A=side.R(g)
def every(m,p,key):
    out=[]; p=dict(p)
    while True:
        r=A.call(m,p); out+=r[key]
        if not r.get('next_cursor') or len(out)>20000: return out
        p['cursor']=r['next_cursor']
jl=every('rho/job/list',{'finished':'include'},'jobs'); c=collections.Counter(str(j['state'].get('kind',j['state']) if isinstance(j['state'],dict) else j['state']) for j in jl); print('JOBS',TAG,len(jl),dict(c),flush=True); BUSY=max(v for k,v in c.items() if 'run' in k.lower() or 'work' in k.lower()) if any('run' in k.lower() or 'work' in k.lower() for k in c) else 0
print('PASS' if len(jl)>=O['jobs'] and BUSY>=O['running'] else 'FAIL',TAG,'the registry has',len(jl),'jobs,',BUSY,'in a turn',flush=True)
import glob
have={os.path.basename(os.path.dirname(f))[-36:] for f in glob.glob(X+'/s/s-home/sessions/*/*/session.jsonl')}; gone=[j for j in jl if j.get('session') and j['session'] not in have]; print('PASS' if jl and not gone and sum(bool(j.get('session')) for j in jl)>=O['jobs'] else 'FAIL',TAG,'jobs whose session file is missing:',len(gone),'of',len(jl),flush=True)
side.slow(CTL,O['ms']); s.PH='load'; T=O['talkers']; [threading.Thread(target=s.talk,args=('t',k,TALK[k::T],'',2),daemon=True).start() for k in range(T)]
CALLS=(('list 100','rho/session/list_detailed',dict(limit=100)),('list 1000','rho/session/list_detailed',dict(limit=1000)),('status','rho/daemon/status',{}),('job list','rho/job/list',{}),('job list, all','rho/job/list',{'finished':'include'}))
for w in range(O['watchers']): m=CALLS[w%len(CALLS)]; threading.Thread(target=s.ask,args=('other clients',m[1],m[2],.5,60),daemon=True).start()
def page():
    while not s.stop:
        t=time.time()
        try:
            c=side.R(g); q=[threading.Thread(target=c.call,args=a,daemon=True) for a in (('rho/session/list_detailed',dict(limit=1000)),('rho/job/list',dict(follow=True,finished='include')),('rho/session/background/list',{}))]; [x.start() for x in q]; [x.join() for x in q]; s.M[('load','a page: greeting and its three requests')].append(time.time()-t); c.close()
        except Exception as e: s.err['page: '+type(e).__name__+str(e)[:80]]+=1
        time.sleep(3)
threading.Thread(target=page,daemon=True).start()
for k,m,p in CALLS: threading.Thread(target=s.ask,args=(k,m,p,.4,60),daemon=True).start()
cpu=lambda: sum(int(x) for x in open(f'/proc/{s.pid}/stat').read().rsplit(') ',1)[1].split()[11:13])/os.sysconf('SC_CLK_TCK'); c0=cpu(); t1=time.time(); time.sleep(O['secs']); c1=cpu(); t2=time.time(); s.stop=True; side.slow(CTL,0); time.sleep(20); s.show(['load']); print(f'CPU {TAG} the daemon used {c1-c0:.0f} CPU seconds in {t2-t1:.0f} s, cores here {len(os.sched_getaffinity(0))}, load {os.getloadavg()[0]:.0f}'); few={k:len(s.M[('load',k)]) for k,_,_ in CALLS if len(s.M[('load',k)])<100}; print('PASS' if not few else 'FAIL',TAG,'at least 100 requests of each kind',few); import json; print('RAW',TAG,json.dumps({k:[round(x,5) for x in s.M[('load',k)]] for k in [c[0] for c in CALLS]+['a page: greeting and its three requests']})[:400000]); bad={k:v for k,v in s.err.items() if 'turn in progress' not in k}; lost=[w for w in s.sent if w not in s.first]
print(f'{"FAIL" if bad or lost else "PASS"} {TAG} prompts {len(s.sent)}, lost {len(lost)}, errors {bad}',flush=True); g['D'][0].kill(); os._exit(0)
