"""stopstall.py DIR RHO TAG [n= awake= busy= stall= limit=]: `rho daemon stop` while the disk stands still. Must end at its own limit (10 s and a little), not with the stall. Plain; with busy turns; with agents' prompts to sleeping sessions under way. Needs the next daemon to answer afterwards."""
import sys,os,time,threading,subprocess,struct,mmap,glob
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(n=300,awake=100,busy=20,stall=60,limit=15); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
bad=0; ACC=[]
for kind in ('plain','busy turns','agents prompt sleeping sessions'):
    d=X+'/'+kind.split()[0]; CTL=d+'.ctl'; side.slow(CTL,0)
    s=side.Side(d,B,O['n'],O['awake'],dict(LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/daemon/queues,/sessions/')); say=lambda x,**k: side.R(s.g).call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=k.pop('text','HOLDME'))],**k),200)
    L=s.hold.call('rho/session/list_detailed',dict(limit=1000)); ids=[x['session'] if 'session' in x else x['id'] for x in L['sessions']]; cold=[x for x in ids if x not in s.ids]; assert len(cold)>=20
    ACC.clear()
    if kind.startswith('busy'):
        for k,x in enumerate(s.ids[:O['busy']]): w=f'Wbusy-{os.getpid()}-0-{k}.'; say(x,text=w+' HOLDME'); ACC.append((w,x))
        time.sleep(5)
    f=os.open(CTL,os.O_RDWR); m=mmap.mmap(f,4096); os.close(f); per=100000; end=time.time()+O['stall']; struct.pack_into('<2Q',m,64,int(per*1e6),int((time.time()%per+O['stall'])*1e6)); time.sleep(1)
    def one(k):
        w=f'Wcold-{os.getpid()}-0-{k}.'
        try: say(cold[k],text=w,queue=True,steer=True,**{'from':s.ids[k]},grant=dict(depth=1,access='write',workspaces='any')); ACC.append((w,cold[k]))
        except Exception: pass
    if kind.startswith('agents'): [threading.Thread(target=one,args=(k,),daemon=True).start() for k in range(20)]; time.sleep(2)
    p=s.g['D'][0]; a=time.time(); r=subprocess.Popen([B,'daemon','stop'],env=s.g['ENV'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL); left=end-a
    try: p.wait(150); took=time.time()-a
    except subprocess.TimeoutExpired: took=999; subprocess.run(['pkill','-KILL','-f','^'+B+' daemon run'])
    stalled=struct.unpack_from('<11Q',m)[10]; side.slow(CTL,0)
    try: r.wait(30)
    except subprocess.TimeoutExpired: r.kill()
    a=time.time(); s.g['up'](B); up=time.time()-a; time.sleep(20); H=s.g['H']; where=lambda w,x: w in s.first or any(w in open(f,errors='replace').read() for f in glob.glob(f'{H}/sessions/*/*{x}*/session.jsonl')+glob.glob(f'{H}/daemon/queues/**/*',recursive=True) if os.path.isfile(f)); gone=[w for w,x in list(ACC) if not where(w,x)]; ok=took<=O['limit'] and left>O['limit']+5 and not gone; bad+=not ok
    print('PASS' if ok else 'FAIL',TAG,f'stop, {kind}: ended after {took:.1f} s, limit {O["limit"]} s, the disk stood still for {left:.0f} s more, {stalled} calls held up | next daemon answers after {up:.1f} s | messages accepted {len(ACC)}, neither asked nor saved after the restart {len(gone)}',flush=True)
    subprocess.run(['timeout','60',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon run'])
sys.stdout.flush(); os._exit(1 if bad else 0)
