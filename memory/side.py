"""one daemon with synthetic sessions and a fake model; clients that read all they are sent"""
import sys,os,time,threading,json,re,glob,statistics,collections,subprocess,mmap,struct
HERE=os.path.dirname(os.path.abspath(__file__)); SRC=open(HERE+'/base.py').read()
def sub(a,b):
    global SRC
    assert SRC.count(a)==1,a; SRC=SRC.replace(a,b)
sub("H=X+'/home';","H=os.path.join(os.environ.get('HOMES') or X,os.path.basename(X)+'-home');")
sub("settimeout(60)","settimeout(900)")
sub("REQ.append((al,bool(q.get('tools')),last))","q.get('tools') and heard(al,last)")
sub("            if 'HOLDME' in last","            if 'LONG' in last and q.get('tools'):\n                ev({'role':'assistant','content':'long. '})\n                for i in range(150): ev({'content':f'{i} '+'some words of a long answer '*14}); time.sleep(.1)\n            if 'HOLDME' in last")
W=re.compile(r'W[a-z0-9]+-\d+-\d+-\d+\.')
RETRY=[]  # a model call that failed and is asked again: when, and after which pause in ms
class R:
    """a connection whose reader never stops"""
    def __init__(s,g):
        s.c=g['C'](); s.c.s.settimeout(None); s.p={}; s.l=threading.Lock(); s.dead=False; threading.Thread(target=s.read,daemon=True).start()
    def read(s):
        try:
            for l in s.c.f:
                if b'"provider_retry"' in l:
                    m=re.search(rb'"retry_after_ms":(\d+)',l); RETRY.append((time.time(),int(m[1]) if m else 0))
                if b'"id"' not in l: continue
                r=json.loads(l)
                if 'method' not in r and r.get('id') in s.p: b=s.p.pop(r['id']); b[1]=r; b[0].set()
        except (OSError,ValueError): pass
        s.dead=True; [b[0].set() for b in list(s.p.values())]
    def call(s,m,p,t=900):
        b=[threading.Event(),None]
        with s.l: s.c.n+=1; i=s.c.n; s.p[i]=b; s.c.s.sendall((json.dumps(dict(jsonrpc='2.0',id=i,method=m,params=p))+'\n').encode())
        if not b[0].wait(t): raise TimeoutError(m)
        if b[1] is None: raise EOFError(m)
        if 'error' in b[1]: raise RuntimeError(json.dumps(b[1]['error'])[:200])
        return b[1]['result']
    def close(s):
        try: s.c.s.shutdown(2)
        except OSError: pass
        s.c.s.close()
class Side:
    def __init__(s,d,b,n,awake,env={}):
        s.first={}; s.most={}; s.every=collections.Counter(); s.last=collections.Counter(); L=threading.Lock()
        def heard(al,last):
            now=time.time()
            with L:
                al_=collections.Counter(W.findall(al)); ws=set(al_); s.every.update(ws); [s.most.__setitem__(w,max(n,s.most.get(w,0))) for w,n in al_.items()]
                for w in ws: s.first.setdefault(w,now)
                s.last.update(set(W.findall(last)))
        g=dict(__file__=HERE+'/base.py',__name__='base',heard=heard); a=sys.argv; sys.argv=['x',d,b]; exec(SRC,g); sys.argv=a; s.g=g; s.d=d; s.b=b; g['ENV'].update(env)
        c=g['up'](b); ids=[]; bad=[]
        def mk(k):
            c=g['C']()
            for i in range(k,n,12):
                try: x=c.call('rho/session/new',dict(cwd=g['WS'],environment={},setup=dict(idle_wake='turn')))['session']; g['prompt'](c,x,f'first words {i}'); ids.append(x)
                except RuntimeError as e: bad.append(str(e)[:150])
        s.par(mk,range(12)); time.sleep(8); g['down'](b); g['up'](b); s.pid=g['D'][0].pid; s.hold=R(g)
        s.ids=ids[:awake]; s.par(lambda k: [s.hold.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn'))) for x in s.ids[k::12]],range(12)); s.M=collections.defaultdict(list); s.PH='start'; s.stop=False; s.sent={}; s.where={}; s.err=collections.Counter(); print(f'{os.path.basename(b)}: {len(ids)} sessions, {awake} awake, refused {len(bad)} {bad[:1]}',flush=True)
    def par(s,f,ks): t=[threading.Thread(target=f,args=(k,)) for k in ks]; [x.start() for x in t]; [x.join() for x in t]
    def rec(s,k,t): s.M[(s.PH,k)].append(time.time()-t)
    def ask(s,k,m,p,rest,limit=30):
        """a client that gives up after limit seconds and comes back on a new connection"""
        r=None
        while not s.stop:
            t=time.time(); ph=s.PH
            try:
                r=r or R(s.g); r.call(m,p,limit); s.M[(ph,k)].append(time.time()-t); time.sleep(rest)
            except (OSError,EOFError,RuntimeError,TimeoutError) as e:
                s.M[(ph,k)].append(time.time()-t); s.err[f'{ph}: {k}: {type(e).__name__}']+=1; r and r.close(); r=None; time.sleep(1)
    def talk(s,tag,k,own,text='',rest=.5):
        r=R(s.g); i=0
        for x in own: r.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')))
        while not s.stop:
            x=own[i%len(own)]; i+=1; w=f'W{tag}-{os.getpid()}-{k}-{i}.'; t=time.time(); ph=s.PH
            try: r.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=f'{w} {text}')])); s.sent[w]=t; s.where[w]=x; s.M[(ph,'prompt until answered')].append(time.time()-t)
            except RuntimeError as e: s.err['prompt: '+str(e)[:90]]+=1; time.sleep(1); continue
            except (OSError,EOFError) as e: s.err['prompt: '+type(e).__name__]+=1; return
            while w not in s.first and time.time()-t<900: time.sleep(.005)
            if w in s.first: s.M[(ph,'prompt until the model is asked')].append(s.first[w]-t)
            time.sleep(rest+(20 if text else 0))
    def show(s,phases):
        for ph in phases:
            for (p,k),v in sorted(s.M.items()):
                if p==ph and v: v.sort(); print(f'  {ph} | {os.path.basename(s.b)} | {k} | n {len(v)} | median {statistics.median(v):.3f} | p90 {v[int(len(v)*.9)]:.3f} | longest {v[-1]:.3f}',flush=True)
def slow(ctl,ms,stall=(0,0)):
    f=os.open(ctl,os.O_RDWR|os.O_CREAT,0o600); os.ftruncate(f,4096); m=mmap.mmap(f,4096); os.close(f); struct.pack_into('<2Q',m,0,0x4853554c46574f4c,int(ms*1000)); struct.pack_into('<2Q',m,64,*(int(x*1e6) for x in stall)); return struct.unpack_from('<11Q',m)
