"""lostdone.py DIR BINARY [n=3] [how=restart|kill]: a worker reports done, gets more work, starts something, ends that turn without a report; then the daemon restarts (kill: kill -9, start again).
sub: a subagent. wf: a workflow. ses: a session of its own. rest: got no more work, must stay done all along. The others must never show as done unless they were told of the loss after the restart. Stand-in model, own home. Ends its daemon."""
import sys,os; OPT=dict(a.split('=') for a in sys.argv[3:]); K=int(OPT.get('n',3)); sys.argv=sys.argv[:3]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]
a=src.index("        try:\n            if 'HOLDME'"); b=src.index("        except OSError: pass",a)
new='''        try:
            ms=q['messages']; i=max(k for k,m in enumerate(ms) if m['role']=='user'); T=[m for m in ms[i+1:] if m['role']=='tool']
            say_=lambda t: (ev({"role":"assistant","content":t}),ev({},'stop'))
            call=lambda n,a: (ev({"role":"assistant","content":None,"tool_calls":[{"index":0,"id":"c%d"%len(ms),"type":"function","function":{"name":n,"arguments":json.dumps(a)}}]}),ev({},'tool_calls'))
            w=re.search(r'JOBONE-(\\d+)-(\\w+)\\.',al); boss='BOSSNEW ' in al
            if not q.get('tools'): say_("TITLE")
            elif boss:
                O=[k for k,m in enumerate(ms) if m['role']=='user' and re.search('BOSS(NEW|ASK) ',txt(m))]
                for k,o in enumerate(O):
                    m=re.search(r'BOSSNEW (\\d+) ',txt(ms[o])); t=[txt(x) for x in ms[o:(O+[len(ms)])[k+1]] if x['role']=='tool']
                    if t: BOSS.append(t[-1])
                    if m and t: IDS[int(m[1])]=(re.findall(r'[0-9a-f]{8}-[0-9a-f-]{27}',t[0]) or [None])[0]
                o=txt(ms[O[-1]]); n=re.findall(r'BOSSNEW (\\d+) (\\w+)\\.',o); g=re.findall(r'BOSSASK (\\d+) (\\S+)\\.',o); T=[m for m in ms[O[-1]:] if m['role']=='tool']
                if n and not T: call('sessions',dict(action='new',workspace=WS,agent='rep',prompt='JOBONE-%s-%s. do it'%n[-1]))
                elif g and not T: call('sessions',dict(action='prompt',session=g[-1][1],prompt='JOBTWO-%s. more work'%g[-1][0]))
                else: say_('NOTED')
            elif w:
                W.append((time.time(),int(w[1]),last)); kind=w[2]
                if 'JOBONE' in last: call('report_to_starter',dict(kind='done')) if kind!='plain' and not T else say_('first work is over')
                elif 'JOBTWO' in last:
                    if not T: call(*{'sub':('agent',dict(agent_id='explorer',prompt='SUBTASK-%s. look around'%w[1])),'wf':('codemode',dict(script='r=call_tool("workflow",{"action":"start","file":".rho/workflows/w%s.star"})\\nprint(r["is_error"],r["content"])'%w[1])),'ses':('sessions',dict(action='new',workspace=WS,prompt='SUBTASK-%s. look around'%w[1]))}[kind])
                    elif kind=='again' and len(T)==1: SUBR.append(txt(T[0])); call('report_to_starter',dict(kind='done'))
                    else: SUBR.append(kind+': '+txt(T[0])); ENDED.add(int(w[1])); kind=='wf' and SUB.add(int(w[1])); say_('I wait for it')
                else: say_('WOKEN')
            elif 'SUBTASK-' in al:
                SUB.add(int(re.search(r'SUBTASK-(\\d+)',al)[1])); ev({"role":"assistant","content":"looking. "})
                while True: time.sleep(.3); s.wfile.write(b': wait\\n\\n'); s.wfile.flush()
            else: say_('OTHER')
            s.wfile.write(b'data: [DONE]\\n\\n')
'''
W=[]; IDS={}; SUB=set(); ENDED=set(); BOSS=[]; SUBR=[]
exec(compile(src[:a]+new+src[b:],'trial','exec'))
os.makedirs(X+'/user/.rho/agents',exist_ok=True); open(X+'/user/.rho/agents/rep.md','w').write('---\ndescription: a worker that reports\nstarter_hears: reports\n---\n\nYou do one job.\n')
os.makedirs(WS+'/.rho/workflows',exist_ok=True)
for k in range(40): open(WS+f'/.rho/workflows/w{k}.star','w').write('def build(inputs):\n    return workflow(name="w%d", nodes=[command(name="s", argv=%s, cwd=".", timeout_seconds=900, max_output_bytes=1000)])\n\nWORKFLOW = define(inputs={}, build=build)\n'%(k,json.dumps(['/usr/bin/sleep','900'] if OPT.get('wf')=='sleep' else [os.path.realpath(sys.executable),'-c','import time; time.sleep(900)'])))
cfg=open(H+'/config.toml').read(); open(H+'/config.toml','w').write(cfg+'[behavior]\npermission_mode = "bypass"\ncredential_store = "file"\n')
def rows(c): return {x['session']:x for x in c.call('rho/session/list_detailed',dict(limit=100))['sessions']}
def done(x): m=x.get('mark') or {}; return m.get('kind')=='done' and x['updated_at']<=m['at']
def busy(c): return [j for j in c.call('rho/job/list',{}).get('jobs',[]) if j.get('session') in set(IDS.values())|{boss} and j.get('state') in ('running','starting','queued')]
try:
    c=up(F6); say(c.hello['daemon'].get('version')); at=dict(session=None); KIND=[k for k in ('sub','wf','ses','rest') for _ in range(K)]; HOW=OPT.get('how','restart')
    boss=c.call('rho/session/new',dict(cwd=WS,environment={},setup=dict(idle_wake='turn')))['session']; idle=lambda: wait(lambda: not busy(c),40)
    c.call('rho/session/attach',dict(session=boss,environment={},setup=dict(idle_wake='turn')))
    def tell(t):
        for _ in range(200):
            try: return c.call('rho/session/prompt',dict(session=boss,environment={},content=[dict(type='text',text=t)]))
            except RuntimeError as e:
                if 'in progress' not in str(e): raise
                time.sleep(.2)
        raise RuntimeError('the boss never came to rest')
    for k,kind in enumerate(KIND): idle(); tell(f'BOSSNEW {k} {kind}.'); wait(lambda: IDS.get(k),30)
    ck(all(IDS.get(k) for k in range(len(KIND))),'the boss started all workers',BOSS[-1][:200] if not all(IDS.get(k) for k in range(len(KIND))) else ''); assert all(IDS.get(k) for k in range(len(KIND))); wait(lambda: {w for _,w,_ in W}>=set(range(len(KIND)))); time.sleep(3); idle()
    r=rows(c); ck(all(done(r[IDS[k]]) for k,x in enumerate(KIND)),'after its report a worker is done in the list'); time.sleep(1.5)
    MORE=[k for k,x in enumerate(KIND) if x!='rest']
    for k in MORE: idle(); tell(f'BOSSASK {k} {IDS[k]}.'); wait(lambda: k in SUB and k in ENDED,30)
    if 'wfd' in OPT:
        for a in (['plan','.rho/workflows/w0.star'],): q=subprocess.run([F6,'workflow',*a],env=ENV,cwd=WS,capture_output=True,text=True); say((q.stdout+q.stderr)[:300]); y=(re.findall(r'plan id: (\S+)',q.stdout) or [''])[0]; q=subprocess.Popen([F6,'workflow','run',y,'--yes'],env=ENV,cwd=WS,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True); time.sleep(4); q.kill(); say(q.stdout.read()[:700]); say(os.popen('grep -i workflow '+H+'/logs/daemon.log | tail -5').read()[:900])
    for x in ('sub','wf','ses'): say(x,next((t[:260] for t in SUBR if t.startswith(x)),None))
    ck(SUB>=set(MORE) and ENDED>=set(MORE),'each works again: what it started runs, its own turn is over'); time.sleep(4); r=rows(c); cnt=lambda f: {x:sum(bool(f(k)) for k in range(len(KIND)) if KIND[k]==x) for x in ('sub','wf','ses','rest')}
    n=cnt(lambda k: done(r[IDS[k]])); say('shown as done before the restart:',n,'of',K); ck(n==dict(sub=0,wf=0,ses=0,rest=K),'before the restart: those at work active, those at rest done',n)
    def sample(t0,secs,tag):
        global c
        bad_,late,back=set(),set(),set()
        while time.time()-t0<secs:
            told={w for t,w,l in list(W) if t>t0 and 'JOB' not in l}; r=rows(c); d={k for k in range(len(KIND)) if done(r[IDS[k]])}
            bad_|={k for k in d if KIND[k]!='rest' and k not in told}; back|={k for k in range(len(KIND)) if KIND[k]=='rest' and k not in d}; late=d; time.sleep(.5)
        say(tag,'shown as done though its work was cut off and nobody told it:',cnt(lambda k: k in bad_),'| woken:',cnt(lambda k: k in told),'| done at the end:',cnt(lambda k: k in late),'of',K)
        for x in ('sub','wf','ses'): ck(not cnt(lambda k: k in bad_)[x],f'{tag} {x}: never done while its lost work is untold',cnt(lambda k: k in bad_)[x])
        ck(not back,tag+' rest: stays done',back); twice=[k for k in range(len(KIND)) if sum(1 for t,w,l in W if t>t0 and w==k and 'JOB' not in l)>1]; ck(not twice,tag+' none is woken twice',twice)
    t0=time.time()
    if HOW=='kill': D[0].kill(); D[0].wait(); c=up(F6)
    else: p=subprocess.run([F6,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=120); ck(p.returncode==0,'the restart ends well',(p.stdout+p.stderr)[-200:]); c=C()
    say('jobs that run after it:',len([j for j in c.call('rho/job/list',{}).get('jobs',[]) if j.get('state') in ('running','starting','queued')])); sample(t0,int(OPT.get('wait',110)),HOW)
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200]); print(open(X+'/daemon.out').read()[-600:])
finally:
    try: down(F6)
    except BaseException as e: print('stop',e); D[0] and D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
