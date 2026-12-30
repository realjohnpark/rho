"""steerback.py DIR A B TAG [rounds=8 per=6 hogs=0 late=0]: a message sent for a running turn waits as A is stopped (`daemon stop`); B starts on the same home. 20 s later the person sends another message. Is the waiting one read, when, and where is it meanwhile?"""
import sys,os,time,subprocess,threading,glob,json,collections,re
HERE=os.path.dirname(os.path.abspath(__file__)); X,A,B2=map(os.path.abspath,sys.argv[1:4]); TAG=sys.argv[4]; O=dict(rounds=8,per=6,hogs=0); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[5:])}); a_=sys.argv; sys.argv=['x',X,A]
g=dict(__file__=HERE+'/base.py',__name__='base'); exec(open(HERE+'/base.py').read(),g); sys.argv=a_; REQ,HOLD,up,down,C,H=(g[k] for k in ('REQ','HOLD','up','down','C','H')); hog=[subprocess.Popen(['sh','-c','while :; do :; done']) for _ in range(O['hogs'])]; print(TAG,O,flush=True)
at=lambda w,f: next((i for i,(al,t,l) in enumerate(list(REQ)) if t and w in (l if f else al)),None)
def wait(f,t):
    a=time.time()
    while time.time()-a<t:
        if f(): return time.time()-a
        time.sleep(.1)
def files(s): return [open(f,errors='replace').read()[:700] for f in glob.glob(H+'/daemon/queues/**',recursive=True) if os.path.isfile(f) and s in f]
SET=dict(idle_wake='turn'); R=collections.Counter(); SLOW=[]
for r in range(O['rounds']):
    HOLD.clear(); c=up(A); S=[]
    for k in range(O['per']):
        s=c.call('rho/session/new',dict(cwd=g['WS'],environment={},setup=SET))['session']; S.append(s); g['prompt'](c,s,f'first words {r}-{k}.')
    wait(lambda: all(at(f'first words {r}-{k}.',1) is not None for k in range(O['per'])),60); time.sleep(2)
    for k,s in enumerate(S): g['prompt'](c,s,f'HOLDME long {r}-{k}.')
    ok=wait(lambda: all(at(f'HOLDME long {r}-{k}.',1) is not None for k in range(O['per'])),60); time.sleep(1); sent={}
    for k,s in enumerate(S): sent[k]=g['prompt'](c,s,f'STEERED willow {r}-{k}.',queue=True,steer=True)
    q0=[files(s) for s in S]; e=down(A); q1=[files(s) for s in S]; c=up(B2); HOLD.set(); t0=time.time(); att={}
    for k,s in enumerate(S): att[k]=c.call('rho/session/attach',dict(session=s,environment={},setup=SET))
    time.sleep(20); early=[at(f'STEERED willow {r}-{k}.',0) is not None for k in range(O['per'])]; err={}
    for k,s in enumerate(S):
        try: g['prompt'](c,s,f'next after stop cedar {r}-{k}.')
        except Exception as x: err[k]=repr(x)[:200]
    for k,s in enumerate(S):
        w=f'STEERED willow {r}-{k}.'; ce=f'cedar {r}-{k}.'; tc=wait(lambda: at(ce,0) is not None,40); inst=at(w,0) is not None; ts=wait(lambda: at(w,0) is not None,40); late=None; R['already read as the next message was asked' if inst else 'read only after the next message']+=1
        if ts is None: late=wait(lambda: at(w,0) is not None,90); tc=wait(lambda: at(ce,0) is not None,30)
        how='read before the next message' if early[k] else 'read with the next message' if ts is not None else f'LATE' if late is not None else 'NEVER'
        n=sum(t and w in l for _,t,l in list(REQ)); R[how]+=1; R['next message asked' if tc is not None else 'NEXT MESSAGE NOT ASKED']+=1; R[f'as last message of a request x{n}']+=1
        if how in ('LATE','NEVER') or tc is None: print(f'  BAD {TAG} {r}-{k}: {how} {late}, next message {tc} {err.get(k)} | sent {json.dumps(sent[k])[:160]} | file before the stop {q0[k]} | after it {q1[k]} | file now {files(s)} | attached: {re.findall(chr(34)+"(?:queue|held|messages)"+chr(34)+".{0,200}",json.dumps(att[k]))[:2]}',flush=True)
    print(f'ROUND {TAG} {r}: stop {e}, holding {ok is not None}, queue files before the stop {sum(map(bool,q0))}, after {sum(map(bool,q1))} | {dict(R)}',flush=True); down(B2)
print('SUM',TAG,dict(R)); print('PASS' if not R['NEVER'] and not R['LATE'] and not R['NEXT MESSAGE NOT ASKED'] else 'FAIL',TAG,'each waiting message is read once a person writes again',flush=True); [h.kill() for h in hog]; os._exit(0)
