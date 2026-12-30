"""waykill.py DIR OLD NEW [n=60] [mb=2]: NEW is killed (-9) while it still rereads the n sessions that the change 9 -> 10 marked; then OLD starts, the version is set to 9, and OLD has to find everything. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; K=dict(n=60,mb=2); K.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
import signal,random
TITLE=os.environ['TITLE']; DB=lambda: glob.glob(H+'/sessions/**/search.sqlite3',recursive=True)[0]
def q1(s): c=sqlite3.connect(f'file:{DB()}?mode=ro',uri=True,timeout=30); r=c.execute(s).fetchone()[0]; c.close(); return r
def find(c,w,s,t=120):
    a=time.time(); why=''
    while time.time()-a<t:
        try:
            r=json.dumps(c.call('rho/session/search',dict(query=w))); why=r[:200]
            if s in r: return True,time.time()-a
        except RuntimeError as e: why=str(e)
        time.sleep(.2)
    return False,why
got=lambda w: any(w in l for _,_,l in list(REQ)); R=random.Random(1); V=[''.join(R.choice('abcdefghijklmnop') for _ in range(7)) for _ in range(20000)]
big=lambda i: f'{TITLE} mark{i}x '+' '.join(R.choice(V) for _ in range(K['mb']*125000))
try:
    put(OLD); c=up(B); S=[]
    for i in range(K['n']): S.append(new(c,big(i)))
    P=new(c,'walnut plain'); ck(wait(lambda: got('walnut'),60),'set up'); r=[find(c,f'mark{i}x',s) for i,s in enumerate(S)]; ck(all(o for o,_ in r) and find(c,'walnut',P)[0],'OLD finds all',[y for o,y in r if not o][:2]); ck(wait(lambda: q1('select count(*) from pending')==0,120),'nothing left to read'); e0=q1('select count(*) from evidence'); print('version',q1('pragma user_version'),'evidence',e0,'MB',os.path.getsize(DB())//10**6,flush=True)
    ck(down(B)==0,'OLD stops'); put(NEW); c=up(B); threading.Thread(target=lambda: [find(C(),'walnut',P,5)],daemon=True).start(); p=0; a=time.time(); seen=[]
    while time.time()-a<120:
        v=q1('pragma user_version'); p=q1('select count(*) from pending'); seen.append(p)
        if v==10 and 0<p<=max(1,K['n']*2//3): os.kill(D[0].pid,signal.SIGKILL); break
        if v==10 and p==0 and max(seen)>0: break
        time.sleep(.005)
    D[0].wait(30) if p else None; left=q1('select count(*) from pending'); e1=q1('select count(*) from evidence'); print('killed after %.2f s, most waiting %d, left %d, evidence %d'%(time.time()-a,max(seen),left,e1),flush=True); ck(q1('pragma user_version')==10 and left>0,'NEW was killed in the middle of the rereading',left)
    put(OLD); c=up(B); ok,why=find(c,'walnut',P,3); print('NOTE before the change of the version: search','works' if ok else 'FAILS: '+str(why)[:150],flush=True)
    a=time.time(); k=sqlite3.connect(DB(),timeout=90,isolation_level=None); k.execute('pragma user_version=9'); k.close(); print('NOTE version set in %.3f s'%(time.time()-a),flush=True)
    o,t=find(c,'walnut',P); ck(o,'OLD searches again',t); r=[find(c,f'mark{i}x',s) for i,s in enumerate(S)]; ck(all(o for o,_ in r),'OLD finds every session, also those NEW had and had not reread',[y for o,y in r if not o][:2]); ck(wait(lambda: q1('select count(*) from pending')==0,300),'OLD reads the rest',q1('select count(*) from pending')); ck(q1('select count(*) from evidence')==e0,'as many rows as before',(e0,q1('select count(*) from evidence')))
    ck(q1("select count(*) from files where stamp=''")==0,'no session is left marked'); ck(q1('pragma user_version')==9 and q1('pragma integrity_check')=='ok','version 9, integrity ok'); s=new(c,'pecan'); ck(find(c,'pecan',s)[0],'a new session is found')
    try: k=sqlite3.connect(DB()); k.execute("insert into evidence_fts(evidence_fts,rank) values('integrity-check',1)"); ck(True,'the word index matches the text')
    except sqlite3.Error as e: ck(False,'the word index matches the text',repr(e))
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
