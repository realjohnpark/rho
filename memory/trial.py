"""trial.py DIR F6 [MAIN]: way back trial, synthetic. With MAIN: f6 -> main (real use, messages left waiting) -> f6. Without: queue files written by hand, f6 only.
Env INPLACE=1: back with `rho daemon restart` onto the file put in place, as swap.sh does. BREAK=notake shows that the checks fail. Ends its daemons."""
import sys,os,json,time,threading,socket,glob,subprocess,shutil,re,http.server,socketserver,uuid,sqlite3
X=os.path.abspath(sys.argv[1]); F6=os.path.abspath(sys.argv[2]); MAIN=os.path.abspath(sys.argv[3]) if len(sys.argv)>3 else None; BREAK=os.environ.get('BREAK'); HERE=os.path.dirname(os.path.abspath(__file__))
H=X+'/home'; RT=X+'/rt'; WS=X+'/ws'; OUT=X+'/out'; bad=[]
for p in (X,H,RT,WS,X+'/user',X+'/tmp'): os.makedirs(p,0o700,exist_ok=True)
def ck(ok,what,x=''): print('PASS' if ok else 'FAIL',what,x,flush=True); ok or bad.append(what)
say=lambda *a: print('    ',*a,flush=True); REQ=[]; HOLD=threading.Event()
def txt(m): c=m.get('content') or ''; return c if isinstance(c,str) else ' '.join(x.get('text','[image]' if x.get('type')!='text' else '') for x in c)
class M(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    def do_GET(s): b=b'{"data":[{"id":"m"}]}'; s.send_response(200); s.send_header('content-length',str(len(b))); s.end_headers(); s.wfile.write(b)
    def do_POST(s):
        q=json.loads(s.rfile.read(int(s.headers['content-length']))); al=' '.join(txt(m) for m in q['messages'] if m['role']=='user'); last=txt([m for m in q['messages'] if m['role']=='user'][-1]); REQ.append((al,bool(q.get('tools')),last))
        s.send_response(200); s.send_header('content-type','text/event-stream'); s.send_header('connection','close'); s.end_headers(); s.close_connection=True
        ev=lambda d,f=None: (s.wfile.write(('data: '+json.dumps({"id":"m","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":d,"finish_reason":f}]})+'\n\n').encode()),s.wfile.flush())
        try:
            if 'HOLDME' in last and q.get('tools'):
                ev({"role":"assistant","content":"working. "})
                while not HOLD.wait(.3): s.wfile.write(b': wait\n\n'); s.wfile.flush()
            ev({"role":"assistant","content":"ANSWERED"}); ev({},'stop'); s.wfile.write(b'data: [DONE]\n\n')
        except OSError: pass
class T(socketserver.ThreadingMixIn,http.server.HTTPServer): daemon_threads=True; request_queue_size=64; handle_error=lambda *a: None
srv=T(('127.0.0.1',0),M); threading.Thread(target=srv.serve_forever,daemon=True).start()
open(H+'/config.toml','w').write(f'[model]\nprovider = "fake"\nmodel = "m"\nauth = "none"\n[providers.custom.fake]\nbase_url = "http://127.0.0.1:{srv.server_address[1]}/v1"\n[web_search]\nmode = "off"\n')
ENV=dict(HOME=X+'/user',USER='bench',PATH='/usr/bin:/bin',TMPDIR=X+'/tmp',RHO_HOME=H,RHO_DAEMON_RUNTIME_DIR=RT,RHO_CREDENTIAL_STORE='file')
class C:
    def __init__(s,role='frontend'):
        t=time.time()
        while True:
            try:
                s.s=socket.socket(socket.AF_UNIX); s.s.settimeout(60); s.s.connect(glob.glob(RT+'/**/daemon.sock',recursive=True)[0]); s.f=s.s.makefile('rb'); s.n=0; s.hello=s.call('rho/hello',dict(protocol=dict(major=0,minor=1),client=dict(name='trial',version='1'),role=role,capabilities=['answer'] if role=='frontend' else [])); return
            except (OSError,IndexError,EOFError):
                if time.time()-t>60: raise
                time.sleep(.1)
    def call(s,m,p):
        s.n+=1; s.s.sendall((json.dumps(dict(jsonrpc='2.0',id=s.n,method=m,params=p))+'\n').encode())
        while True:
            l=s.f.readline()
            if not l: raise EOFError
            r=json.loads(l)
            if r.get('id')==s.n and 'method' not in r:
                if 'error' in r: raise RuntimeError(json.dumps(r['error'])[:300])
                return r['result']
D=[None]
def up(b): D[0]=subprocess.Popen([b,'daemon','run'],env=ENV,cwd=X,stdout=open(X+'/daemon.out','a'),stderr=subprocess.STDOUT,stdin=subprocess.DEVNULL,start_new_session=True); return C()
INPLACE=os.environ.get('INPLACE') and MAIN; B=X+'/rho'
def put(b): shutil.copy2(b,B+'.next'); os.rename(B+'.next',B)
def down(b): r=subprocess.run([b,'daemon','stop'],env=ENV,capture_output=True,text=True,timeout=90); D[0].wait(60); return r.returncode
def q(*a,**k): r=subprocess.run([sys.executable,HERE+'/queues.py',*a],capture_output=True,text=True,timeout=120,env=dict(os.environ,QUEUES_WAIT='20',**k)); say(re.sub(r'(?m)^\S+Z ','  ',r.stdout.strip()).replace('\n','\n       '),r.stderr[-300:]); r.stdout+=r.stderr; return r
def wait(f,t=40):
    a=time.time()
    while time.time()-a<t:
        if f(): return True
        time.sleep(.1)
    return False
def new(c,text):
    s=c.call('rho/session/new',dict(cwd=WS,environment={},setup={}))['session']; prompt(c,s,text); return s
def prompt(c,s,text,**k): c.call('rho/session/attach',dict(session=s,environment={},setup={})); return c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=text)],**k))
def snap():
    o={}
    for d,_,fs in os.walk(H):
        for f in fs:
            p=d+'/'+f; o[p]=open(p,'rb').read() if os.path.getsize(p)<5e6 else b''
    return o
def keys(v,at=''): 
    if isinstance(v,dict): return {k for a,b in v.items() for k in {at+a}|keys(b,at+a+'.')}
    if isinstance(v,list): return {k for b in v for k in keys(b,at+'[].')}
    return set()
def shape(o):
    r={}
    for p,b in o.items():
        n=re.sub(r'[0-9a-f]{8}-[0-9a-f-]{27}|\d{6,}|[0-9a-f]{16,}','#',p[len(H)+1:]); n=re.sub(r'^sessions/[^/]+/','sessions/WS/',n); ks=r.setdefault(n,set())
        try: ks|={re.sub(r'[0-9a-f]{8}-[0-9a-f-]{27}','#',k) for l in ([b] if not p.endswith('jsonl') else b.split(b'\n')) if l for k in keys(json.loads(l))}
        except (ValueError,UnicodeDecodeError): pass
    for p in o:
        if p.endswith('.sqlite3'):
            for t,s in sqlite3.connect(f'file:{p}?mode=ro',uri=True).execute("select name,coalesce(sql,'') from sqlite_master"): r[os.path.basename(p)+' '+t]={' '.join(s.split())}
    return r
def got(w): return sum(w in l and t for _,t,l in list(REQ))
FULL=dict(depth=1,scope=dict(access='write',workspaces='any')); LIM=dict(depth=1,scope=dict(access='read',workspaces='any'))
def main():
    c=up(F6); A=[new(c,f'first {i}') for i in range(4)]; idle=lambda: all(j.get('state') not in('running','starting','queued') for j in c.call('rho/job/list',{}).get('jobs',[]) if j.get('session') in A)
    ck(wait(lambda: len([1 for _,t,l in REQ if t])>=4),'f6: 4 sessions at work'); time.sleep(1); ck(down(F6)==0,'f6 stops'); a=shape(snap())
    if MAIN:
        put(MAIN); c=up(B); ck('prompt_queue' in json.dumps(c.hello),'main says prompt_queue')
        for s in A[:3]: prompt(c,s,'HOLDME a long turn')
        time.sleep(2); prompt(c,A[0],'WAITS-0a from the person',queue=True); prompt(c,A[0],'WAITS-0b second',queue=True); prompt(C('agent'),A[1],'WAITS-1 from a session',queue=True,**{'from':A[3]},grant=dict(depth=1,access='write',workspaces='any')); prompt(C('agent'),A[2],'WAITS-2 with limits',queue=True,**{'from':A[3]},grant=dict(depth=1,access='read',workspaces='any'))
        new(c,'only main knows this one'); time.sleep(1); r=q('check',H); ck(r.returncode==3 and all(s in r.stdout for s in A[:3]) and '4 messages wait in 3 sessions' in r.stdout,'check names the 3 sessions while main runs'); ck('WAITS' not in r.stdout,'and prints no text')
        r=q('take',OUT,H); ck(r.returncode==2 and not os.path.exists(OUT+'/messages.json'),'take refuses while main runs'); INPLACE or ck(down(MAIN)==0,'main stops')
    else:
        os.makedirs(H+'/daemon/queues'); m=lambda text,owner,grant,**k: dict(turn=str(uuid.uuid4()),key=uuid.uuid4().hex,content=[dict(type='text',text=text)],author='person',owner=owner,written_by=None,grant=grant,timeout_ms=None,answers=True,kept=True,owed=False,sent_ms=int(time.time()*1000),**k); root=dict(FULL,depth=0)
        W=lambda s,*ms: json.dump(dict(run_on=False,messages=list(ms)),open(f'{H}/daemon/queues/{s}.json','w')); ran=m('RAN-ALREADY','person',root); p=glob.glob(f'{H}/sessions/*/*{A[0]}/session.jsonl')[0]
        t=[json.loads(open(j).read()) for j in glob.glob(H+'/daemon/jobs/*.json')]; j=next(x for x in glob.glob(H+'/daemon/jobs/*.json') if json.load(open(x)).get('session')==A[0]); r=json.load(open(j)); r['turn']['began']=True; r['turn']['key_digest']=ran['key']; json.dump(r,open(j,'w'))
        W(A[0],ran,m('WAITS-0a from the person','person',root),m('WAITS-0b second','person',root)); W(A[1],m('WAITS-1 from a session',dict(session=A[3]),FULL)); W(A[2],m('WAITS-2 with limits',dict(session=A[3]),LIM))
    b=snap(); sb=shape(b); print('--- what main left that f6 did not have:' if MAIN else '---')
    for n in sorted(sb):
        d=sb[n]-a.get(n,set())
        if n not in a or d: print('   ','NEW ' if n not in a else 'more',n,sorted(d)[:14] if n in a else '')
    INPLACE or HOLD.set(); REQ.clear(); mark=time.time(); 
    if INPLACE: put(F6); p=subprocess.run([B,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=120); say('rho daemon restart:',p.returncode,(p.stdout+p.stderr)[-200:]); c=C()
    else: c=up(F6)
    ck('prompt_queue' not in json.dumps(c.hello),'f6 runs again on main\'s store'); HOLD.set(); time.sleep(2); ck(not got('WAITS'),'f6 alone gives none of the waiting messages')
    if BREAK!='notake': r=q('take',OUT,H); ck(r.returncode==0 and '4 messages of 3 sessions' in r.stdout,'take: 4 messages of 3 sessions'); ck(not os.listdir(H+'/daemon/queues'),'the queue folder is empty, a later main runs none twice'); ck(oct(os.stat(OUT+'/messages.json').st_mode&0o777)=='0o600','the text is private')
    r=q('give',OUT,H); ck(r.returncode==0 and 'given 4 of 4' in r.stdout,'give: 4 of 4'); time.sleep(3)
    for w in ('WAITS-0a','WAITS-0b','WAITS-1','WAITS-2'): ck(got(w)==1,w+' reached the model once',got(w))
    ck(not got('RAN-ALREADY'),'one that ran before is not given'); l=[l for _,t,l in REQ if t and 'WAITS-0a' in l]; ck(l and l[0].index('WAITS-0a')<l[0].index('WAITS-0b'),'in order')
    r=q('give',OUT,H); time.sleep(2); ck(r.returncode==0 and all(got(w)==1 for w in ('WAITS-0a','WAITS-1','WAITS-2')),'a second give gives none twice')
    ls=c.call('rho/session/list',dict(limit=100))['sessions']; ck({x['session'] for x in ls}>=set(A) and len(ls)>=(5 if MAIN else 4),'f6 lists all sessions, main\'s own too',len(ls)); ck(len(c.call('rho/job/list',{}).get('jobs',[]))>=4,'f6 reads the job records')
    if MAIN:
        z=[x['session'] for x in ls if x['session'] not in A][0]; prompt(c,z,'back on f6'); ck(wait(lambda: any(t and 'back on f6' in l and 'only main knows' in al for al,t,l in REQ)),'a session made by main goes on in f6 with its history')
    time.sleep(1); ck(down(F6)==0,'f6 stops'); sc=shape(snap()); print('--- fields main wrote that are gone after f6 wrote the file:')
    for n in sorted(sb):
        g=(sb[n]-a.get(n,set()))-sc.get(n,set())
        if g: print('   ',n,sorted(g)[:14])
    for p in ('sessions/index.sqlite3','usage.sqlite3'): 
        if os.path.exists(H+'/'+p): ck(sqlite3.connect(H+'/'+p).execute('pragma integrity_check').fetchone()[0]=='ok',p+' intact')
try: main()
except BaseException as e: import traceback; traceback.print_exc(); bad.append('broke '+repr(e)[:100])
if D[0] and D[0].poll() is None: D[0].terminate(); D[0].wait(30)
lg=re.sub(r'\x1b\[[0-9;]*m','',''.join(open(p,errors='replace').read() for p in glob.glob(H+'/**/daemon.log*',recursive=True)+[X+'/daemon.out']))
for l in sorted({re.sub(r'[0-9a-f]{8}-[0-9a-f-]{27}|\d+','#',l.split('Z',1)[-1])[:200] for l in lg.split('\n') if re.search('WARN|ERROR|panick',l)}): print('   log',l)
print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True); os._exit(bool(bad))
