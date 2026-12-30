"""hook.py DIR OLD NEW: what NEW does with ~/.rho/run/swap-index at its start: no file, a quick one, one that fails, one that can't be run, one that hangs and ends itself after 5 s. A fresh process and in place each; how long until the daemon answers. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
F=H+'/run/swap-index'; N=H+'/run/ran'
log=lambda: open(H+'/logs/daemon.log',errors='replace').read().count('the swap of the search index')
def script(body,mode=0o755):
    os.makedirs(H+'/run',exist_ok=True)
    for p in (F,N):
        if os.path.exists(p): os.unlink(p)
    if body is not None: open(F,'w').write(body); os.chmod(F,mode)
CASES=(('one that leaves a child with its output','#!/bin/sh\necho x >> '+N+'\nsleep 40 &\n',0o755,0,1.5,1),('no file',None,0o755,0,1.5,0),('a quick one','#!/bin/sh\necho x >> '+N+'\n',0o755,0,1.5,1),('one that fails','#!/bin/sh\necho x >> '+N+'\nexit 3\n',0o755,0,1.5,1),('one that may not run','#!/bin/sh\necho x >> '+N+'\n',0o644,0,1.5,0),('one that hangs, 5 s limit of its own','#!/bin/sh\necho x >> '+N+'\nexec timeout -k 1 5 sleep 1000\n',0o755,4.5,8,1))
try:
    script(None); put(NEW); c=up(B); s=new(c,'walnut one'); ck(wait(lambda: any('walnut' in l for _,_,l in list(REQ)),30),'set up')
    for name,body,mode,lo,hi,ran in CASES:
        for how in ('fresh process','in place'):
            script(body,mode); n0=log(); a=time.time()
            if how=='in place': r=subprocess.run([B,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=120); ck(r.returncode==0,f'{name}, {how}: restart ends well',(r.stdout+r.stderr)[-120:]); c=C()
            else: ck(down(B)==0,f'{name}, {how}: stops'); a=time.time(); c=up(B)
            t=time.time()-a; k=len(open(N).read().split()) if os.path.exists(N) else 0
            ck(lo<=t<=hi,f'{name}, {how}: answers in time','%.2f s'%t); ck(k==ran,f'{name}, {how}: script ran {ran} times',k); ck(log()-n0==(0 if body is None else 1),f'{name}, {how}: said in the log',log()-n0); ck(s in json.dumps(c.call('rho/session/list_detailed',dict(limit=10))),f'{name}, {how}: lists the session'); w=f'{name.replace(" ","").replace(",","")}{how[:2]}q'; prompt(c,s,w); ck(wait(lambda: any(w in l for _,_,l in list(REQ)),30),f'{name}, {how}: the session goes on')
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    script(None)
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
