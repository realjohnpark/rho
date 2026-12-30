"""wakecheck.py DIR BINARY [n=3]: workers with `starter_hears: reports`, started and prompted by a boss session, each with a subagent running as `rho daemon restart` comes.
silent: reported done, got new work, started a subagent, ended its turn telling nothing. Must be active in the list meanwhile, and woken after the restart.
plain: never reported. The same. again: like silent, but reported done once more in that turn. Must not be woken. Stand-in model, own home. Ends its daemon."""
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
                    if not T: call('agent',dict(agent_id='explorer',prompt='SUBTASK-%s. look around'%w[1]))
                    elif kind=='again' and len(T)==1: SUBR.append(txt(T[0])); call('report_to_starter',dict(kind='done'))
                    else: SUBR.append(txt(T[0])); ENDED.add(int(w[1])); say_('I wait for the subagent')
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
cfg=open(H+'/config.toml').read(); open(H+'/config.toml','w').write(cfg+'[behavior]\npermission_mode = "bypass"\ncredential_store = "file"\n')
def rows(c): return {x['session']:x for x in c.call('rho/session/list_detailed',dict(limit=100))['sessions']}
def done(x): m=x.get('mark') or {}; return m.get('kind')=='done' and x['updated_at']<=m['at']
def busy(c): return [j for j in c.call('rho/job/list',{}).get('jobs',[]) if j.get('session') in set(IDS.values())|{boss} and j.get('state') in ('running','starting','queued')]
try:
    c=up(F6); say(c.hello['daemon'].get('version')); at=dict(session=None); KIND=[k for k in ('silent','plain','again') for _ in range(K)]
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
    r=rows(c); ck(all(done(r[IDS[k]]) for k,x in enumerate(KIND) if x!='plain'),'after its report a worker is done in the list'); time.sleep(1.5)
    for k,_ in enumerate(KIND): idle(); tell(f'BOSSASK {k} {IDS[k]}.'); wait(lambda: k in SUB and k in ENDED,30)
    ck(SUB>=set(range(len(KIND))) and ENDED>=set(range(len(KIND))),'each works again: a subagent runs, its own turn is over',(SUBR[-1:] or BOSS[-1:])[0][:200] if len(SUB)<len(KIND) else ''); time.sleep(4); r=rows(c)
    st={k:done(r[IDS[k]]) for k in range(len(KIND))}; say('shown as done while the subagent runs:',{x:sum(st[k] for k in st if KIND[k]==x) for x in ('silent','plain','again')},'of',K)
    ck(not any(st[k] for k in st if KIND[k]=='silent'),'silent: active in the list while its subagent runs'); ck(not any(st[k] for k in st if KIND[k]=='plain'),'plain: active in the list while its subagent runs')
    early=[w for t,w,l in W if 'JOB' not in l]; ck(not early,'none was woken before the restart',early)
    t0=time.time(); p=subprocess.run([F6,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=120); ck(p.returncode==0,'the restart ends well',(p.stdout+p.stderr)[-200:]); c=C()
    need={k for k,x in enumerate(KIND) if x!='again'}; up_=lambda: {w for t,w,l in W if t>t0 and 'JOB' not in l}; wait(lambda: up_()>=need,int(OPT.get('wait',150))); say('last awaited wake after %.0f s'%(max([t for t,_,_ in W if t>t0] or [t0])-t0)); time.sleep(25)
    n={x:sum(k in up_() for k in range(len(KIND)) if KIND[k]==x) for x in ('silent','plain','again')}; say('woken after the restart:',n,'of',K,'each')
    ck(n['silent']==K,'silent: every one is woken',n['silent']); ck(n['plain']==K,'plain: every one is woken',n['plain']); ck(n['again']==0,'again: none is woken',n['again'])
    wait(lambda: not busy(c),30); time.sleep(4); r=rows(c); after={x:sum(done(r[IDS[k]]) for k in range(len(KIND)) if KIND[k]==x) for x in ('silent','plain','again')}; say('shown as done after the lost subagent was told:',after,'of',K)
    'after' in OPT and ck(after['silent']==K and after['plain']==0,'silent: done again once nothing it started runs and it was told',after)
    ck(all('SUBTASK' in l or re.search(r'subagent',l,re.I) for t,_,l in W if t>t0 and 'JOB' not in l),'the wake tells of the subagent'); twice=[k for k in need if sum(1 for t,w,l in W if t>t0 and w==k and 'JOB' not in l)>1]; ck(not twice,'none is woken twice',twice)
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200]); print(open(X+'/daemon.out').read()[-600:])
finally:
    try: down(F6)
    except BaseException as e: print('stop',e); D[0] and D[0].kill()
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
