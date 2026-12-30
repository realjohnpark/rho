"""mockturn.py DIR BINARY: one turn against a mock provider: prompt, bash call, process task, its result, answer. Also the niceness of the commands, and what a settings change writes to config.toml. Ends its daemon."""
import sys,os; sys.argv=[sys.argv[0],sys.argv[1],sys.argv[2]]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]
a=src.index("        try:\n            if 'HOLDME'"); b=src.index("        except OSError: pass",a)
new='''        try:
            ms=q['messages']; T=[m for m in ms if m['role']=='tool']; SEEN.append(ms); names={t['function']['name'] for t in q.get('tools') or []}; NAMES.update(names)
            call=lambda i,n,a: (ev({"role":"assistant","content":None,"tool_calls":[{"index":0,"id":i,"type":"function","function":{"name":n,"arguments":json.dumps(a)}}]}),ev({},'tool_calls'))
            if not names or 'DOTOOLS' not in al: ev({"role":"assistant","content":"TITLE"}); ev({},'stop')
            elif len(T)==0: call('c1','bash',{"command":"echo BASH-RAN-$((40+2)) nice=$(nice)"})
            elif len(T)==1: call('c2','process',{"action":"start","kind":"task","command":"sleep 2; echo TASK-RAN-$((40+3)) nice=$(nice)"})
            else: ev({"role":"assistant","content":"FINAL-GOT-TASK" if 'TASK-RAN-43' in al or any('TASK-RAN-43' in txt(m) for m in T) else "FINAL-WAITING"}); ev({},'stop')
            s.wfile.write(b'data: [DONE]\\n\\n')
'''
exec(compile(src[:a]+new+src[b:],'trial','exec')) if False else None
SEEN=[]; NAMES=set(); exec(compile(src[:a]+new+src[b:],'trial','exec'))
try:
    c=up(F6); s=new(c,'DOTOOLS please'); f=lambda: open(glob.glob(f'{H}/sessions/*/*{s}/session.jsonl')[0]).read()
    ck(wait(lambda:'FINAL-GOT-TASK' in f(),60),'the turn ends, after the task result woke the session'); x=f()
    ck('BASH-RAN-42' in x,'bash result in the transcript'); ck('TASK-RAN-43' in x,'process task result in the transcript')
    ck(any('BASH-RAN-42' in txt(m) for r in SEEN for m in r if m['role']=='tool'),'bash result reached the model'); ck(any('TASK-RAN-43' in txt(m) for r in SEEN for m in r),'task result reached the model')
    import re as _r; say('daemon niceness',os.getpriority(os.PRIO_PROCESS,D[0].pid),'commands',sorted(set(_r.findall(r'RAN-(?:42|43) nice=(-?\d+)',x)))); say('requests',len(SEEN),'tools offered',len(NAMES))
    before=open(H+'/config.toml').read()
    r=subprocess.run([F6,'config','--help'],env=ENV,capture_output=True,text=True); say('config help',(r.stdout+r.stderr)[-500:].replace('\n',' | '))
    try:
        SET=json.loads(os.environ.get('SETCALL','null'))
        if SET:
            for ns in (dict(kind='agent'),):
                try: g=c.call('rho/config/get',dict(namespace=ns)); break
                except RuntimeError as e: say(ns,e)
            say('get',json.dumps(g)[:300]); rev=g.get('revision') or g['layers'][0]['revision']; say('set',json.dumps(c.call('rho/config/set',dict(namespace=ns,layer='global',revision=rev,changes=[dict(op='set',key=k,value=v) for k,v in SET.items()])))[:200])
    except Exception as e: say('settings call',e)
    now=open(H+'/config.toml').read(); say('config changed',now!=before,[l for l in now.splitlines() if l not in before.splitlines()]); ck('niceness' not in now,'no tool_niceness written by itself')
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)); print(open(X+'/daemon.out').read()[-600:])
finally:
    try: down(F6)
    except BaseException as e: print('stop',e); D[0] and D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS')
sys.exit(bool(bad))
