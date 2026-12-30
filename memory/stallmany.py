"""stallmany.py DIR BIN TAG [sec=60 paths=all|own]: the disk takes no writes for sec seconds; in that time 100 background commands end and 100 are to start. Do an unrelated session, the list and status keep answering, and does every result come once after it? paths=own: only the daemon's own files stand still, not the sessions'"""
import sys,os,time,threading,json,struct,mmap,collections,shutil
X=os.path.abspath(sys.argv[1]); B0=os.path.abspath(sys.argv[2]); TAG=sys.argv[3]; O=dict(sec='60',paths='all'); O.update(a.split('=') for a in sys.argv[4:]); SEC=int(O['sec'])
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); OUT=X+'/o'; os.makedirs(OUT); B=X+'/rho'; shutil.copy2(B0,B); import side; ME=os.getpid(); print(TAG,O,flush=True)
word=lambda k,i: f'bg-{ME}-{k}-{i}.'
def calls(k): return [dict(index=i,id=f'call_{k}_{i}',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='task',command=f'echo $$ > {OUT}/ran-{k}-{i}; while [ ! -e {OUT}/go{1 if k<10 else 2} ]; do sleep 0.3; [ -d {OUT} ] || exit 8; done; echo W""{word(k,i)}')))) for i in range(10)]
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub('heard(al,last)',"heard(json.dumps(q['messages']),last)")
sub("            sp=re.search(","            br=re.search(r'BGRUN (\\d+)',last)\n            if br and q.get('tools') and q['messages'][-1]['role']!='tool':\n                ev({'role':'assistant','content':'starting. ','tool_calls':CALLS(int(br[1]))}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return\n            sp=re.search(")
sub("[web_search]","[behavior]\\npermission_mode = \"bypass\"\\n[web_search]"); sub("X=os.path.abspath(sys.argv[1]);","CALLS=None; X=os.path.abspath(sys.argv[1]);")
CTL=X+'/ctl'; side.slow(CTL,0); P='/daemon/jobs,/daemon/queues,/process-v1'+(',/sessions/' if O['paths']=='all' else '')
s=side.Side(X+'/d',B,60,60,dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH=P)); s.g['CALLS']=calls; c=side.R(s.g)
def ask(k): c.call('rho/session/prompt',dict(session=s.ids[k],environment={},content=[dict(type='text',text=f'BGRUN {k}')]),SEC+60)
ran=lambda a,b: sum(os.path.exists(f'{OUT}/ran-{k}-{i}') for k in range(a,b) for i in range(10)); have=lambda a,b: sum(s.most.get('W'+word(k,i),0)>0 for k in range(a,b) for i in range(10))
for k in range(10): ask(k)
a=time.time()
while ran(0,10)<100 and time.time()-a<90: time.sleep(.2)
print(f'AT {TAG} {ran(0,10)} of the 100 that are to end run',flush=True); time.sleep(6); s.PH='1 calm'
th=[threading.Thread(target=f,args=z,daemon=True) for f,z in ((s.ask,('list','rho/session/list_detailed',dict(limit=1000),.5)),(s.ask,('status','rho/daemon/status',{},.5)),(s.ask,('attach an unrelated session','rho/session/attach',dict(session=s.ids[50],environment={},setup=dict(idle_wake='turn')),.5)),(s.talk,('un',0,s.ids[30:34])))]
[t.start() for t in th]; time.sleep(25); s.PH='2 stall'; T0=time.time(); f=os.open(CTL,os.O_RDWR); m=mmap.mmap(f,4096); os.close(f); struct.pack_into('<2Q',m,64,int(1e11),int((T0%1e5+SEC)*1e6)); time.sleep(1)
open(OUT+'/go1','w').close(); ERR=collections.Counter()
def go(k):
    t=time.time()
    try: ask(k); s.M['2 stall','start: prompt accepted'].append(time.time()-t)
    except Exception as e: ERR[repr(e)[:110]]+=1
q=[threading.Thread(target=go,args=(k,)) for k in range(10,20)]; [t.start() for t in q]
for w in (10,30,SEC-3):
    time.sleep(max(0,T0+w-time.time())); print(f'AT {TAG} {w} s into the stall: started {ran(10,20)} of 100, results the model has {have(0,10)} of 100',flush=True)
time.sleep(max(0,T0+SEC-time.time())); s.PH='3 after'; side.slow(CTL,0); [t.join() for t in q]
a=time.time(); z=0
while time.time()-a<90 and (ran(10,20)<100 or have(0,10)<100): time.sleep(.2)
print(f'AT {TAG} {time.time()-a:.1f} s after the stall: started {ran(10,20)} of 100, results the model has {have(0,10)} of 100, errors at the start {dict(ERR)}',flush=True)
open(OUT+'/go2','w').close(); a=time.time()
while time.time()-a<90 and have(10,20)<100: time.sleep(.2)
time.sleep(5); s.stop=True; time.sleep(2); s.show(('1 calm','2 stall','3 after')); print('ERRORS',TAG,dict(s.err),flush=True)
n=collections.Counter(min(2,s.most.get('W'+word(k,i),0)) for k in range(20) for i in range(10)); lost=[w for w in s.sent if w not in s.first]
print(f'RESULTS {TAG} of 200: once {n[1]} | twice {n[2]} | never {n[0]} | messages of the unrelated sessions never asked {len(lost)} of {len(s.sent)}',flush=True)
print('PASS' if n[1]==200 and not lost and not ERR else 'FAIL',TAG,flush=True)
import subprocess; subprocess.run(['timeout','90',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); shutil.rmtree(OUT,ignore_errors=True); os._exit(0)
