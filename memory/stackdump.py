"""stackdump.py PID DEBUGFILE: where the threads of a daemon that no longer answers stand: two looks 15 s apart, its CPU between them, stacks with file and line, counted. Only reads (eu-stack stops the process for the moment of a look)."""
import sys,os,re,subprocess,time,collections
P,DBG=int(sys.argv[1]),sys.argv[2]; GAP=float((sys.argv[3:] or ['15'])[0]); exe=os.path.realpath(f'/proc/{P}/exe')
def cpu(): v=open(f'/proc/{P}/stat').read().rsplit(')',1)[1].split(); return (int(v[11])+int(v[12]))/100
mp=[l.split() for l in open(f'/proc/{P}/maps') if l.rstrip().endswith(exe)]; base=int(mp[0][0].split('-')[0],16)-int(mp[0][2],16); hi=max(int(m[0].split('-')[1],16) for m in mp); Q=[]; c0=cpu(); t0=time.time()
for k in range(2):
    r=subprocess.run(['timeout','100','eu-stack','-q','-n','200','-p',str(P)],capture_output=True,text=True,errors='replace'); S={}
    for b in re.split(r'(?m)^TID ',r.stdout)[1:]:
        tid=b.split(':')[0]; pc=[int(x,16) for x in re.findall(r'(?m)^#\d+\s+0x([0-9a-f]+)',b)]; S[tid]=tuple(x-base-(1 if q else 0) for q,x in enumerate(pc) if base<=x<hi)
    Q.append(S); print(f'LOOK {k}: {len(S)} threads, eu-stack rc {r.returncode} {r.stderr[:160]}',flush=True); k or time.sleep(GAP)
print(f'CPU between the looks: {cpu()-c0:.2f} s in {time.time()-t0:.0f} s; threads that stand still: {sum(Q[0].get(t)==s for t,s in Q[1].items())} of {len(Q[1])}')
want=sorted({x for S in Q for s in S.values() for x in s}); r=subprocess.run(['addr2line','-a','-f','-i','-C','-e',DBG],input='\n'.join(hex(x) for x in want),capture_output=True,text=True,errors='replace'); SY={}; cur=None; ls=r.stdout.splitlines(); q=0
while q<len(ls):
    if ls[q].startswith('0x') and ' ' not in ls[q]: cur=int(ls[q],16); SY[cur]=[]; q+=1
    else: SY[cur].append((re.sub(r'::h[0-9a-f]{16}$','',ls[q])[-190:],re.sub(r'^.*?/(crates|registry/src/[^/]*|library)/','',ls[q+1] if q+1<len(ls) else '').split(' (')[0])); q+=2
C=collections.Counter(); ALL={}
for s in Q[1].values():
    fr=[f for x in s for f in SY.get(x,[])]; mine=[f'{n.replace("rho_coding_agent::","")} {l}' for n,l in fr if re.match(r'rho',l) or re.search(r'rho_[a-z]+::',n)]; head=' '.join(n for n,_ in fr[:14]); k=('LOCK' if 'lock_contended' in head else 'WAITS' if 'Condvar' in head or 'park' in head.lower() or 'wait' in head.lower() else 'OTHER')+' | '+' < '.join(mine[:12] or [n for n,_ in fr[:5]]); C[k]+=1; ALL.setdefault(k,s)
for k,n in C.most_common(45): print('STACK',n,k[:1500])
for k,n in C.most_common()[45:]: print('RARE',n,k[:1500])
for k,n in C.most_common(): print('ADDR',n,k[:60],' '.join(hex(x) for x in ALL[k]))
seen=[(t,s) for t,s in Q[1].items() if Q[0].get(t)!=s]; [print('MOVED',t,(SY.get(s[0]) or [('?','')])[0][0] if s else '?') for t,s in seen[:20]]
for t in os.listdir(f'/proc/{P}/task'):
    n=open(f'/proc/{P}/task/{t}/comm').read().strip()
    if 'tokio' not in n and 'worker' not in n: print('THREAD',t,n,'|',next((k for k in [None] if 0),''),' < '.join(f[0].replace('rho_coding_agent::','')[-90:] for x in Q[1].get(t,()) for f in SY.get(x,[])[:1] if 'rho_' in f[0])[:700])
