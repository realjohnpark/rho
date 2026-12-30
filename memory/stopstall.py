"""stopstall.py DIR RHO TAG [n= awake= busy= stall= limit=]: `rho daemon stop` while the disk stands still. Must end at its own limit (10 s and a little), not with the stall. Plain; with busy turns; with agents' prompts to sleeping sessions under way. Needs the next daemon to answer afterwards."""
import sys,os,time,threading,subprocess,struct,mmap,glob,shutil
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(n=300,awake=100,busy=20,stall=60,limit=15,restart=0,flushonly=0); ONLY=next((a[5:] for a in sys.argv if a.startswith('only=')),''); sys.argv=[a for a in sys.argv if not a.startswith('only=')]; SWAP=next((os.path.abspath(a[5:]) for a in sys.argv if a.startswith('swap=')),''); sys.argv=[a for a in sys.argv if not a.startswith('swap=')]; O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True)
HERE=os.path.dirname(os.path.abspath(__file__)); os.makedirs(X); import side
bad=0; ACC=[]; LOST=[]; OLD=X+'/rho.old'; shutil.copy2(B,OLD)
def put(f): shutil.copy2(f,B+'.next'); os.rename(B+'.next',B)
for kind in ('plain','busy turns','agents prompt sleeping sessions','messages queue up until the stop'):
    if ONLY and not kind.startswith(ONLY): continue
    if SWAP: put(OLD)
    d=X+'/'+kind.split()[0]; CTL=d+'.ctl'; side.slow(CTL,0)
    s=side.Side(d,B,O['n'],O['awake'],dict(**({'SLOWFLUSH_ONLY':'1'} if O['flushonly'] else {}),LD_PRELOAD=f'{HERE}/slowflush.so {HERE}/cores.so',SLOWFLUSH_CTL=CTL,SLOWFLUSH_PATH='/daemon/jobs,/daemon/queues,/sessions/')); say=lambda x,**k: side.R(s.g).call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=k.pop('text','HOLDME'))],**k),200)
    L=s.hold.call('rho/session/list_detailed',dict(limit=1000)); ids=[x['session'] if 'session' in x else x['id'] for x in L['sessions']]; cold=[x for x in ids if x not in s.ids]; assert len(cold)>=20
    ACC.clear(); LOST.clear()
    if kind[:4] in ('busy','mess'):
        for k,x in enumerate(s.ids[:O['busy']]): w=f'Wbusy-{os.getpid()}-0-{k}.'; say(x,text=w+' HOLDME'); ACC.append((w,x))
        time.sleep(5)
    HALT=[0]
    def feed(k):
        c=side.R(s.g)
        for i in range(400):
            if HALT[0]: return
            w=f'Wqueued-{os.getpid()}-{k}-{i}.'; x=s.ids[k%O['busy']]
            try: c.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=w)],idempotency_key=w,queue=True,**({'steer':True,'from':s.ids[50+k],'grant':dict(depth=1,access='write',workspaces='any')} if k%2 else {})),100); ACC.append((w,x))
            except Exception as e: ERR.append(repr(e)[:90]); LOST.append((w,x,k)); time.sleep(.1)
            time.sleep(.2)
    ERR=[]
    if kind.startswith('mess'): [threading.Thread(target=feed,args=(k,),daemon=True).start() for k in range(2*O['busy'])]; time.sleep(3)
    before=len(ACC); f=os.open(CTL,os.O_RDWR); m=mmap.mmap(f,4096); os.close(f); per=100000; end=time.time()+O['stall']; struct.pack_into('<2Q',m,64,int(per*1e6),int((time.time()%per+O['stall'])*1e6)); time.sleep(1 if O['stall'] else 0)
    def one(k):
        w=f'Wcold-{os.getpid()}-0-{k}.'
        try: say(cold[k],text=w,queue=True,steer=True,**{'from':s.ids[k]},grant=dict(depth=1,access='write',workspaces='any')); ACC.append((w,cold[k]))
        except Exception: pass
    if kind.startswith('agents'): [threading.Thread(target=one,args=(k,),daemon=True).start() for k in range(20)]; time.sleep(2)
    held=len(ACC); p=s.g['D'][0]; a=time.time(); seen0=dict(s.every); SWAP and put(SWAP)
    def image(): q=open(f'/proc/{p.pid}/stat').read().rsplit(')',1)[1].split(); return i0 if q[0] in 'ZX' or q[25]=='0' else q[25]
    i0=0; i0=image(); r=subprocess.Popen([B,'daemon','restart' if O['restart'] else 'stop'],env=s.g['ENV'],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL); left=end-a
    inplace=False; took=999
    while time.time()-a<150:
        if p.poll() is not None: took=time.time()-a; break
        try:
            if O['restart'] and image()!=i0: inplace=True; took=time.time()-a; break
        except (OSError,IndexError): pass
        time.sleep(.05)
    if took==999: subprocess.run(['pkill','-KILL','-f','^'+B])
    HALT[0]=1
    if O['restart']:
        while time.time()-a<200:
            try: s.g['C'](); break
            except Exception: time.sleep(.2)
    answer=time.time()-a; stalled=struct.unpack_from('<11Q',m)[10]; side.slow(CTL,0)
    try: r.wait(90 if O['restart'] else 30)
    except subprocess.TimeoutExpired: r.kill()
    a=time.time(); s.g['C']() if O['restart'] else s.g['up'](B); up=time.time()-a; ps=[q for q in glob.glob('/proc/[0-9]*/exe') if os.path.exists(q) and os.path.samefile(q,B)] if O['restart'] else []; newfile=any(b'daemon' in open(os.path.dirname(q)+'/cmdline','rb').read() for q in ps)
    if kind[:4] in ('busy','mess'):
        c=side.R(s.g)
        for x in s.ids[:O['busy']]:
            try: c.call('rho/session/attach',dict(session=x,environment={},setup=dict(idle_wake='turn')),60)
            except Exception as e: print('  attach',repr(e)[:120],flush=True)
    time.sleep(20); H=s.g['H']; where=lambda w,x: w in s.first or any(w in open(f,errors='replace').read() for f in glob.glob(f'{H}/sessions/*/*{x}*/session.jsonl')+glob.glob(f'{H}/daemon/queues/**/*',recursive=True) if os.path.isfile(f)); gone=[w for w,x in list(ACC) if not where(w,x)]; again=sum(s.every[w]>seen0.get(w,0) for w,x in list(ACC) if w.startswith('Wbusy')); ok=took<=O['limit'] and (left>O['limit']+5 or O['stall']<20) and not gone; ok=(ok or O['restart'] and not O['flushonly'] and not gone and took<=left+2) and not (O['restart'] and kind[:4] in ('busy','mess') and again<O['busy']); bad+=not ok
    print('PASS' if ok else 'FAIL',TAG,f'{"restart" if O["restart"] else "stop"}, {kind}{(" (in place)" if inplace else " (old one exited)") if O["restart"] else ""}: ended after {took:.1f} s, limit {O["limit"]} s, the disk stood still for {left:.0f} s more, {stalled} calls held up | {f"a daemon answers {answer:.1f} s after the request, on the file now in place: {newfile}" if O["restart"] else f"next daemon answers after {up:.1f} s"} | messages accepted {len(ACC)} (before the disk stood still {before}, then before the stop {held-before}, during it {len(ACC)-held}), {"running turns that went on once attached %d of %d, "%(again,O["busy"]) if kind[:4] in ("busy","mess") else ""}neither asked nor saved after the restart {len(gone)} {gone[:2]}' + (f' | refused {len(ERR)} {sorted(set(ERR))[:2]}' if ERR else ''),flush=True)
    if kind.startswith('mess'):
        ACC0=list(ACC); lost=list(LOST); saved=[q for q in lost if where(q[0],q[1])]; s.g['HOLD'].set()
        def calm(n):
            last=(-1,0); end_=time.time()+n
            while time.time()<end_:
                now=(len(s.first),sum(s.every.values()))
                if now==last: return
                last=now; time.sleep(8)
        calm(240); ran=[w for w,x,k in lost if w in s.first]; asked=sum(w in s.first for w,x in list(ACC)); twice=[w for w,n in s.most.items() if n>1]; sent=(saved[:60]+[q for q in lost if q not in saved][:30]); took_=0; why=[]
        for w,x,k in sent:
            try: c.call('rho/session/prompt',dict(session=x,environment={},content=[dict(type='text',text=w)],idempotency_key=w,queue=True,**({'steer':True,'from':s.ids[50+k],'grant':dict(depth=1,access='write',workspaces='any')} if k%2 else {})),60); took_+=1
            except Exception as e: why.append(repr(e)[:120])
        calm(240); ones=[w for w,n in s.most.items() if n>1]; stuck=O['restart'] and asked<len(ACC0); bad+=bool(ones or stuck); print('FAIL' if ones or stuck else 'PASS',TAG,f'messages with an error: {len(lost)}, of them saved anyway {len(saved)}, ran by themselves once the turns went on {len(ran)} {ran[:2]} | accepted {len(ACC)}, asked by then {asked} | sent again with the same key {len(sent)}, taken {took_} {sorted(set(why))[:2]}, asked now {sum(q[0] in s.first for q in sent)} | in a conversation twice: before that {len(twice)}, after it {len(ones)} {ones[:2]}',flush=True)
    keep=('stopped serving','WARN','listening','shutting','upgrading','requested','restart'); [print('  LOG',l[11:240],flush=True) for l in [l for l in open(s.g['H']+'/logs/daemon.log',errors='replace').read().splitlines() if any(q in l for q in keep)][-12:]]
    subprocess.run(['timeout','60',B,'daemon','stop'],env=s.g['ENV'],capture_output=True); subprocess.run(['pkill','-KILL','-f','^'+B])
sys.stdout.flush(); os._exit(1 if bad else 0)
