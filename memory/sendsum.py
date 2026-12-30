"""sendsum.py LOG: fails when the session list takes longer with the new build than with the old one, both with the agents' prompts, on any kind of disk. Medians over the rounds of p95 and of the longest; a tenth and 100 ms are allowed for noise."""
import re,sys,collections,statistics
NEW=(sys.argv[2:] or ["main"])[0]; D=collections.defaultdict(list)
for l in open(sys.argv[1]):
    m=re.match(r"RESULT (f9g|main|fix)(\d) \| (.*?) \| (with|without) the prompts \| (\w+) \| .*p95 (\d+) ms \| longest ([\d.]+) s",l)
    if m: D[m[3],m[4],m[5],m[1]].append((int(m[6]),1000*float(m[7])))
bad=0; seen=0
for (disk,w,k,b),v in sorted(D.items()):
    if b!='f9g' or k=='send': continue
    o,n=[[statistics.median(x[i] for x in y) for i in (0,1)] for y in (v,D[disk,w,k,NEW])]; judge=w=='with' and k=='list'; seen+=judge; worse=any(b>a*1.1+100 for a,b in zip(o,n)); bad+=judge and worse
    print(('FAIL' if worse else 'PASS') if judge else 'INFO',disk,'|',w,'the prompts |',k,('| p95, longest in ms: f9g %.0f %.0f '+NEW+' %.0f %.0f | rounds %d')%(*o,*n,len(v)))
sys.exit(bool(bad) or seen!=3)
