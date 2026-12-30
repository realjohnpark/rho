"""donewake.py DIR BIN TAG [n=200 rest=40 more=0]: n sessions the person is through with, half marked done, half with their last turn cancelled, and `rest` that only rest. Each has a background command that ends around a restart: a third while the daemon is away, a third 5 s after the next one answers, a third 150 s after. No client comes back. How many start a turn, and does each still get its result once with its next prompt? more: sessions awake besides"""
import sys,os,time,threading,json,collections,shutil,subprocess,glob
X=os.path.abspath(sys.argv[1]); B0=os.path.abspath(sys.argv[2]); TAG=sys.argv[3]; O=dict(n=200,rest=40,more=0); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
os.makedirs(X); OUT=X+'/o'; os.makedirs(OUT); B=X+'/rho'; shutil.copy2(B0,B); import side; ME=os.getpid(); N=O['n']; T=N+O['rest']
G=lambda k: 'done' if k<N//2 else 'cancelled' if k<N else 'resting'; WHEN=('while the daemon is away','5 s after','150 s after')
def calls(k): return [dict(index=0,id=f'call_{k}',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='task',command=f'echo $$ > {OUT}/ran-{k}; while [ ! -e {OUT}/go{k%3} ]; do sleep 0.3; [ -d {OUT} ] || exit 8; done; echo W""dwres-{ME}-0-{k}.'))))]
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub('heard(al,last)',"heard(json.dumps(q['messages']),last)")
sub("            sp=re.search(","            br=re.search(r'BGRUN (\\d+)',last)\n            if br and q.get('tools') and q['messages'][-1]['role']!='tool':\n                ev({'role':'assistant','content':'starting. ','tool_calls':CALLS(int(br[1]))}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return\n            sp=re.search(")
sub("[web_search]","[behavior]\\npermission_mode = \"bypass\"\\n[web_search]"); sub("X=os.path.abspath(sys.argv[1]);","CALLS=None; X=os.path.abspath(sys.argv[1]);")
s=side.Side(X+'/d',B,T+O['more'],T+O['more']); s.g['CALLS']=calls; H=s.g['H']; c=side.R(s.g); own=lambda k: f'Wdw-{ME}-0-{k}.'; res=lambda k: f'Wdwres-{ME}-0-{k}.'
say=lambda c,k,t: c.call('rho/session/prompt',dict(session=s.ids[k],environment={},content=[dict(type='text',text=t)]),120)
for k in range(T): say(c,k,f'{own(k)} BGRUN {k}')
a=time.time(); ran=lambda: sum(os.path.exists(f'{OUT}/ran-{k}') for k in range(T))
while ran()<T and time.time()-a<120: time.sleep(.2)
time.sleep(6)
for k in range(N//2,N): say(c,k,'HOLDME please')
time.sleep(5)
for k in range(N//2,N): c.call('rho/session/cancel',dict(session=s.ids[k]),60)
time.sleep(4)
for k in range(N//2): c.call('rho/session/mark',dict(session=s.ids[k],mark=dict(kind='done')),60)
time.sleep(4); rec=collections.Counter()
SID={x:k for k,x in enumerate(s.ids[:T])}
for f in glob.glob(H+'/daemon/jobs/*.json'):
    d=json.load(open(f)); k=SID.get(d.get('session'))
    if k is not None: rec[G(k),d['state'] if isinstance(d['state'],str) else d['state'].get('ended')]+=1
def alive():
    r=0
    for k in range(T):
        try: r+=os.path.exists(f'/proc/{int(open(f"{OUT}/ran-{k}").read())}')
        except (OSError,ValueError): pass
    return r
mk=collections.Counter(); cur=None
while True:
    r=c.call('rho/session/list_detailed',dict(limit=1000,**(dict(cursor=cur) if cur else {})),60)
    for x in r['sessions']:
        if x['session'] in SID: mk[G(SID[x['session']]),(x.get('mark') or {}).get('kind')]+=1
    cur=r.get('next_cursor')
    if not cur: break
print(f'AT {TAG} before the restart: commands alive {alive()} of {T} | records {dict(rec)} | marks {dict(mk)}',flush=True); before=dict(s.every); t0=time.time()
p=subprocess.Popen([B,'daemon','restart'],env=s.g['ENV'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True); time.sleep(.3); open(OUT+'/go0','w').close(); said=p.communicate(timeout=150)[0].strip()[-160:]
c=side.R(s.g); up=time.time(); print(f'AT {TAG} restart after {up-t0:.1f} s, exit {p.returncode}: {said} | commands alive {alive()}',flush=True); time.sleep(5); open(OUT+'/go1','w').close(); turned={}
def look():
    for k in range(T):
        if k not in turned and s.every[own(k)]>before.get(own(k),0): turned[k]=time.time()-up
while time.time()-up<150: look(); time.sleep(.5)
open(OUT+'/go2','w').close()
while time.time()-up<420: look(); time.sleep(.5)
for g in ('done','cancelled','resting'):
    for w in range(3):
        ks=[k for k in range(T) if G(k)==g and k%3==w]; v=sorted(turned[k] for k in ks if k in turned)
        print(f'TURNS {TAG} {g}, command ends {WHEN[w]}: {len(v)} of {len(ks)} started a turn'+(f', the first {v[0]:.0f} s, the last {v[-1]:.0f} s after the next daemon answers' if v else '')+f' | already with the result {sum(s.most.get(res(k),0)>0 for k in ks)}',flush=True)
v=sorted(turned.values()); q=max((sum(1 for y in v if x<=y<x+10) for x in v),default=0); print(f'BURST {TAG} most turns begun within 10 s: {q} | {len(v)} turns in all',flush=True)
for k in range(T):
    c.call('rho/session/attach',dict(session=s.ids[k],environment={},setup=dict(idle_wake='turn')),60)
    try: say(c,k,'anything new?')
    except RuntimeError as e: print('  prompt',k,str(e)[:120],flush=True)
time.sleep(25); once={g:collections.Counter(min(2,s.most.get(res(k),0)) for k in range(T) if G(k)==g) for g in ('done','cancelled','resting')}
for g,n in once.items(): print(f'RESULTS {TAG} {g}, after one prompt: once {n[1]} | twice {n[2]} | never {n[0]}',flush=True)
th=sum(G(k)!='resting' for k in turned); rs=sum(G(k)=='resting' for k in turned); bad=sum(n[0]+n[2] for n in once.values())
print('PASS' if th==0 and rs==O['rest'] and not bad else 'FAIL',TAG,f'finished sessions that started a turn {th} of {N}, resting ones {rs} of {O["rest"]}, results not once {bad}',flush=True)
subprocess.run(['timeout','90',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); shutil.rmtree(OUT,ignore_errors=True); os._exit(0)
