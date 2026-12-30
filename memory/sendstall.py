"""sendstall.py DIR RHO TAG [n= awake= send= ms= stall=]: agents prompt sessions that are not loaded while the disk is slow or stands still. How long do others wait for the session list, and for a prompt to a loaded session? Each kind of disk once without and once with the prompts."""
import sys,os,time,threading,subprocess
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(n=400,awake=100,send=50,ms=200,stall=30); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
CTL=X+'/slow.ctl'; side.slow(CTL,0)
s=side.Side(X+'/s',B,O['n'],O['awake'],dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/daemon/queues,/sessions/'))
L=s.hold.call('rho/session/list_detailed',dict(limit=1000)); every=[x['session'] if isinstance(x,dict) and 'session' in x else x for x in (L.get('sessions') or L.get('jobs') or [])]; ids=[x if isinstance(x,str) else x.get('id') for x in every]; cold=[x for x in ids if x and x not in s.ids]; print('sessions',len(ids),'not loaded',len(cold),flush=True); assert len(cold)>=2*O['send'],list(L)[:5]
def phase(name,ms,stall,send):
    lat=dict(list=[],status=[],prompt=[],send=[]); bad=[]; end=[False]
    def lister(k):
        c=side.R(s.g); what='status' if k==3 else 'list'
        while not end[0]:
            t=time.time()
            try: c.call(*(('rho/daemon/status',{},300) if k==3 else ('rho/session/list_detailed',dict(limit=100),300))); lat[what].append((t-T0,time.time()-t))
            except Exception as e: bad.append((what,repr(e)[:120])); return
            time.sleep(.2)
    def talker(k):
        c=side.R(s.g)
        for i in range(99):
            if end[0]: return
            t=time.time()
            try: c.call('rho/session/prompt',dict(session=s.ids[(k+8*i)%len(s.ids)],environment={},content=[dict(type='text',text=f'hello {i}')]),300); lat['prompt'].append((t-T0,time.time()-t))
            except Exception as e: bad.append(('prompt',repr(e)[:120]))
            time.sleep(1)
    def sender(k,x):
        c=side.R(s.g); w=f'Wsend-{os.getpid()}-{int(T0)%100000}-{k}.'; t=time.time()
        try: r=c.call('rho/session/prompt',{'session':x,'environment':{},'content':[dict(type='text',text=w)],'queue':True,'steer':True,'from':s.ids[k%len(s.ids)],'grant':dict(depth=1,access='write',workspaces='any')},300); lat['send'].append((t-T0,time.time()-t)); s.sent[w]=t
        except Exception as e: bad.append(('send',repr(e)[:160]))
    now=time.time(); T0=now
    # the stall begins 3 s from now, once: a period of the clock far longer than the phase
    if stall:
        time.sleep(3)
        import struct,mmap; per=100000; at=time.time()%per; f=os.open(CTL,os.O_RDWR); m=mmap.mmap(f,4096); os.close(f); struct.pack_into('<2Q',m,64,int(per*1e6),int((at+stall)*1e6))
    else: side.slow(CTL,ms)
    t=[threading.Thread(target=lister,args=(k,),daemon=True) for k in range(4)]+[threading.Thread(target=talker,args=(k,),daemon=True) for k in range(8)]; [x.start() for x in t]; time.sleep(2)
    u=[threading.Thread(target=sender,args=(k,cold.pop()),daemon=True) for k in range(O['send'])] if send else []; [x.start() for x in u]
    time.sleep((stall or 20)+15); side.slow(CTL,0); end[0]=True; [x.join(300) for x in t+u]
    for k,v in lat.items():
        if v: d=sorted(x for _,x in v); print(f'RESULT {TAG} | {name} | {"with" if send else "without"} the prompts | {k} | n {len(d)} | median {d[len(d)//2]*1000:.0f} ms | p95 {d[int(len(d)*.95)]*1000:.0f} ms | longest {d[-1]:.2f} s',flush=True)
    if bad: print('  errors',len(bad),sorted(set(bad))[:3],flush=True)
    time.sleep(8)
phase('disk fine',0,0,False); phase('disk fine',0,0,True)
phase('each flush %d ms'%O['ms'],O['ms'],0,False); phase('each flush %d ms'%O['ms'],O['ms'],0,True)
phase('disk stands still %d s'%O['stall'],0,O['stall'],False); phase('disk stands still %d s'%O['stall'],0,O['stall'],True)
time.sleep(30)
import glob,json,collections
def held(o,c):
    if isinstance(o,dict): [c.update([str(v)[:120]]) for k,v in o.items() if k=='problem' and v]; [held(v,c) for v in o.values()]
    elif isinstance(o,list): [held(v,c) for v in o]
HP=collections.Counter(); QF=[f for f in glob.glob(s.g['H']+'/daemon/queues/**',recursive=True) if os.path.isfile(f)]
for f in QF:
    try: held(json.load(open(f)),HP)
    except (OSError,ValueError): pass
print('QUEUES left',len(QF),'parked with a problem',dict(HP),flush=True)
lost=[w for w in s.sent if w not in s.first]; print('PASS' if not lost else 'FAIL',TAG,'agents\' prompts accepted',len(s.sent),'never asked',len(lost),flush=True)
subprocess.run(['timeout','60',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); subprocess.run(['pkill','-KILL','-f','^'+B]); sys.stdout.flush(); os._exit(0)
