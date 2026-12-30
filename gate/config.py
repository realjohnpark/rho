"""config.py DIR OLD NEW [rounds=12]: config.toml edited by hand (rename, in place, half saved for 60 ms) and through the page, 100 sessions opened and prompted after each edit, 20 readers all the time. Nobody may get a model older than the last edit that was done before he asked. OLD, NEW, and NEW with an edit declared done before it is made, which must be caught. Ends its daemons."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; K=dict(rounds=12); K.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); DIR=sys.argv[1]; sys.argv=[sys.argv[0],DIR,OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; k="REQ.append((al,"; assert src.count(k)==1; src=src.replace(k,"MOD.extend((x,q.get('model')) for x in re.findall(r'cfg[A-Z]+-\d+[ab]-\d+-end',al)); REQ.append((al,"); exec(compile("MOD=[]\n"+src,'trial','exec'))
F=H+'/config.toml'; AG=dict(kind='agent'); SID={}; num=lambda m: int(m[1:]) if re.fullmatch(r'm\d+',m or '') else -1
MARK='# a remark made by hand, keep it\n'
def load(c): return c.call('rho/config/get',dict(namespace=AG))
def model_of(r): return re.search(r'm\d+',json.dumps(r['values'].get('model') or {}))
def run(name,b,early=False):
    G=[max([num(x[0]) for x in [re.findall(r'm\d+',open(F).read())] if x] or [0])]; put(b); c=up(B); TT=[]; old=[]; err=[]; stop=threading.Event(); reads=[0]; how={}
    def text(n): t=open(F).read(); return re.sub(r'(?m)^model = .*$',f'model = "m{n}"',t)
    def reader():
        cc=C()
        while not stop.is_set():
            g=G[0]; a=time.time()
            try: r=load(cc)
            except Exception as e:
                err.append('get '+str(e)[:120]); continue
            m=model_of(r); reads[0]+=1; TT.append(time.time()-a)
            if not m or num(m[0])<g: old.append(('get',g,m and m[0],r['errors'][:1]))
            time.sleep(.005)
    def openers(n,ids):
        def one(k):
            cc=C()
            for i in range(k,100,20):
                g=G[0]; t=f'cfg{name[-3:]}-{n}-{i}-end'; a=time.time()
                try: s=new(cc,t); SID[t]=s; ids.append((t,g,time.time()-a))
                except Exception as e: err.append('open '+str(e)[:160])
        th=[threading.Thread(target=one,args=(k,)) for k in range(20)]; [t.start() for t in th]; return th
    th=[threading.Thread(target=reader,daemon=True) for _ in range(20)]; [t.start() for t in th]; ids=[]
    for i in range(K['rounds']):
        n=G[0]+1; w=('rename','page','in place','half saved')[i%4]; prev=openers(f'{n}a',ids); time.sleep(.05)   # some open while the edit is made
        if early: G[0]=n; time.sleep(.3)
        if w=='rename': open(F+'.x','w').write(text(n)); os.rename(F+'.x',F)
        elif w=='in place': x=text(n); open(F,'w').write(x)
        elif w=='half saved':
            x=text(n); f=open(F,'w'); f.write(x[:x.index('model = ')]); f.flush(); time.sleep(.06); f.write(x[x.index('model = '):]); f.close()
        else:
            for t in range(5):
                r=load(c); v=json.loads(json.dumps(r['values']['model']['value']).replace(model_of(r)[0],f'm{n}'))
                try: c.call('rho/config/set',dict(namespace=AG,layer='global',revision=r['revision'],changes=[dict(op='set',key='model',value=v)])); break
                except RuntimeError as e: time.sleep(.1); last=str(e)
            else: err.append('set '+last)
        G[0]=n; how[w]=how.get(w,0)+1; now=openers(f'{n}b',ids); [t.join(120) for t in prev+now]
    stop.set(); [t.join(60) for t in th]; wait(lambda: {x[0] for x in ids}<={x for x,_ in list(MOD)},60); got=dict(MOD)
    for t,g,_ in ids:
        if t not in got:
            err.append('not asked '+t); x=SID[t]; J=[j for j in (json.load(open(f)) for f in glob.glob(H+'/daemon/jobs/*.json')) if j.get('session')==x]; print('NOTASKED',t,'jobs',[{k:j.get(k) for k in ('state','outcome','created_at','updated_at','turn')} for j in J],flush=True)
            f=glob.glob(f'{H}/sessions/*/*{x}/session.jsonl'); print('   transcript',f and [l[:300] for l in open(f[0])][-4:],flush=True); print('   daemon log',''.join(l[:400] for l in open(H+'/logs/daemon.log',errors='replace') if x in l)[-2500:],flush=True)
        elif num(got[t])<g: old.append(('turn',g,got[t]))
    tt=sorted(TT); oo=sorted(x[2] for x in ids); f=open(F).read()
    print(f'RES {name}: edits {how}, {reads[0]} reads, median {1000*tt[len(tt)//2]:.0f} ms, longest {tt[-1]:.2f} s; {len(ids)} sessions opened and prompted, median {1000*oo[len(oo)//2]:.0f} ms, longest {oo[-1]:.2f} s; older than the edit {len(old)} {old[:3]}; errors {len(err)} {err[:3]}',flush=True)
    ck(down(B)==0,name+' stops'); return old,err,len(ids),MARK in f and '[providers.custom.fake]' in f and re.search(rf'(?m)^model = "m{G[0]}"$',f) is not None
try:
    t=open(F).read().replace('model = "m"','model = "m1"'); open(F,'w').write(MARK+t); time.sleep(3)
    for name,b in (('OLD',OLD),('NEW',NEW))[::-1 if os.environ.get('REV') else 1]:
        o,e,n,kept=run(name,b); ck(not o,name+': nobody gets the old value',o[:3]); ck(not e,name+': no error',e[:3]); ck(n==200*K['rounds'],name+': all sessions opened',n); ck(kept,name+': the file holds the last value, the remark and the provider')
    K['rounds']=2; o,e,n,kept=run('EARLY',NEW,True); ck(o,'the check catches an edit declared too early',len(o))
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    if D[0] and D[0].poll() is None: D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
