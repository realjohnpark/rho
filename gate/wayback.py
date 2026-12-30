"""wayback.py DIR OLD NEW: a home searched by OLD (search index 9), then by NEW (10), then OLD again: what works before `pragma user_version=9` and after it, with the daemon up. Then NEW once more. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
TITLE=os.environ['TITLE']; DB=lambda: glob.glob(H+'/sessions/**/search.sqlite3',recursive=True)[0]
def q1(s): c=sqlite3.connect(f'file:{DB()}?mode=ro',uri=True,timeout=30); r=c.execute(s).fetchone()[0]; c.close(); return r
schema=lambda: sorted(' '.join((s or '').split()) for s, in sqlite3.connect(f'file:{DB()}?mode=ro',uri=True).execute('select sql from sqlite_master'))
def find(c,w,s,t=30):
    a=time.time(); why=''
    while time.time()-a<t:
        try:
            r=json.dumps(c.call('rho/session/search',dict(query=w))); why=r[:200]
            if s in r: return True,'%.1f s'%(time.time()-a)
        except RuntimeError as e: why=str(e)
        time.sleep(.3)
    return False,why
def restart(b): n0=len(open(H+'/logs/daemon.log',errors='replace').read()); put(b); r=subprocess.run([B,'daemon','restart'],env=ENV,capture_output=True,text=True,timeout=120); L=H+'/logs/daemon.log'; own=r.returncode!=0 and any(w in r.stderr for w in ('closed the connection','Broken pipe','Connection reset')) and 'upgrading in place' in open(L,errors='replace').read()[n0:]; own and print('NOTE the idle daemon restarted into the new file by itself, before the command:',[l[11:200] for l in open(L,errors='replace').read()[n0:].splitlines() if 'upgrading in place' in l],flush=True); r.returncode==0 or print('DAEMONLOG of the failed command:',*['\n   '+l[11:230] for l in open(L,errors='replace').read()[n0:].splitlines()[-25:]],flush=True); ck(r.returncode==0 or own,'restart in place ends well',r.stdout[-150:]+r.stderr[-150:]); return C()
got=lambda w: any(w in l for _,_,l in list(REQ))
W=[f'walnut{i}' for i in range(8)]
try:
    put(OLD); c=up(B); S=[new(c,w) for w in W]; S.append(new(c,TITLE+' hickory')); time.sleep(3)
    ck(all(find(c,w,s)[0] for w,s in zip(W,S)),'OLD finds all'); v0=q1('pragma user_version'); s0=schema(); print('version',v0,flush=True); ck(v0==9,'OLD writes version 9',v0)
    c=restart(NEW); S2=new(c,'chestnut on new'); time.sleep(2)
    ck(all(find(c,w,s)[0] for w,s in zip(W+['chestnut'],S+[S2]) if s!=S[-1]),'NEW finds all, also its own'); ck(wait(lambda: q1('select count(*) from pending')==0,60),'NEW has nothing left to read',q1('select count(*) from pending')); ck(q1('pragma user_version')==10,'NEW raises it to 10'); ck(schema()==s0,'the tables of 9 and 10 are the same')
    c=restart(OLD); ok,why=find(c,'walnut1',S[1],8); print('NOTE back on OLD, index still 10: search','works' if ok else 'FAILS: '+why,flush=True)
    s=new(c,'pecan back'); ck(wait(lambda: got('pecan'),30),'back on OLD, index still 10: a new session answers'); prompt(c,S[0],'almond'); ck(wait(lambda: got('almond'),30),'and an old one goes on'); ck({s,S2,*S}<={x['session'] for x in c.call('rho/session/list_detailed',dict(limit=100))['sessions']},'and the list has all')
    a=time.time(); k=sqlite3.connect(DB(),timeout=60,isolation_level=None); k.execute('pragma user_version=9'); k.close(); print('NOTE version set to 9 in %.3f s, daemon up'%(time.time()-a),flush=True)
    r=[find(c,w,x) for w,x in zip(W+['chestnut','pecan','almond'],S[:8]+[S2,s,S[0]])]; ck(all(o for o,_ in r),'then OLD finds all without a restart, also what was written meanwhile and on NEW',[y for o,y in r if not o]); ck(q1('pragma user_version')==9,'and it stays 9'); ck(q1('pragma integrity_check')=='ok','integrity ok')
    c=restart(NEW); x=new(c,'cypress'); ck(find(c,'cypress',x)[0] and find(c,'pecan',s)[0] and q1('pragma user_version')==10,'NEW a second time finds all, version 10')
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
