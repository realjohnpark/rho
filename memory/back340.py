"""back340.py DIR OLD NEW: OLD -> NEW -> real stop -> OLD -> NEW on one home, with all that only NEW writes: replies and reactions read and waiting in a bot's chat, a message the running turn has read and one it has not, bot look and place, a pin with a place.
Counts how often each message reaches the model. CURE=0 leaves out queuecure.py and must turn red."""
import sys,os; HERE_=os.path.dirname(os.path.abspath(__file__)); __file__=HERE_+'/kinds2.py'; k_=open(__file__).read(); exec(compile(k_[:k_.index('\ntry:\n')],'kinds2','exec'))
CURE=os.environ.get('CURE','1')=='1'; QC=next(p for p in (HERE_+'/queuecure.py',HERE_+'/../../queuecure.py') if os.path.exists(p)); READ=threading.Event(); CTX=[]; EV=[]
def post(s):
    q=json.loads(s.rfile.read(int(s.headers['content-length']))); ms=q['messages']; us=[txt(m) for m in ms if m['role']=='user']; al='\n'.join(us); t=bool(q.get('tools')); REQ.append((al,t,us[-1])); t and CTX.append(us)
    s.send_response(200); s.send_header('content-type','text/event-stream'); s.send_header('connection','close'); s.end_headers(); s.close_connection=True
    ev=lambda d,f=None: (s.wfile.write(('data: '+json.dumps({"id":"m","object":"chat.completion.chunk","created":0,"model":"m","choices":[{"index":0,"delta":d,"finish_reason":f}]})+'\n\n').encode()),s.wfile.flush())
    def hold(e):
        ev({"role":"assistant","content":"working. "})
        while not e.wait(.3): s.wfile.write(b': wait\n\n'); s.wfile.flush()
    last=max(i for i,m in enumerate(ms) if m['role']=='user'); tool=ms[-1]['role']=='tool' or last>0 and ms[last-1]['role']=='tool'
    try:
        if t and not HOLD.is_set():
            if 'HOLDTOOL' in al and not tool:
                hold(READ); ev({"role":"assistant","tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":"bash","arguments":json.dumps({"command":"true"})}}]}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\n\n'); return
            if 'HOLDME' in us[-1] or 'HOLDTOOL' in al: hold(HOLD)
        ev({"role":"assistant","content":"ANSWERED"}); ev({},'stop'); s.wfile.write(b'data: [DONE]\n\n')
    except OSError: pass
M.do_POST=post
def att(c,s): return c.call('rho/session/attach',dict(session=s,environment={},setup={}))
def send(c,s,text,**k): att(c,s); return c.call('rho/session/prompt',dict(session=s,environment={},content=[dict(type='text',text=text)],**k))
def about(text,emoji=None,who='bot'): return dict(message=dict(kind='tool_call',id='posted') if who=='bot' else dict(kind='message',id='original'),author=who,text=text,act=dict(kind='reaction',emoji=emoji) if emoji else dict(kind='reply'))
def qfiles(): return {os.path.basename(p):open(p,'rb').read() for p in glob.glob(H+'/daemon/queues/*') if os.path.isfile(p)}
def context(c,s,word): send(c,s,word); wait(lambda: any(word in u[-1] or word in '\n'.join(u) for u in CTX),60); time.sleep(2); return max((u for u in list(CTX) if any(word in x for x in u)),key=len,default=[])
def times(w): return sum(1 for a,b in zip([[]]+runs(w),runs(w)) if True)
def runs(w): return [u for u in list(CTX) if u and w in u[-1]]
def once(c,s,words,ask,where):
    u=context(c,s,ask); n={w:sum(w in x for x in u) for w in words}; line('each message exactly once in the talk',where,all(v==1 for v in n.values()),n); return n
try:
    put(OLD); c=up(B); A=[new(c,f'start {i} walnut{i}') for i in range(3)]; ck(wait(lambda: all(asked(f'walnut{i}') for i in range(3)),60),'OLD: three sessions answered'); time.sleep(2)
    c=to(NEW,'NEW')
    look=dict(shape='cat',material='clay',body='#336699',eyes='#101010',depth=5); 
    try: c.call('rho/bot/add',dict(name='Pip',face='cat',look=look)); LOOK=True
    except RuntimeError as e: say('look refused',str(e)[:200]); c.call('rho/bot/add',dict(name='Pip',face='cat')); LOOK=False
    c.call('rho/bot/set',dict(place='17000000001')); c.call('rho/session/mark',dict(session=A[1],mark=dict(kind='pinned'),place='17000000001'))
    BO=c.call('rho/bot/open',{}); S=BO.get('session') or BO.get('session_id'); say('bot opened',sorted(BO)); ck(bool(S) and LOOK,'NEW: a bot with a look and its private chat')
    send(c,S,'bot hello maple'); ck(wait(lambda: asked('maple'),60),'NEW: the bot answered'); time.sleep(2)
    send(c,S,'readreply oak',about=about('Which one?')); ck(wait(lambda: asked('readreply'),60),'NEW: a reply was read'); time.sleep(2)
    n=len(CTX); send(c,S,'x',about=about('Shall I beech?','🎉')); ck(wait(lambda: len(CTX)>n,60),'NEW: a reaction was read'); say('the model reads a reaction as',CTX[-1][-1][:160].replace('\n',' / ')); time.sleep(2)
    send(c,S,'HOLDME long bot turn'); wait(lambda: asked('HOLDME long bot'),30)
    send(c,S,'WAITPLAIN',queue=True); send(c,S,'WAITREPLY',queue=True,about=about('Quoted cedar')); send(c,S,'WAITOWN',queue=True,about=about('Quoted own',who='person')); send(c,S,'x',queue=True,about=about('Quoted larch','🚀'))
    # a running turn that read one message and not the other
    send(c,A[0],'HOLDTOOL work'); wait(lambda: asked('HOLDTOOL'),30); send(c,A[0],'READBYTURN',queue=True,steer=True); time.sleep(1); READ.set(); ok=wait(lambda: any('READBYTURN' in '\n'.join(u) for u in CTX),30); ck(ok,'NEW: the running turn read a message'); time.sleep(2)
    send(c,A[0],'NOTREADYET',queue=True,steer=True); time.sleep(2)
    jobs=[json.load(open(p)) for p in glob.glob(H+'/daemon/jobs/*.json')]; t=[j['turn'] for j in jobs if j.get('session')==A[0]]; say('job record: queued_steers',[len(x.get('queued_steers',[])) for x in t],'read_queued',[len(x.get('read_queued',[])) for x in t]); ck(any(x.get('queued_steers') for x in t) and any(x.get('read_queued') for x in t),'NEW: the job record holds both fields')
    F=qfiles(); has=sum(b'"about"' in v for v in F.values()); say('waiting before the stop: files',len(F),'with about',has,'messages',[len(json.loads(v)['messages']) for v in F.values()]); ck(has==1,'NEW: one queue file holds the field')
    # a damaged file of another session: left alone
    BAD=H+'/daemon/queues/00000000-0000-4000-8000-000000000000.json'
    cure=None
    if CURE: cure=subprocess.Popen([sys.executable,QC,'wait',H],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True); cure.stdout.readline(); open(BAD,'w').write('{"messages": [')
    ck(down(B)==0,'NEW: a real stop'); G=qfiles()
    if CURE:
        o=cure.communicate(timeout=60)[0]; print(o.strip()); ck(cure.returncode==3 and '1 changed, the field removed from 3 messages, 1 left alone' in o,'the cure changed one file and named the damaged one'); G=qfiles(); ck(open(BAD).read()=='{"messages": [','the damaged file is as it was'); os.unlink(BAD)
        cp=glob.glob(H+'/daemon/queues-before-*/*'); ck(len(cp)==1 and b'"about"' in open(cp[0],'rb').read() and not any(b'"about"' in v for v in G.values()),'a copy with the field is kept, no queue file holds it'); ck(not any(w in o for w in ('WAIT','Quoted')),'the cure printed no text')
    HOLD.set(); put(OLD); c=up(B); say('back on OLD',c.hello['daemon'].get('version'))
    if not CURE: time.sleep(1)
    x=sqlite3.connect(H+'/sessions/search.sqlite3',timeout=60,isolation_level=None) if os.path.exists(H+'/sessions/search.sqlite3') else None; x and x.execute('pragma user_version=9'); x and x.close()
    time.sleep(3); aside=[f for f in os.listdir(H+'/daemon/queues') if 'unreadable' in f] if os.path.isdir(H+'/daemon/queues') else []; line('no queue file set aside','back on OLD',not aside,len(aside))
    say('runs by themselves after the start: bot chat',[asked(w) for w in ('WAITPLAIN','WAITREPLY','WAITOWN')],'running turn',[len(runs(w)) for w in ('READBYTURN','NOTREADYET')])
    W=('maple','readreply','beech','WAITPLAIN','WAITREPLY','WAITOWN','🚀'); once(c,S,W,'after birch','bot chat back on OLD'); once(c,A[0],('HOLDTOOL','READBYTURN','NOTREADYET'),'after willow','running turn back on OLD')
    say('turns that began with it: read by the turn',len(runs('READBYTURN')),'not yet read',len(runs('NOTREADYET')))
    for s in A[1:]: context(c,s,'later '+s[:8])
    line('all chats open and answer','back on OLD',all(any('later '+s[:8] in '\n'.join(u) for u in CTX) for s in A[1:])); line('pin','back on OLD',(mark(c,A[1]) or {}).get('kind')=='pinned'); BG=str(c.call('rho/bot/get',{})); line('the bot','back on OLD','Pip' in BG and 'cat' in BG)
    left=[len(json.loads(v)['messages']) for f,v in qfiles().items() if f.endswith('.json')]; line('nothing waits any more','back on OLD',not left,left)
    e=[l for l in errs() if re.search('could not read|cannot read|unknown field|corrupt|could not load|set aside',l,re.I)]; line('no file OLD could not read','back on OLD',not e,e[:4])
    c=to(NEW,'NEW again'); once(c,S,W+('after birch',),'last aspen','bot chat NEW again'); once(c,A[0],('HOLDTOOL','READBYTURN','NOTREADYET','after willow'),'last poplar','running turn NEW again'); say('kept after OLD wrote: bot look','look' in str(c.call('rho/bot/get',{})),'pin place',rows(c)[A[1]].get('place'))
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200]); print(open(X+'/daemon.out').read()[-500:])
finally:
    HOLD.set(); READ.set()
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); D[0] and D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
