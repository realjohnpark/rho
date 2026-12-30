"""bytes.py DIR OLD NEW [n=40] [msgs=100] [kb=30]: n sessions whose first message is an old checklist note (hidden from search since form 10) with msgs messages of kb KB after it, indexed by OLD. How much NEW writes to the disk until it has reread them. Ends its daemon."""
import sys,os; OLD,NEW=[os.path.abspath(a) for a in sys.argv[2:4]]; K=dict(n=40,msgs=100,kb=30); K.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); sys.argv=[sys.argv[0],sys.argv[1],OLD,NEW]
src=open(os.path.dirname(os.path.abspath(__file__))+'/trial.py').read(); src=src[:src.index('def snap()')]; exec(compile(src,'trial','exec'))
import random
HEAD='[task checklist restated after compaction] Your current checklist, which later todo calls replace or change. This is context, not a new request.'
DB=lambda: glob.glob(H+'/sessions/**/search.sqlite3',recursive=True)[0]
def q1(s): c=sqlite3.connect(f'file:{DB()}?mode=ro',uri=True,timeout=60); r=c.execute(s).fetchone()[0]; c.close(); return r
wb=lambda: int(re.search(r'\nwrite_bytes: (\d+)',open(f'/proc/{D[0].pid}/io').read())[1])
found=lambda c,w: sum(u in json.dumps(c.call('rho/session/search',dict(query=w,limit=100))) for u in ALL)
R=random.Random(2); V=[''.join(R.choice('abcdefghijklmnop') for _ in range(7)) for _ in range(20000)]
try:
    put(OLD); c=up(B); s=c.call('rho/session/new',dict(cwd=WS,environment={},setup={}))['session']; c.call('rho/session/attach',dict(session=s,environment={},setup={}))
    idle=lambda: not any(j.get('state')=='running' or isinstance(j.get('state'),dict) and j['state'].get('kind')=='running' for j in c.call('rho/job/list',{})['jobs'])
    def say_(content):
        n=len(REQ)
        for _ in range(200):
            try: c.call('rho/session/prompt',dict(session=s,environment={},content=content)); break
            except RuntimeError as e:
                if 'busy' not in str(e).lower() and 'turn' not in str(e).lower(): raise
                time.sleep(.05)
        wait(lambda: len(REQ)>n,60)
    say_([dict(type='text',text=HEAD),dict(type='text',text='{"todos":[{"content":"oldnote walnutnote","status":"pending"}]}')])
    for i in range(K['msgs']): say_([dict(type='text',text=f'message{i}x '+' '.join(R.choice(V) for _ in range(K['kb']*125)))])
    time.sleep(3); ck(down(B)==0,'set up'); f=glob.glob(H+f'/sessions/*/*{s}/session.jsonl')[0]; D0=os.path.dirname(f); t=open(f).read(); ALL=[s]; cut=[]
    def strip(v):
        if isinstance(v,dict):
            for k in [k for k in v if k in ('display_keys','display_origins')]: cut.append(k); del v[k]
            [strip(x) for x in v.values()]
        elif isinstance(v,list): [strip(x) for x in v]
        return v
    t=''.join((json.dumps(strip(json.loads(l)),separators=(',',':'))+'\n' if HEAD in l else l) for l in t.splitlines(True)); open(f,'w').write(t); print('as a note Rho itself saved: taken from its row',cut,'lines with it',t.count(HEAD),flush=True); print('one session MB %.1f'%(len(t)/1e6),flush=True)
    for i in range(K['n']-1): u=str(uuid.uuid4()); d=D0.replace(s,u); os.mkdir(d,0o700); open(d+'/session.jsonl','w').write(t.replace(s,u)); ALL.append(u)
    c=up(B); c.call('rho/session/list_detailed',dict(limit=1000)); last=f'message{K["msgs"]-1}x'; ok=wait(lambda: found(c,last)==K['n'] and q1('select count(*) from pending')==0,1500); ck(ok,'OLD has all in its index',found(c,last)); note=found(c,'walnutnote'); print('sessions found by the note on OLD',note,'rows',q1('select count(*) from evidence'),'index MB',os.path.getsize(DB())//10**6,flush=True); ck(note==K['n'],'OLD shows the note, so NEW has something to hide',note); ck(down(B)==0,'OLD stops')
    e0=q1('select count(*) from evidence'); put(NEW); c=up(B); a=time.time(); b0=wb(); threading.Thread(target=lambda: C().call('rho/session/search',dict(query='walnutnote')),daemon=True).start(); left=[0]
    def done(): left.append(q1("select count(*) from files where stamp=''")); return q1('pragma user_version')==10 and left[-1]==0 and q1('select count(*) from pending')==0 and max(left)>0
    ok=wait(done,400); time.sleep(3); w=wb()-b0; ck(ok,'NEW rereads all marked sessions',max(left)); e1=q1('select count(*) from evidence'); ck(e1==e0-K['n'],'exactly the notes are gone',(e0,e1)); ck(found(c,'walnutnote')==0,'the note is found no more'); ck(found(c,last)==K['n'],'the last message is found in all')
    print(f'RES BYTES {c.hello["daemon"].get("version")}: {max(left)} marked sessions reread in {time.time()-a-3:.1f} s, written {w/1e6:.0f} MB, {w/1e6/K["n"]:.1f} MB each',flush=True)
    try: k=sqlite3.connect(DB()); k.execute("insert into evidence_fts(evidence_fts,rank) values('integrity-check',1)"); ck(True,'the word index matches the text')
    except sqlite3.Error as e: ck(False,'the word index matches the text',repr(e))
except BaseException as e: import traceback; traceback.print_exc(); bad.append(repr(e)[:200])
finally:
    try: down(B)
    except BaseException as e: print('stop',repr(e)[:100]); subprocess.run(['pkill','-KILL','-f','^'+B+' daemon'])
    print('RESULT','FAIL '+str(bad) if bad else 'PASS',flush=True)
os._exit(bool(bad))
