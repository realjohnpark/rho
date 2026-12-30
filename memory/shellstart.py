"""shellstart.py DIR RHO TAG [n=100] [hogs=N per core] [reps=]: n sessions run `true` in a shell at once. Time from the model asking for the tool until the daemon sends its result, and how long rho/daemon/status takes meanwhile. First with free cores, then with hogs."""
import sys,os,time,threading,subprocess,collections
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(n=100,hogs=4,reps=4); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
ASK={}; DONE={}; BADT=[]
side.ASK=ASK; side.DONE=DONE; side.BADT=BADT
side.sub("            if 'HOLDME' in last","""            import side as Z
            if 'RUNTRUE' in last and q.get('tools'):
                w=re.search(r'RUNTRUE (\\S+)',last)[1]
                if q['messages'][-1]['role']!='tool':
                    s.wfile.flush(); Z.ASK[w]=time.time(); ev({"role":"assistant","content":"","tool_calls":[{"index":0,"id":"c"+uuid.uuid4().hex[:12],"type":"function","function":{"name":"bash","arguments":json.dumps({"command":"true"})}}]}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return
                Z.DONE.setdefault(w,time.time()); r=str(q['messages'][-1].get('content')); re.search('denied|not allowed|rror',r) and Z.BADT.append(r[:150])
            if 'HOLDME' in last""")
s=side.Side(X+'/s',B,O['n'],O['n'],dict(LD_PRELOAD=f'{HERE}/cores.so')); K=len(os.sched_getaffinity(0)); pc=lambda d,p: sorted(d)[min(len(d)-1,int(len(d)*p))]
for kind in ('cores free','machine full'):
    H=[subprocess.Popen(['/bin/sh','-c','while :; do :; done']) for _ in range(O['hogs']*K if kind=='machine full' else 0)]; time.sleep(3); all_=[]; st=[]
    for r in range(O['reps']):
        end=[0]
        def stat():
            c=side.R(s.g)
            while not end[0]: t=time.time(); c.call('rho/daemon/status',{},300); st.append(time.time()-t); time.sleep(.02)
        q=threading.Thread(target=stat); q.start(); W=[f'{kind[:4]}-{r}-{k}' for k in range(O['n'])]; C=[side.R(s.g) for _ in range(20)]
        def one(k): C[k%20].call('rho/session/prompt',dict(session=s.ids[k],environment={},content=[dict(type='text',text=f'RUNTRUE {W[k]} now')]),300)
        t=[threading.Thread(target=one,args=(k,)) for k in range(O['n'])]; [x.start() for x in t]; [x.join() for x in t]; a=time.time()
        while not all(w in DONE for w in W) and time.time()-a<240: time.sleep(.05)
        end[0]=1; q.join(); [c.close() for c in C]; miss=[w for w in W if w not in DONE]
        if miss: print('FAIL',TAG,kind,'no result for',len(miss),flush=True)
        r and all_.extend(DONE[w]-ASK[w] for w in W if w in DONE); time.sleep(3)
    print(f'RESULT {TAG} | {kind}, {K} cores, {len(H)} hogs | {O["n"]} times `true` at once | n {len(all_)} | median {pc(all_,.5)*1000:.0f} ms | p95 {pc(all_,.95)*1000:.0f} ms | slowest {max(all_)*1000:.0f} ms || status meanwhile: median {pc(st,.5)*1000:.0f} ms, p95 {pc(st,.95)*1000:.0f}, slowest {max(st)*1000:.0f}',flush=True); [h.kill() for h in H]
print('tools that failed',len(BADT),BADT[:2]); subprocess.run(['timeout','60',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); sys.stdout.flush(); os._exit(bool(BADT))
