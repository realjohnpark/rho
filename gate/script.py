"""script.py DIR OLD NEW SCRIPT.sh: the install script itself, on an own home: go and back, each with turns in the middle of an answer. Ends its daemon."""
import sys,os; OLD,NEW,SC=[os.path.abspath(a) for a in sys.argv[2:5]]; sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]
for a,b in (("H=X+'/home'; RT=X+'/rt'","H=X+'/user/.rho'; RT='/run/user/%d'%os.getuid()"),("for p in (X,H,RT,WS,","for p in (X,X+'/user',H,WS,"),("RHO_DAEMON_RUNTIME_DIR=RT","XDG_RUNTIME_DIR=RT")): assert src.count(a)==1,a; src=src.replace(a,b)
a="            if 'HOLDME' in last and q.get('tools'):"; assert src.count(a)==1; src=src.replace(a,"            if 'BGCMD' in last and q.get('tools') and q['messages'][-1]['role']!='tool':\n                ev({'role':'assistant','content':'x','tool_calls':[dict(index=0,id='c1',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='service',command='echo $$ > '+X+'/bgpid; while [ -d '+X+' ]; do sleep 0.3; done'))))]}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return\n"+a)
a='[web_search]'; assert src.count(a)==1; src=src.replace(a,'[behavior]\\npermission_mode = "bypass"\\n[web_search]')
exec(compile(src,'trial','exec')); import hashlib; HOOK=b'swap-index' in open(NEW,'rb').read()
U=X+'/user'; BD=U+'/.local/bin'; B=BD+'/rho'; E_=U+'/.rho-stack/stack.env'; R=X+'/restart'; W=X+'/build'; sha=lambda p: hashlib.sha256(open(p,'rb').read()).hexdigest(); ST=U+'/.local/state/setup/stopped.json'
for p in (BD+'/.own/'+sha(OLD),os.path.dirname(E_),R,W,os.path.dirname(ST),H+'/run'): os.makedirs(p,exist_ok=True)
for a,b in ((OLD,W+'/old'),(NEW,W+'/new'),(OLD,B),(OLD,BD+'/.own/'+sha(OLD)+'/rho')): shutil.copy2(a,b)
os.symlink(sha(OLD)+'/rho',BD+'/.own/rho'); open(E_,'w').write(f'OTHER=1\nRHO_OWN_BUILD=1\nRHO_OWN_BUILD_FILE={W}/old\nRHO_OWN_BUILD_SHA={sha(OLD)}\nLAST=2\n')
t=open(SC).read().replace('@R@',R).replace('@W@',W); t=re.sub(r'(?m)^NEW=.*$',f'NEW={W}/new NS={sha(NEW)} OLD={W}/old OS={sha(OLD)} E=$HOME/.rho-stack/stack.env',t); open(R+'/s.sh','w').write(t); shutil.copy2(next(p for p in (os.path.dirname(os.path.abspath(sys.argv[0]))+x for x in ('/queuecure.py','/../../queuecure.py')) if os.path.exists(p)),W+'/queuecure.py'); os.chmod(R+'/s.sh',0o755)
SE=dict(HOME=U,PATH='/usr/bin:/bin',USER='bench',RHO_CREDENTIAL_STORE='file')
OUT_=[]
def sh(*a): r=subprocess.run([R+'/s.sh',*a],env=SE,capture_output=True,text=True,timeout=1200); OUT_.append(r.stdout+r.stderr); print(''.join('   | '+l[:230]+'\n' for l in (r.stdout+r.stderr).splitlines()),end='',flush=True); return r
ver=lambda: sqlite3.connect('file:'+glob.glob(H+'/sessions/**/search.sqlite3',recursive=True)[0]+'?mode=ro',uri=True).execute('pragma user_version').fetchone()[0]
def jobs(): return {j['session']:j for j in (json.load(open(f)) for f in glob.glob(H+'/daemon/jobs/*.json')) if j.get('session')}
def step(way,c,rest):
    busy=[]
    for i in range(3): s=c.call('rho/session/new',dict(cwd=WS,environment={},setup={}))['session']; prompt(c,s,f'HOLDME {way} {i}'); busy.append(s)
    ck(wait(lambda: all(jobs().get(s,{}).get('state')=='running' for s in busy)),way+': three turns are running'); tid={s:jobs()[s]['turn']['id'] for s in busy}; p0=c.call('rho/daemon/status',{})['pid']
    if way=='go' and HOOK: f=H+'/run/swap-index'; open(f,'w').write('#!/bin/sh\necho ran >> "$HOME/.rho/run/swap-index.log"\n'); os.chmod(f,0o755)
    was_=os.stat(ST).st_mtime_ns if os.path.exists(ST) else 0; ck(sh('check',way).stdout.strip().endswith('check ok'),way+': check ok'); ck(sh('check','back' if way=='go' else 'go').returncode==1,way+': check of the other way is refused'); ck(was_==(os.stat(ST).st_mtime_ns if os.path.exists(ST) else 0),way+': a check writes nothing')
    a=time.time(); r=sh('0',way); ck(r.returncode==0 and f'RESULT {way} runs and answers' in r.stdout,f'{way}: the script ends well',f'{time.time()-a:.0f} s'); want=sha(NEW if way=='go' else OLD)
    c=C(); st=c.call('rho/daemon/status',{}); ck(sha(f'/proc/{st["pid"]}/exe')==want==sha(B)==sha(BD+'/.own/rho'),way+': the daemon, the live file and .own are the wanted file',(st['version'],'same process' if st['pid']==p0 else 'new process'))
    e=open(E_).read(); ck(f'RHO_OWN_BUILD_SHA={want}\n' in e and 'RHO_OWN_BUILD=1\n' in e and 'OTHER=1' in e and 'LAST=2' in e and f'RHO_OWN_BUILD_FILE={W}/{"new" if way=="go" else "old"}\n' in e,way+': stack.env')
    s_=json.load(open(ST)); ck(all(s_['sessions'].get(s)==tid[s] for s in busy) and not set(rest)&set(s_['sessions']) and time.time()-s_['stopped_at']<300,way+': stopped.json has the running turns with their ids and no one at rest',len(s_['sessions'])); v=sorted(glob.glob(R+'/turns-before-*.tsv'))[-1]; ck(all(s in open(v).read() for s in busy),way+': the .tsv too')
    ck(wait(lambda: all(jobs()[s]['state']=={'ended':'interrupted'} for s in busy),30),way+': the cut ones are interrupted',[jobs()[s]['state'] for s in busy]); return c
try:
    c=up(B); rest=[new(c,f'walnut{i}') for i in range(5)]; time.sleep(4); ck(wait(lambda: rest[0] in json.dumps(c.call('rho/session/search',dict(query='walnut0'))),60),'set up: search finds'); ck(ver()==9,'version 9 before')
    c=step('go',c,rest); HOOK and ck(open(H+'/run/swap-index.log').read()=='ran\n','go: the armed swap ran once'); c.call('rho/session/search',dict(query='walnut1')); ck(wait(lambda: ver()==10,60),'go: version 10 after a search'); x=new(c,'chestnut on new'); time.sleep(3)
    SURV=b'process-v1' in open(NEW,'rb').read(); live=lambda: os.path.exists('/proc/'+open(X+'/bgpid').read().strip())
    if SURV: new(c,'BGCMD'); ck(wait(lambda: os.path.exists(X+'/bgpid') and live(),30),'on NEW: a background command runs')
    BOT=None
    try:
        c.call('rho/bot/add',dict(name='Pip',face='cat')); BOT=c.call('rho/bot/open',{})['session']; prompt(c,BOT,'HOLDME bot'); time.sleep(3); ab=dict(message=dict(kind='tool_call',id='posted'),author='bot',text='Which one?',act=dict(kind='reply'))
        prompt(c,BOT,'WAITREPLY',queue=True,about=ab); prompt(c,BOT,'WAITPLAIN',queue=True); time.sleep(1); ABOUT=any(b'"about"' in open(f,'rb').read() for f in glob.glob(H+'/daemon/queues/*.json')); print('    a reply waits with the field about:',ABOUT)
    except RuntimeError as e: print('    no bot chat here',str(e)[:160]); ABOUT=False
    c=step('back',c,rest)
    if SURV: ck('a real stop' in OUT_[-1] and 'background commands left: 0' in OUT_[-1] and not live(),'back: the script really stopped the daemon, and the command ended')
    if BOT:
        n_=OUT_[-1]; ck(not ABOUT or '1 changed, the field removed from 1 messages' in n_,'back: the queue file was cured'); ck('set aside in the last 15 minutes: 0' in n_,'back: f9g set no queue file aside'); prompt(c,BOT,'after the way back birch'); w_=lambda: [al for al,t,l in list(REQ) if t and 'birch' in al]; wait(lambda: w_() and all(x in w_()[-1] for x in ('WAITREPLY','WAITPLAIN')),40); time.sleep(1); k_=[w_()[-1].count(x) if w_() else 0 for x in ('WAITREPLY','WAITPLAIN')]; ck(k_==[1,1],'back: the waiting reply and message are read exactly once',k_)
    ck(ver()==9,'back: version 9'); ck(not os.path.exists(H+'/run/swap-index'),'back: the armed swap is gone'); HOOK and ck(open(H+'/run/swap-index.log').read()=='ran\n','back: it did not run again'); ck(wait(lambda: x in json.dumps(c.call('rho/session/search',dict(query='chestnut'))) and rest[1] in json.dumps(c.call('rho/session/search',dict(query='walnut1'))),120),'back: search finds the old and the one made on NEW')
    if SURV:
        c=step('go',c,rest); c.call('rho/session/search',dict(query='walnut1')); wait(lambda: ver()==10,60); c=step('back',c,rest); ck('a real stop' not in OUT_[-1],'back a second time, no background command: in place'); ck(ver()==9,'back a second time: version 9')
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    try: print('stop',subprocess.run([B,'daemon','stop'],env=ENV,capture_output=True,text=True,timeout=90).returncode)
    except BaseException as e: print('stop',repr(e)[:100])
    subprocess.run(['pkill','-KILL','-f','^'+B+' daemon']); print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
