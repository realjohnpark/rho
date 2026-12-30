"""bg.py DIR OLD NEW TAG [n= per= stall= idle=]: background commands over `rho daemon restart` from OLD to the file NEW. n commands in n/per sessions: every per-th a server on a port (service), the next one waits on a connection for its answer as a queue's client does, the others wait for a file. Half end while the daemon is away, half later. Counts what goes on, results that come once, twice or never, what is left over, and what the helpers cost."""
import sys,os,time,threading,subprocess,struct,mmap,glob,shutil,socket,json,re,collections
X=os.path.abspath(sys.argv[1]); OLD,NEW=map(os.path.abspath,sys.argv[2:4]); TAG=sys.argv[4]; O=dict(n=200,per=10,stall=0,idle=60,show=0,go=500,tell=-1,stop=0,again=0); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[5:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); B=X+'/rho'; OUT=X+'/o'; os.makedirs(OUT); ME=os.getpid(); import side
def put(f): shutil.copy2(f,B+'.next'); os.rename(B+'.next',B)
put(OLD); CMD={}; S=O['n']//O['per']; ALL=[(k,i) for k in range(S) for i in range(O['per'])]
Q=socket.create_server(('127.0.0.1',0),backlog=512); WAIT={}
def queue():
    while True:
        c,_=Q.accept(); WAIT[c.makefile('r').readline().strip()]=c
threading.Thread(target=queue,daemon=True).start()
open(X+'/server.py','w').write("""import sys,os,socket,threading,time
o,k,i,w,end=sys.argv[1:6]; s=socket.create_server(('127.0.0.1',0)); open(f'{o}/ran-{k}-{i}','a').write(f'{os.getpid()}\\n'); open(f'{o}/port-{k}.new','w').write(str(s.getsockname()[1])); os.rename(f'{o}/port-{k}.new',f'{o}/port-{k}')
def loop():
    while True:
        c,_=s.accept(); c.sendall(b'here'); c.close()
threading.Thread(target=loop,daemon=True).start()
while not (end=='1' and os.path.exists(o+'/go2')):
    time.sleep(.2)
    if not os.path.isdir(o): sys.exit(8)
print('W'+w,flush=True)
""")
open(X+'/client.py','w').write("""import sys,os,socket
o,k,i,w,port=sys.argv[1:6]; s=socket.create_connection(('127.0.0.1',int(port))); open(f'{o}/ran-{k}-{i}','a').write(f'{os.getpid()}\\n'); s.sendall(f'{k}-{i}\\n'.encode()); r=s.makefile('r').readline().strip(); print('W'+w if r=='done' else 'CUT OFF',flush=True); sys.exit(0 if r=='done' else 9)
""")
word=lambda k,i: f'bg-{ME}-{k}-{i}.'
def kind(k,i): j=(k*O['per']+i)%10 if O['per']<10 else i; return 'server' if j==0 else 'client' if j==1 else 'early' if j%2 else 'late'
odd=lambda k: (k if O['per']>=10 else k*O['per']//10)%2
def early(k,i): return kind(k,i)=='early' or kind(k,i)=='client' and not odd(k)
for k,i in ALL:
    t=kind(k,i); w=word(k,i)
    CMD[k,i]=f'exec python3 {X}/server.py {OUT} {k} {i} {w} {odd(k)}' if t=='server' else f'exec python3 {X}/client.py {OUT} {k} {i} {w} {Q.getsockname()[1]}' if t=='client' else f'echo $$ >> {OUT}/ran-{k}-{i}; while [ ! -e {OUT}/go{1 if t=="early" else 2} ]; do sleep 0.3; [ -d {OUT} ] || exit 8; done; echo date +%s.%N > {OUT}/end-{k}-{i}; echo W""{w}'
if os.environ.get('SLOT'): CMD[0,2]=f'echo $$ >> {OUT}/ran-0-2; export HOME={os.environ["HOME"]} PATH={os.environ["PATH"]}; cd {os.environ["SLOT"]}; exec build-slot --no-git --quick --cpus 1 --mem 1 --priority check --name rho-restart-trial-{ME} -- bash -c \'sleep 25; echo W""{word(0,2)}\''
SRV=[q for q in ALL if kind(*q)=='server']
def calls(k):
    if k<0: return [dict(index=0,id=f'call_done_{-k}',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='task',command=f'echo W""bgdone-{ME}-0-{-k}.'))))]
    return callsof(k)
def callsof(k): return [dict(index=i,id=f'call_{k}_{i}',type='function',function=dict(name='process',arguments=json.dumps(dict(action='start',kind='service' if kind(k,i)=='server' else 'task',command=CMD[k,i])))) for i in range(O['per'])]
def sub(a,b): assert side.SRC.count(a)==1,a; side.SRC=side.SRC.replace(a,b)
sub('heard(al,last)',"heard(json.dumps(q['messages']),last)")
sub("            sp=re.search(","            br=re.search(r'BGRUN (-?\\d+)',last)\n            if br and q.get('tools') and q['messages'][-1]['role']!='tool':\n                ev({'role':'assistant','content':'starting. ','tool_calls':CALLS(int(br[1]))}); ev({},'tool_calls'); s.wfile.write(b'data: [DONE]\\n\\n'); return\n            sp=re.search(")
sub("[web_search]","[behavior]\\npermission_mode = \"bypass\"\\n[web_search]")
sub("'daemon','run']",f"'daemon','run','--unload-idle-after','{O['idle']}s']")
sub("X=os.path.abspath(sys.argv[1]);","CALLS=None; X=os.path.abspath(sys.argv[1]);")
d=X+'/d'; CTL=X+'/ctl'; side.slow(CTL,0)
s=side.Side(d,B,S+40,S+40,dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/daemon/queues,/sessions/,/process-v1')); s.g['CALLS']=calls; H=s.g['H']
def pids(): return {(k,i): [int(p) for p in open(f'{OUT}/ran-{k}-{i}').read().split()] for k,i in ALL if os.path.exists(f'{OUT}/ran-{k}-{i}')}
def live(p):
    try: return open(f'/proc/{p}/stat').read().rsplit(')',1)[1].split()[0] not in 'ZX'
    except OSError: return False
def helpers():
    r=[]
    for q in glob.glob('/proc/[0-9]*'):
        try:
            if open(q+'/cmdline','rb').read().startswith(b'rho-process-v1') and os.path.samefile(q+'/cwd',H): r.append(q)
        except OSError: pass
    return r
def mem(ps,key):
    n=0
    for q in ps:
        try: n+=int(re.search(key+r':\s+(\d+)',open(q+'/smaps_rollup').read())[1])
        except (OSError,TypeError): pass
    return n/1024
def port(k):
    try: c=socket.create_connection(('127.0.0.1',int(open(f'{OUT}/port-{k}').read())),3); r=c.recv(9); c.close(); return r==b'here'
    except (OSError,ValueError): return False
def daemon():
    for q in glob.glob('/proc/[0-9]*'):
        try:
            if os.path.dirname(os.readlink(q+'/exe'))==X and b'\0daemon\0run' in open(q+'/cmdline','rb').read(): return q
        except OSError: pass
def census(name):
    P=pids(); hs=helpers(); dm=daemon(); al={t:sum(any(map(live,v)) for (k,i),v in P.items() if kind(k,i)==t) for t in ('early','late','client','server')}
    print(f'AT {TAG} {name}: commands alive {sum(al.values())} of {O["n"]} {al} | started twice {sum(len(v)>1 for v in P.values())} | ports that answer {sum(port(k) for k,i in SRV)} of {len(SRV)} | helpers {len(hs)}, own memory {mem(hs,"Private_Dirty"):.0f} MB, share-counted {mem(hs,"Pss"):.0f} MB, threads {sum(len(os.listdir(q+"/task")) for q in hs if os.path.exists(q))} | daemon {mem([dm],"Pss") if dm else 0:.0f} MB | files in process-v1 {len(os.listdir(H+"/process-v1")) if os.path.isdir(H+"/process-v1") else 0}',flush=True)
c=side.R(s.g); a=time.time(); ask=lambda c,x,t: c.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=t)]),120)
for k in range(S): ask(c,s.ids[k],f'BGRUN {k}')
for k in range(1,21): ask(c,s.ids[S+k-1],f'Wbgidle-{ME}-0-{k}. BGRUN {-k}'); ask(c,s.ids[S+19+k],f'Wbgidle-{ME}-1-{k}. hello')
while time.time()-a<120 and len(pids())<O['n']: time.sleep(.2)
print(f'AT {TAG} all {len(pids())} commands started after {time.time()-a:.1f} s',flush=True); time.sleep(8); census('before the restart')
print(f'AT {TAG} finished chats: results of their own commands seen before the restart {sum(s.most.get(f"Wbgdone-{ME}-0-{k}.",0) for k in range(1,21))} of 20',flush=True); IDLE=[f'Wbgidle-{ME}-{g}-{k}.' for g in (0,1) for k in range(1,21)]; idle0={w:s.every[w] for w in IDLE}; put(NEW); per=100000
if O['stall']: f=os.open(CTL,os.O_RDWR); m=mmap.mmap(f,4096); os.close(f); struct.pack_into('<2Q',m,64,int(per*1e6),int((time.time()%per+O['stall'])*1e6)); time.sleep(1)
old=daemon(); a=time.time(); r=subprocess.Popen([B,'daemon','stop' if O['stop'] else 'restart'],env=s.g['ENV'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
time.sleep(O['go']/1000); open(OUT+'/go1','w').close(); GO=time.time(); [WAIT[f'{k}-{i}'].sendall(b'done\n') for k,i in ALL if kind(k,i)=='client' and early(k,i)]
says=r.communicate(timeout=150)[0].strip().replace('\n',' ')[:200]; print(f'AT {TAG} restart done after {time.time()-a:.1f} s, exit {r.returncode}: {says}',flush=True); side.slow(CTL,0)
if O['stop']: s.g['up'](B)
c=side.R(s.g); time.sleep(3); census('after the restart'); os.environ.get('SLOT') and print(f'AT {TAG} the build-slot client lives: {any(map(live,pids().get((0,2),[])))}',flush=True)
tell=(S*3)//4 if O['tell']<0 else O['tell']; back=time.time()
for x in s.ids[S:S+30]: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60)
for x in s.ids[:tell]: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60)
def got(ks,f): return sum(s.most.get('W'+word(k,i),0)>0 for k,i in ALL if k in ks and f(k,i))
A=range(tell); U=range(tell,S); time.sleep(20)
fin=lambda k,i: early(k,i); alive_then={q:any(map(live,v)) for q,v in pids().items()}
print(f'AT {TAG} 20 s after clients attached to {tell} of {S} sessions: results of commands that ended while the daemon was away {got(A,fin)} of {sum(fin(k,i) for k,i in ALL if k in A)}',flush=True)
open(OUT+'/go2','w').close(); [WAIT[f'{k}-{i}'].sendall(b'done\n') for k,i in ALL if kind(k,i)=='client' and not early(k,i) and alive_then.get((k,i)) and f'{k}-{i}' in WAIT]
end=time.time()+O['idle']+90+(S-tell)*6; exp=[(k,i) for k,i in ALL if kind(k,i)!='server']
quiet=[0,time.time()]
while time.time()<end and got(range(S),lambda k,i: kind(k,i)!='server')<len(exp):
    time.sleep(2); g=got(range(S),lambda k,i: kind(k,i)!='server')
    if g!=quiet[0]: quiet=[g,time.time()]
    if time.time()-quiet[1]>O['idle']+75: break
opened=sorted(min([s.first['W'+word(k,i)] for i in range(O['per']) if 'W'+word(k,i) in s.first] or [0])-back for k in U); opened=[x for x in opened if x>0]
if opened: print(f'OPENS {TAG} sessions nobody attached to: {len(opened)} of {len(U)} had a result, the first {opened[0]:.1f} s after the restart, the last {opened[-1]:.1f} s; mean gap {(opened[-1]-opened[0])/max(1,len(opened)-1):.2f} s, longest gap {max([b-a for a,b in zip(opened,opened[1:])] or [0]):.2f} s',flush=True)
woke=[w for w in IDLE if s.every[w]>idle0[w]]; print(f'WOKEN {TAG} finished chats that ran a turn after the restart: {len(woke)} of {len(IDLE)} {woke[:2]}',flush=True)
census('after all but the endless servers may have ended')
for x in s.ids[:S]:
    try: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60); ask(c,x,'anything new?')
    except Exception as e: print('  prompt',repr(e)[:150],flush=True)
time.sleep(20); miss=[(k,i) for k,i in SRV if odd(k) and not s.most.get('W'+word(k,i))]
if miss:
    print(f'MISSING {TAG} after one prompt {len(miss)} results of servers that ended {miss[:3]}, of them in sessions nobody had attached to {sum(k in U for k,_ in miss)}',flush=True)
    for k,_ in miss: ask(c,s.ids[k],'and now?')
    time.sleep(15); print(f'MISSING {TAG} after a second prompt {sum(not s.most.get("W"+word(*q)) for q in miss)}',flush=True)
seen={(k,i): s.most.get('W'+word(k,i),0) for k,i in ALL}; bad=0
for name,f in (('ended while the daemon was away, client attached',lambda k,i: early(k,i) and k in A),('ended while it was away, nobody attached',lambda k,i: early(k,i) and k in U),('ended later, client attached',lambda k,i: not early(k,i) and kind(k,i)!='server' and k in A),('ended later, nobody attached',lambda k,i: not early(k,i) and kind(k,i)!='server' and k in U),('clients that waited for an answer',lambda k,i: kind(k,i)=='client'),('servers that ended',lambda k,i: kind(k,i)=='server' and odd(k))):
    if os.environ.get('SLOT') and name.startswith('clients'): print(f'RESULTS {TAG} build-slot client: came {seen[0,2]} times',flush=True)
    v=[seen[q] for q in ALL if f(*q)]; n=collections.Counter(min(x,2) for x in v); print(f'RESULTS {TAG} {name}: {len(v)} | once {n[1]} | twice or more {n[2]} | never {n[0]}',flush=True); bad+=n[0]+n[2]
if O['again']:
    m0=dict(s.most); al=sum(any(map(live,v)) for v in pids().values()); put(OLD); r=subprocess.run([B,'daemon','restart'],env=s.g['ENV'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=150); c=side.R(s.g)
    for x in s.ids[:S+30]: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60)
    time.sleep(30); new=[q for q in ALL if s.most.get('W'+word(*q),0)>m0.get('W'+word(*q),0)]; print(f'AGAIN {TAG} up again to the first build: {al} commands were alive before it, results that come only now {len(new)}: {dict(collections.Counter(kind(*q) for q in new))}',flush=True); census('after the second upgrade')
alive_now={q:any(map(live,v)) for q,v in pids().items()}; CL=collections.Counter(); EX=[]
NOTE=re.compile(r"(ended these background processes before they finished|lost track of these background processes|ended earlier, and Rho could not tell you until now)(.*?)no longer knows these ids",re.S); SAYS={'ended these':'told that the daemon ended it','lost track':'told that it may still run','ended earl':'told of its end, output gone'}
def idof(tx,k,i): m=re.search(r'process_id: ([0-9a-f-]{36})\ncommand: [^\n]*'+re.escape(word(k,i)),tx); return m[1] if m else ''
def text(k): return ''.join(open(f,errors='replace').read() for f in glob.glob(f'{H}/sessions/*/*{s.ids[k]}*/session.jsonl')).replace('\\n','\n').replace('\\','')
TX={}
for q in ALL:
    if s.most.get('W'+word(*q),0) or alive_now.get(q): continue
    k,i=q; tx=TX.setdefault(k,text(k)); id_=idof(tx,k,i); told=[next(v for k_,v in SAYS.items() if m[1].startswith(k_[:9])) for m in NOTE.finditer(tx) if id_ and id_ in m[2]]; una=[1 for m in re.finditer(re.escape(id_),tx) if 'output unavailable' in tx[m.start():m.start()+900]] if id_ else []
    some=[1 for m in NOTE.finditer(tx) if 'left out' in m[2]]
    c_=told[0] if told else 'told of its end, output unavailable' if una else 'perhaps told, the notice left some out' if some else 'NOT TOLD AT ALL'; CL[f'{kind(*q)}, {"ended before the restart was over" if early(k,i) else "to end later"}: {c_}']+=1; EX.append((q,[tx[tx.rfind(id_)-200:tx.rfind(id_)+300]] if id_ else []))
EX.sort(key=lambda e: 0)
print(f'NOT SEEN {TAG} results the model never got, of commands that are over: {sum(CL.values())} {dict(CL)}',flush=True)
LG=open(H+'/logs/daemon.log',errors='replace').read().splitlines(); st=[l for l in LG if any(x in l for x in ('restart requested','stopped serving','daemon listening'))][-4:]; print(f'ORDER {TAG} (UTC): signal to end {time.strftime("%T",time.gmtime(GO))}{GO%1:.3f}'[:-5]+f'{GO%1:.3f}'[1:]+' | '+' | '.join(l[11:23]+' '+l.split(': ',1)[-1][:28] for l in st),flush=True)
WHY=collections.Counter()
for n_,(q,_) in enumerate(EX):
    k,i=q; raw=''.join(open(f,errors='replace').read() for f in glob.glob(f'{H}/sessions/*/*{s.ids[k]}*/session.jsonl')); tx=raw.replace('\\n','\n').replace('\\',''); m=re.search(r'process_id: ([0-9a-f-]{36})\ncommand: [^\n]*'+re.escape(word(k,i)),tx); id_=m[1] if m else ''
    con=bool(id_) and any(id_ in l and re.search(r'consumed_processes"?:\s*\[[^\]]*'+id_,l) for l in raw.splitlines()); fj=f'{H}/process-v1/{id_.replace("-","")}.json'
    try: rc='receipt there, end '+('yes' if json.load(open(fj)).get('end') else 'no')
    except (OSError,ValueError): rc='no receipt'
    una='unavailable' if id_ and re.search(id_+r'(?:.|\n){0,900}?output unavailable',tx) else ''
    WHY[f'counted as read (consumed_processes): {con}; {rc}; {una or "no word of missing output"}']+=1
    if n_<3: print(f'  FILE {q} {kind(*q)} process {id_}: consumed {con}, {rc}, last mention: '+(tx[tx.rfind(id_)-160:tx.rfind(id_)+300].replace('\n',' / ') if id_ else 'none'),flush=True)
print(f'WHY {TAG} {dict(WHY)}',flush=True)
for q,_ in EX[:12]:
    try: e_=float(open(f'{OUT}/end-{q[0]}-{q[1]}').read()); print(f'  ENDED {q} {kind(*q)} {time.strftime("%T",time.gmtime(e_))} {e_-GO:+.3f} s after the signal, client attached later: {q[0] in A}',flush=True)
    except (OSError,ValueError): pass
for q,e in EX[:3]: print(f'  EXAMPLE {q} {kind(*q)}:',(e or ['nothing in the session'])[0].replace('\n',' / ')[-420:],flush=True)
P=pids(); print(f'AT {TAG} endless servers: ports that answer {sum(port(k) for k,i in SRV if not odd(k))} of {sum(not odd(k) for k,i in SRV)}',flush=True)
if O['show']:
    for f in glob.glob(H+'/sessions/*/*'+s.ids[0]+'*/session.jsonl'):
        for l in open(f,errors='replace').read().splitlines()[-40:]: print('  LOG',l[:900],flush=True)
TOLD=collections.Counter()
for x in s.ids[:S]:
    for f in glob.glob(f'{H}/sessions/*/*{x}*/session.jsonl'):
        for ph in ('ended this process','may still be running','ended when','stopped it','restart ended','no longer read'): TOLD[ph]+=open(f,errors='replace').read().count(ph)
print(f'TOLD {TAG} phrases in the sessions: {dict(TOLD)}',flush=True); print(f'LEFTFILES {TAG}',sorted(os.listdir(H+'/process-v1'))[:3] if os.path.isdir(H+'/process-v1') else [],flush=True)
def kept(when):
    d=H+'/process-v1'; fs=set(os.listdir(d)) if os.path.isdir(d) else set(); c=collections.Counter(); hs=len(helpers()); al=sum(any(map(live,v)) for v in pids().values())
    for n in {f.split('.')[0] for f in fs}:
        try: x=socket.socket(socket.AF_UNIX); x.settimeout(3); x.connect(f'/proc/self/fd/{DF}/{n}'); so='helper answers'
        except OSError: so='no helper'
        try: j='.json with end' if json.load(open(f'{d}/{n}.json')).get('end') else '.json without end'
        except (OSError,ValueError): j='NO .json'
        c[f'{so}, {j}']+=1; x.close()
    print(f'KEPT {TAG} {when}: helpers {hs}, commands alive {al}, so of finished commands {hs-al} | {dict(c)}',flush=True)
DF=os.open(H+'/process-v1',os.O_RDONLY) if os.path.isdir(H+'/process-v1') else -1
kept('before the final stop'); q=subprocess.run(['timeout','60',B,'daemon','stop'],env=s.g['ENV'],capture_output=True,text=True); time.sleep(4); left=[(kind(k,i),p) for (k,i),v in pids().items() for p in v if live(p)]; print(f'LEFT {TAG} after rho daemon stop (exit {q.returncode}): commands {len(left)} {dict(collections.Counter(t for t,_ in left))}, helpers {len(helpers())}, files in process-v1 {len(os.listdir(H+"/process-v1")) if os.path.isdir(H+"/process-v1") else 0}',flush=True)
kept('after the final stop'); bad+=len(woke); print('PASS' if not bad and not left and not helpers() else 'FAIL',TAG,f'results not exactly once {bad}, left over {len(left)}',flush=True)
for t,p in left:
    try: os.kill(p,9)
    except OSError: pass
for h in helpers(): os.kill(int(h.split('/')[-1]),9)
sys.stdout.flush(); os._exit(0)
