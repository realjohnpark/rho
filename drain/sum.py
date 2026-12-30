"""sum.py FILE: eu-stack output, threads with the same innermost frames of rho counted"""
import sys,re,collections,subprocess
c=collections.Counter()
RAW=[]
for b in re.split(r'^TID \d+:\n',subprocess.run(['c++filt'],input=open(sys.argv[1],errors='replace').read(),capture_output=True,text=True).stdout,flags=re.M)[1:]:
    f=[re.sub(r'(\+0x\w+| - \d+|::h[0-9a-f]{16})','',l.split(None,2)[2] if len(l.split(None,2))>2 else l).strip()[:90] for l in b.splitlines() if l.startswith('#')]
    if 'sched_yield' in b: RAW.append(b)
    if not f: continue
    c[' < '.join([f[0]]+[x for x in f[1:] if re.search('rho|teardown|drop|rmcp|free|munmap|block',x)][:9])[:900]]+=1
print('STACKS threads',sum(c.values()))
for k,n in c.most_common(16): print('  ',n,k)
for b in RAW[:4]:
    print('RAW')
    for l in b.splitlines()[:34]: print('   ',re.sub(r'\[[0-9a-f]{16}\]','',l)[22:230])
