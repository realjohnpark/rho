"""kinds.py DIR OLD NEW [inplace]: OLD -> NEW -> OLD on one home with the live config's keys (stand-in values). One line for each kind of data: kept, lost or refused, on NEW and back on OLD.
By `rho daemon stop` and a cold start, or with inplace by `rho daemon restart` onto the file put in place. Stand-in model. Ends its daemon."""
import sys,os,datetime; INP='inplace' in sys.argv; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
PORT=srv.server_address[1]
open(H+'/config.toml','w').write(f'''[providers.ollama]
base_url = "http://127.0.0.1:{PORT}/v1"
[model]
provider = "fake"
model = "m"
auth = "none"
reasoning = "medium"
[behavior]
agent_concurrency = "unlimited"
provider_max_retries = 200
permission_mode = "bypass"
max_session_depth = 300
credential_store = "file"
suggest_next_message = false
max_peer_conversation_hops = 2000
[providers.custom.fake]
base_url = "http://127.0.0.1:{PORT}/v1"
[providers.custom.gateway]
base_url = "http://127.0.0.1:{PORT}/v1"
[providers.custom.bedrock]
base_url = "http://127.0.0.1:{PORT}/v1"
catalog = "anthropic"
[mcp.servers.docs-server]
transport = "stdio"
command = "/bin/true"
args = ["x"]
[compaction]
compact_target_percent = 6
compact_threshold_percent = 40
[internal_agents.permission-classifier]
provider = "gateway"
model = "auto"
auth = "none"
[forges."git.example.com"]
command = ["/bin/false"]
[web_search]
backend = "brave"
'''); CONF=open(H+'/config.toml').read()
SET=dict(idle_wake='turn')
def new(c,text): s=c.call('rho/session/new',dict(cwd=WS,environment={},setup=SET))['session']; prompt(c,s,text); return s
def prompt(c,s,text,**k): c.call('rho/session/attach',dict(session=s,environment={},setup=SET)); return c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=text)],**k))
RES=[]
def line(kind,where,ok,x=''): RES.append((kind,where,ok)); print('PASS' if ok else 'FAIL',f'{kind}: {where}:','kept' if ok else 'LOST OR REFUSED',x,flush=True); ok or bad.append(f'{kind}: {where}')
def rows(c): return {x['session']:x for x in c.call('rho/session/list_detailed',dict(limit=100))['sessions']}
def cli(*a): r=subprocess.run([B,*a],env=ENV,cwd=WS,capture_output=True,text=True,timeout=90); return r.returncode,r.stdout+r.stderr
def inner(t): return t['trigger'] if isinstance(t.get('trigger'),dict) else t
def trigs(c): return {inner(t)['name']:t for t in c.call('rho/triggers/list',{})['triggers']}
def core(t): d=inner(t); return {k:d.get(k) for k in ('name','prompt','target','when','check','paused')}
def links(c,s):
    r=[x for x in c.call('rho/session/pull_request/list',dict(sessions=[s]))['sessions']]; return sorted(json.dumps(p.get('id') or p.get('pull_request'),sort_keys=True) for x in r for p in x['pull_requests'].get('linked',[]))
def mark(c,s): return rows(c)[s].get('mark')
def at(sec): return (datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(seconds=sec)).strftime('%Y-%m-%dT%H:%M:%S+00:00')
def to(b,what):
    if INP: put(b); r=cli('daemon','restart'); own_=any(w in r[1] for w in ('closed the connection','Broken pipe','Connection reset')) and 'upgrading in place' in open(H+'/logs/daemon.log',errors='replace').read()[-6000:]; r[0] and say('the daemon log of it:',*['\n      '+l[:260] for l in open(H+'/logs/daemon.log',errors='replace').read()[-6000:].splitlines()[-14:]]); ck(r[0]==0 or own_,f'{what}: rho daemon restart ends well'+(' (the idle daemon did it by itself just before)' if own_ else ''),r[1][-160:]); c=C()
    else: ck(down(B)==0,f'{what}: stops'); put(b); c=up(B)
    v=c.hello['daemon'].get('version'); say(what,'runs',v,'the wanted file:',hashlib.sha256(open(f'/proc/{c.hello["daemon"]["pid"]}/exe','rb').read()).hexdigest()==hashlib.sha256(open(b,'rb').read()).hexdigest()); return c
import hashlib
def errs(): return [l[28:230] for l in open(H+'/logs/daemon.log',errors='replace') if (' WARN ' in l or ' ERROR ' in l)]
def asked(w): return sum(bool(t) and w in l for _,t,l in list(REQ))
try:
    put(OLD); c=up(B); say('OLD',c.hello['daemon'].get('version')); A=[new(c,f'first {i} walnut{i}') for i in range(6)]
    ck(wait(lambda: all(asked(f'walnut{i}') for i in range(6)),60),'OLD: six sessions answered'); time.sleep(2)
    for s,k in ((A[0],dict(kind='pinned')),(A[1],dict(kind='done')),(A[2],dict(kind='snoozed',until=int(time.time())+86400))): c.call('rho/session/mark',dict(session=s,mark=k))
    c.call('rho/session/rename',dict(session=A[3],title='my own title')); 
    try: c.call('rho/session/seen',dict(session=A[3]))
    except RuntimeError as e: say('seen',str(e)[:120])
    for s,p in ((A[0],'https://github.com/acme/widgets/pull/12'),(A[4],'https://git.example.com/acme/widgets/pull/7')):
        try: c.call('rho/session/pull_request/link',dict(session=s,pull_request=p))
        except RuntimeError as e: say('link',p[:30],str(e)[:200])
    for a in (['t-every','EVERYHOUR','--session',A[5],'--every','1h'],['t-day','DAILY','--session',A[5],'--at','03:33'],['t-check','CHECKED','--every','1h','--check','echo line'],['t-far','FARAWAY','--session',A[5],'--once',at(86400)],['t-soon','ONCESOON','--session',A[5],'--once',at(75)],['t-pause','PAUSED','--session',A[5],'--every','2h']):
        r=cli('triggers','add',*a); r[0] and say('add',a[0],r[1][-250:])
    cli('triggers','pause','t-pause'); T0={k:core(v) for k,v in trigs(c).items()}; M0={s:mark(c,s) for s in A[:3]}; L0={s:links(c,s) for s in (A[0],A[4])}; R0=rows(c); say('on OLD: triggers',sorted(T0),'marks',[m and m['kind'] for m in M0.values()],'links',[len(v) for v in L0.values()])
    ck(len(T0)==6 and all(M0.values()) and any(L0.values()),'OLD: all is set up')
    def same(c,where,conf=True):
        R=rows(c); T={k:core(v) for k,v in trigs(c).items()}; n=len(errs())
        line('sessions',where,set(R0)<=set(R),f'{len(set(R0)&set(R))} of {len(R0)}'); line('titles',where,all(R[s].get('title')==R0[s].get('title') for s in A)); line('seen time',where,R[A[3]].get('seen_at_ms')==R0[A[3]].get('seen_at_ms'))
        return R,T
    # NEW
    c=to(NEW,'NEW'); R,T=same(c,'on NEW'); line('marks','on NEW',all(mark(c,s)==M0[s] for s in A[:3]),[mark(c,s) for s in A[:3] if mark(c,s)!=M0[s]])
    exp=lambda T: {k:v for k,v in T0.items() if k!='t-soon'}=={k:v for k,v in T.items() if k in T0 and k!='t-soon'}
    line('triggers','on NEW',exp(T),{k:(T0[k],T.get(k)) for k in T0 if T.get(k)!=T0[k] and k!='t-soon'}); L={s:links(c,s) for s in L0}; line('pull request links','on NEW',L==L0,(L0,L) if L!=L0 else '')
    s=new(c,'new on NEW chestnut'); line('config with the live keys','on NEW',wait(lambda: asked('chestnut')>=1,60),'a new session answers'); time.sleep(4); say('model requests for that first message:',[(bool(t),len(al),l.count('chestnut')) for al,t,l in list(REQ) if 'chestnut' in al]); prompt(c,A[3],'goes on hazel'); line('old session goes on','on NEW',wait(lambda: any(t and 'hazel' in l and 'walnut3' in al for al,t,l in list(REQ)),60))
    line('one-time trigger set on OLD','fires on NEW',wait(lambda: asked('ONCESOON')>0,120),f"{asked('ONCESOON')} times"); time.sleep(3)
    c.call('rho/session/mark',dict(session=A[4],mark=dict(kind='pinned'))); c.call('rho/session/mark',dict(session=A[0])); r=cli('triggers','add','t-new','NEWEVERY','--session',A[5],'--every','3h'); r2=cli('triggers','add','t-new1','NEWONCE','--session',A[5],'--once',at(80)); say('added on NEW',r[0],r2[0],(r[1]+r2[1])[-200:] if r[0] or r2[0] else '')
    try: c.call('rho/session/pull_request/link',dict(session=A[1],pull_request='https://github.com/acme/widgets/pull/99'))
    except RuntimeError as e: say('link on NEW',str(e)[:160])
    # person's queue: two messages wait while the session works
    prompt(c,A[2],'HOLDME long'); time.sleep(2); HQ='prompt_queue' in json.dumps(c.hello)
    if HQ: [prompt(c,A[2],w,queue=True) for w in ('WAITS-A','WAITS-B')]
    T1={k:core(v) for k,v in trigs(c).items()}; L1={s:links(c,s) for s in (A[0],A[1],A[4])}; M1={s:mark(c,s) for s in A[:5]}; R0=rows(c); time.sleep(1)
    # back
    if not INP and not os.environ.get('NOHOLD'): HOLD.set(); HOLD.clear()
    c=to(OLD,'back on OLD'); HOLD.set(); R,T=same(c,'back on OLD'); now_={s:mark(c,s) for s in A[:5]}; line('marks, also those changed on NEW','back on OLD',all(now_[s]==M1[s] for s in A[:5] if s!=A[3]),{s[:8]:(M1[s],now_[s]) for s in A[:5] if M1[s]!=now_[s]})
    x=lambda T: {k:v for k,v in T.items() if k not in('t-soon','t-new1')}; line('triggers, also those added on NEW','back on OLD',x(T)==x(T1),{k:(T1[k],T.get(k)) for k in x(T1) if T.get(k)!=T1[k]}); L={s:links(c,s) for s in L1}; line('pull request links, also those made on NEW','back on OLD',L==L1,(L1,L) if L!=L1 else '')
    new(c,'new again pecan'); line('config with the live keys','back on OLD',wait(lambda: asked('pecan')>=1,60),'a new session answers'); time.sleep(4); say('model requests for that first message:',[(bool(t),len(al),l.count('pecan')) for al,t,l in list(REQ) if 'pecan' in al]); prompt(c,s,'back almond'); line('session made on NEW goes on','back on OLD',wait(lambda: any(t and 'almond' in l and 'chestnut' in al for al,t,l in list(REQ)),60))
    line('one-time trigger set on NEW','fires back on OLD',wait(lambda: asked('NEWONCE')>0,150),f"{asked('NEWONCE')} times"); time.sleep(5); ck(asked('ONCESOON')==1 and asked('NEWONCE')<=1,'no one-time trigger fired twice',(asked('ONCESOON'),asked('NEWONCE')))
    if HQ:
        time.sleep(3); print('NOTE' if not asked('WAITS') else 'PASS','messages waiting on NEW: back on OLD the model got',asked('WAITS'),'of 2; files left:',len(os.listdir(H+'/daemon/queues')) if os.path.isdir(H+'/daemon/queues') else 0); 
        held={}; both=lambda: asked('WAITS-A') and asked('WAITS-B'); wait(both,20); tr=lambda: {w:sum(w in l for f in glob.glob(f'{H}/sessions/*/*{A[2]}/session.jsonl') for l in open(f,errors='replace')) for w in ('HOLDME','WAITS-A','WAITS-B')}; say('waiting messages: asked',(asked('WAITS-A'),asked('WAITS-B')),'lines in the transcript',tr(),'jobs',[(j.get('state'),j.get('error')) for j in c.call('rho/job/list',{}).get('jobs',[]) if j.get('session')==A[2]])
        if not both():
            r=c.call('rho/session/attach',dict(session=A[2],environment={},setup={})); wait(both,20); say('after its client attached again the model got',(asked('WAITS-A'),asked('WAITS-B')))
            if not both(): prompt(c,A[2],'back after the restart'); wait(both,30); al=[al for al,t,l in list(REQ) if t and 'back after the restart' in l]; held={w:' '.join(al).count(w)==1 for w in ('WAITS-A','WAITS-B')}; say('that request held',held,'transcript',tr()); say('after its client sent a message the model got',(asked('WAITS-A'),asked('WAITS-B')))
        o=q('take',OUT,H); g=q('give',OUT,H); wait(lambda: asked('WAITS-A') and asked('WAITS-B'),30); line('waiting messages, with queues.py','back on OLD',all(asked(w)==1 or asked(w)==0 and held.get(w) for w in ('WAITS-A','WAITS-B')),('asked',asked('WAITS-A'),asked('WAITS-B'),'else in the next request, once',held))
    ck(open(H+'/config.toml').read()==CONF,'config.toml unchanged'); w={}
    for l in errs(): k=re.sub(r'[0-9a-f]{8}-[0-9a-f-]{27}|\d+','#',l)[:150]; w[k]=w.get(k,0)+1
    [say('log',n,'x',k) for k,n in sorted(w.items(),key=lambda x:-x[1])[:14]]
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200]); print(open(X+'/daemon.out').read()[-500:])
finally:
    HOLD.set()
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); D[0] and D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
