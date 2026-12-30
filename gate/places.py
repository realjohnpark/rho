"""places.py DIR OLD NEW [n=20000] [secs=40] [hogs=4]: a store with n sessions, the machine busy, lists and saves going on all the time. OLD, then NEW in place (first opening of index.sqlite3 with its new parts), then OLD on that file (search version set to 9), then NEW again. Times of lists and saves in each, the parts NEW adds, `top` where NEW has it. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; K=dict(n=20000,secs=40,hogs=4); K.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
import signal,statistics
db=lambda n: glob.glob(H+f'/sessions/**/{n}.sqlite3',recursive=True)[0]
def q1(n,s): c=sqlite3.connect(f'file:{db(n)}?mode=ro',uri=True,timeout=60); r=c.execute(s).fetchall(); c.close(); return r
parts=lambda: {tuple(r) for r in q1('index','select type,name from sqlite_master')}; ver=lambda: (q1('index','pragma user_version')[0][0],q1('search','pragma user_version')[0][0])
ms=lambda v,p: 1000*sorted(v)[min(len(v)-1,int(len(v)*p))]
def pages(c):
    out=[]; cur=None
    while True:
        r=c.call('rho/session/list_detailed',dict(limit=1000,**(dict(cursor=cur) if cur else {}))); out+= [x['session'] for x in r['sessions']]; cur=r.get('next_cursor')
        if cur is None: return out
def phase(name,c,first):
    a=time.time(); r=c.call('rho/session/list_detailed',dict(limit=1000)); t1=time.time()-a; T={'list 1000':[],'list 100':[],'save':[]}; err=[]; stop=threading.Event()
    def loop(k,f,gap):
        cc=C()
        while not stop.is_set():
            a=time.time()
            try: f(cc); T[k].append(time.time()-a)
            except Exception as e: err.append(k+' '+str(e)[:150])
            stop.wait(gap)
    N=[0]
    def save(cc): N[0]+=1; cc.call('rho/session/rename',dict(session=S[N[0]%len(S)],title=f'{name} {N[0]}'))
    th=[threading.Thread(target=loop,args=a) for a in (('list 1000',lambda cc: cc.call('rho/session/list_detailed',dict(limit=1000)),.3),('list 100',lambda cc: cc.call('rho/session/list_detailed',dict(limit=100)),.2),('save',save,.05),('save',save,.05))]; [t.start() for t in th]; time.sleep(K['secs']); stop.set(); [t.join() for t in th]
    print(f'RES {name}: first list of 1000 after the start {first:.2f} s to hello, {t1:.2f} s; '+'; '.join(f'{k} n {len(v)} median {ms(v,.5):.1f} p90 {ms(v,.9):.1f} max {max(v)*1000:.0f} ms' for k,v in T.items())+f'; top {len(r["top"]) if "top" in r else "absent"}; versions index, search {ver()}',flush=True); ck(not err,f'{name}: no list or save failed',err[:3]); return r
def go(b): L_=H+'/logs/daemon.log'; put(b); a=time.time(); r=subprocess.run([B,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=300); own_='closed the connection' in r.stderr and 'upgrading in place' in open(L_,errors='replace').read()[-6000:]; ck(r.returncode==0 or own_,'restart in place ends well'+(' (the idle daemon did it by itself just before)' if own_ else ''),(r.stdout+r.stderr)[-150:]); c=C(); return c,time.time()-a
HG=[]
try:
    put(OLD); c=up(B); S=[new(c,f'walnut{i}') for i in range(20)]; time.sleep(3); [c.call('rho/session/rename',dict(session=s,title='first')) for s in S]; ck(down(B)==0,'set up')
    D0=os.path.dirname(glob.glob(H+f'/sessions/*/*{S[0]}/session.jsonl')[0]); t=open(D0+'/session.jsonl').read(); made=[]
    for i in range(K['n']): u=str(uuid.uuid4()); d=D0.replace(S[0],u); os.mkdir(d,0o700); open(d+'/session.jsonl','w').write(t.replace(S[0],u)); made.append(u)
    HG=[subprocess.Popen(['/bin/sh','-c','while :; do :; done']) for _ in range(K['hogs'])]
    a=time.time(); c=up(B); ALL=set(S)|set(made); ok=wait(lambda: ALL<=set(pages(c)),900); ck(ok,f'OLD lists all {len(ALL)} sessions'); print('filled in %.0f s, index.sqlite3 %d MB'%(time.time()-a,os.path.getsize(db('index'))//10**6),flush=True); c.call('rho/session/search',dict(query='walnut1')); time.sleep(5)
    phase('OLD',c,0); P0=parts()
    c,t=go(NEW); r=phase('NEW, first time on this file',c,t); P1=parts(); print('PARTS NEW ADDS',sorted(P1-P0),'takes away',sorted(P0-P1),flush=True); ck(P0<=P1,'NEW takes no part away'); ck(ALL<=set(pages(c)),'NEW lists all'); c.call('rho/session/search',dict(query='walnut1')); wait(lambda: ver()[1]==10,30); x=new(c,'chestnut on new'); ALL.add(x)
    if os.environ.get('TOP'): ck('top' in r and 0<len(r['top'])<=1000 or 'top' not in r and any('places' in n for _,n in P1),'top is there, or absent with its index in place',len(r.get('top',[])))
    c,t=go(OLD); k=sqlite3.connect(db('search'),timeout=90,isolation_level=None); k.execute('pragma user_version=9'); k.close(); phase('back on OLD',c,t); ck(ALL<=set(pages(c)),'OLD lists all, also the one made on NEW'); y=new(c,'pecan on old'); ALL.add(y); w0=time.time(); at={}
    def seen_(k,q_):
        if k not in at:
            try: at[k]=round(time.time()-w0,1) if k in json.dumps(c.call('rho/session/search',dict(query=q_))) else None
            except RuntimeError as e: SE[0]+=1; SE[1]=str(e)[:120]; at[k]=None
            if at[k] is None: del at[k]
        return k in at
    SE=[0,'']; ok_=wait(lambda: all([seen_(x,'chestnut'),seen_(y,'pecan')]),900); print('FOUND on OLD after s: made on NEW',at.get(x),', made on OLD',at.get(y),'; searches refused',SE,flush=True); ck(ok_,'OLD searches after both changes'); ck(ver()==(3,9),'versions 3 and 9',ver()); ck(parts()==P1,'OLD leaves the new parts')
    c,t=go(NEW); phase('NEW again',c,t); ck(ALL<=set(pages(c)),'NEW lists all, also the one OLD made while the new parts were there'); ck(q1('index','pragma integrity_check')==[('ok',)],'index.sqlite3 integrity ok')
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    [h.kill() for h in HG]
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
