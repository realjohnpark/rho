"""a daemon with a fake model on this machine, synthetic data only"""
import sys,os,json,time,threading,socket,glob,subprocess,shutil,re,http.server,socketserver,uuid,sqlite3
X=os.path.abspath(sys.argv[1]); F6=os.path.abspath(sys.argv[2]); MAIN=os.path.abspath(sys.argv[3]) if len(sys.argv)>3 else None; BREAK=os.environ.get('BREAK'); HERE=os.path.dirname(os.path.abspath(__file__))
H=X+'/home'; RT=X+'/rt'; WS=X+'/ws'; OUT=X+'/out'; bad=[]
for p in (X,H,RT,WS,X+'/user',X+'/tmp'): os.makedirs(p,0o700,exist_ok=True)
def ck(ok,what,x=''): print('PASS' if ok else 'FAIL',what,x,flush=True); ok or bad.append(what)
say=lambda *a: print('    ',*a,flush=True); REQ=[]; HOLD=threading.Event(); CHILD=[0]
def txt(m): c=m.get('content') or ''; return c if isinstance(c,str) else ' '.join(x.get('text','[image]' if x.get('type')!='text' else '') for x in c)
class M(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a): pass
    def do_GET(s): b=b'{"data":[{"id":"m"}]}'; s.send_response(200); s.send_header('content-length',str(len(b))); s.end_headers(); s.wfile.write(b)
    def do_POST(s):
        q=json.loads(s.rfile.read(int(s.headers['content-length']))); al=' '.join(txt(m) for m in q['messages'] if m['role']=='user'); last=txt([m for m in q['messages'] if m['role']=='user'][-1]); REQ.append((al,bool(q.get('tools')),last))
        s.send_response(200); s.send_header('content-type','text/event-stream'); s.send_header('connection','close'); s.end_headers(); s.close_connection=True
        ev=lambda d,f=None: (s.wfile.write(('data: '+json.dumps({"id":"m","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":d,"finish_reason":f}]})+'\n\n').encode()),s.wfile.flush())
        try:
            sp=re.search(r'SPAWN (\d+) (\d+)',last)
            if sp and q.get('tools') and q['messages'][-1]['role']!='tool':
                n=int(sp[1]); ev({"role":"assistant","content":"starting. ","tool_calls":[{"index":i,"id":f"call_{uuid.uuid4().hex[:12]}","type":"function","function":{"name":"agent","arguments":json.dumps({"agent_id":"worker","prompt":f"CHILDHOLD {sp[2]} {i}"})}} for i in range(n)]}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\n\n'); return
            if 'CHILDHOLD' in al and q.get('tools') and 'SPAWN' not in al:
                CHILD[0]+=1; ev({"role":"assistant","content":"working. "})
                while not HOLD.wait(1): ev({"content":"one more line of work. "})
            if 'HOLDME' in last and q.get('tools'):
                ev({"role":"assistant","content":"working. "})
                while not HOLD.wait(.3): s.wfile.write(b': wait\n\n'); s.wfile.flush()
            ev({"role":"assistant","content":"ANSWERED"}); ev({},'stop'); s.wfile.write(b'data: [DONE]\n\n')
        except OSError: pass
class T(socketserver.ThreadingMixIn,http.server.HTTPServer): daemon_threads=True; request_queue_size=1024; handle_error=lambda *a: None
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

def prompt(c,s,text,**k): c.call('rho/session/attach',dict(session=s,environment={},setup=dict(idle_wake='turn'))); return c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=text)],**k))
def down(b): r=subprocess.run([b,'daemon','stop'],env=ENV,capture_output=True,text=True,timeout=90); D[0].wait(60); return r.returncode
