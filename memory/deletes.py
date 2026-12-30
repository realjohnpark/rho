"""deletes.py DIR RHO TAG [folders= at_once= processes= rounds=]: `rho worktrees delete NAME --yes` for several worktrees of one repository at once, among many others and many processes."""
import sys,os,time,threading,subprocess,statistics,glob
X,B,TAG=os.path.abspath(sys.argv[1]),os.path.abspath(sys.argv[2]),sys.argv[3]; O=dict(folders=300,at_once=12,processes=1500,rounds=4,files=2000); O.update({k:int(v) for k,v in (a.split('=') for a in sys.argv[4:])}); print(TAG,O,flush=True); os.makedirs(X); import side
s=side.Side(X+'/s',B,20,20,{}); g=s.g; WS=g['WS']; WT=g['H']+'/worktrees'; os.makedirs(WT,exist_ok=True); G=['git','-c','user.name=t','-c','user.email=t@example.invalid','-C',WS]
for i in range(O['files']): os.makedirs(f'{WS}/d{i%40}',exist_ok=True); open(f'{WS}/d{i%40}/{i}','w').write('x\n'*20)
for a in (['init','-q','-b','main'],['add','.'],['commit','-qm','one']): subprocess.run(G+a,check=True)
names=[f'ws-{i:08x}' for i in range(O['folders'])]
for n in names: subprocess.run(G+['worktree','add','-q','-b','rho/'+n,f'{WT}/{n}'],check=True)
P=[subprocess.Popen(['sleep','3000'],stdin=subprocess.DEVNULL) for _ in range(O['processes'])]; ALL=[]; bad=[]
def one(n,out):
    t=time.time(); r=subprocess.run([B,'worktrees','delete',n,'--yes'],env=g['ENV'],capture_output=True,text=True,timeout=600); d=time.time()-t; out.append(d); ok=r.returncode==0 and not os.path.exists(f'{WT}/{n}')
    if not ok: bad.append((n,r.returncode,(r.stdout+r.stderr).strip()[-300:]))
o=[]; one(names.pop(),o); print(f'{TAG} one alone {o[0]:.2f} s',flush=True)
for k in range(O['rounds']):
    q=[names.pop() for _ in range(O['at_once'])]; o=[]; h=[threading.Thread(target=one,args=(n,o)) for n in q]; t=time.time(); [x.start() for x in h]; [x.join() for x in h]; ALL+=o; print(f'{TAG} round {k}: {len(q)} at once, all gone after {time.time()-t:.2f} s, each median {statistics.median(o):.2f}, longest {max(o):.2f}',flush=True)
left=set(os.listdir(WT)); br=subprocess.run(G+['branch','--list','rho/*'],capture_output=True,text=True).stdout.split(); reg=subprocess.run(G+['worktree','list'],capture_output=True,text=True).stdout.count(WT)
print('MORE',bad[:3]); print('PASS' if not bad else 'FAIL',TAG,'deletes that failed:',len(bad)); print('PASS' if set(names)<=left and reg==len(names) else 'FAIL',TAG,'every other worktree is still there',len(names),reg)
print(f'RESULT {TAG} deletes {len(ALL)} | median {statistics.median(ALL):.2f} s | longest {max(ALL):.2f} s | branches left {len([b for b in br if b.startswith("rho/")])}',flush=True); [p.kill() for p in P]; g['D'][0].kill(); os._exit(0)
