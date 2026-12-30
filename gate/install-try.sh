#!/usr/bin/env bash
# f340.sh EPOCH|check go|back : the new build (new) in as ~/.local/bin/rho, still pinned in stack.env as RHO_OWN_BUILD, restart in place; back = own/f9g, and the search index's version from 10 to 9.
# ONLY on the owner's word. Not while `rho worktrees prune` runs.
set -uo pipefail
R=@R@; W=@W@; B=$HOME/.local/bin; export XDG_RUNTIME_DIR=/run/user/$(id -u)
say() { echo "$(date -u +%FT%TZ) $*"; }
NEW=x
[ "$2" = go ] || { t=$NEW; NEW=$OLD; OLD=$t; t=$NS; NS=$OS; OS=$t; }
sum() { sha256sum < "$1" | cut -d' ' -f1; }
# the login shell's PATH begins with .own, so sessions the daemon opens itself call the rho in there
# f10 (as 3.39 and 3.40) raised search.sqlite3 to version 10. The tables are the same as 9's, but f9g refuses the number. Takes effect at once, without a restart.
# The prepared swap of the index must not run again after going back.
index9() { rm -f ~/.rho/run/swap-index ~/.rho/sessions/search.sqlite3.new.json; python3 - <<'P'
import sqlite3,os
c=sqlite3.connect(os.path.expanduser('~/.rho/sessions/search.sqlite3'),timeout=90,isolation_level=None); v=c.execute('pragma user_version').fetchone()[0]
if v==10: c.execute('pragma user_version=9')
print('search index version',v,'->',c.execute('pragma user_version').fetchone()[0])
P
}
# Waits until at most 10 of the daemon's threads stood in the disk for 15 s on end, at most 10 minutes, then goes anyway. Only reads /proc.
calm() { timeout 660 python3 - "$(pid)" <<'P' || say "the look for a calm moment broke off, going on"
import os,sys,time
P=sys.argv[1]; W=('xlog','rename','open_last','rq_qos','folio_wait','flush_workqueue','xfs','io_schedule','jbd','balance_dirty'); a=time.time(); last=[]; worst=0
def disk():
    n=0
    for i in os.listdir(f'/proc/{P}/task'):
        try: w=open(f'/proc/{P}/task/{i}/wchan').read()
        except OSError: continue
        n+=any(x in w for x in W)
    return n
while time.time()-a<600:
    t=time.time(); n=disk(); worst=max(worst,n); last=(last+[n])[-15:]
    if len(last)==15 and max(last)<=10: print(f'calm after {time.time()-a:.0f} s: at most {max(last)} threads in the disk in the last 15 s, load {open("/proc/loadavg").read().split()[0]}, most before {worst}'); break
    time.sleep(max(0,1-(time.time()-t)))
else: print(f'NO calm moment in 10 minutes, going anyway: last 15 s {last}, most {worst}, load {open("/proc/loadavg").read().split()[0]}')
P
}
# The running turns, for waking the cut ones (the .tsv for the lead, stopped.json for rho-resume): read from the job records, at most 5 s, and the restart goes on whatever happens here.
turns() { f=$R/turns-before-$(date -u +%Y%m%dT%H%M%SZ).tsv; timeout -k 1 5 python3 - "$f" <<'P' || say "the list of running turns is missing or not complete: $f"
import json,os,sys,time
d=os.path.expanduser('~/.rho/daemon/jobs'); J={}
for n in os.listdir(d):
    if n.endswith('.json'):
        try: j=json.load(open(d+'/'+n)); J[j['id']]=j
        except Exception: pass
# first, as rho-resume goes by it
S=os.path.expanduser('~/.local/state/setup/stopped.json'); run={}
for j in sorted(J.values(),key=lambda j: j.get('updated_at') or 0):
    if j.get('state') in ('running','queued') and j.get('session'): run[j['session']]=(j.get('turn') or {}).get('id')
try:
    o=os.open(S+'.new',os.O_WRONLY|os.O_CREAT|os.O_TRUNC,0o600); os.write(o,json.dumps(dict(stopped_at=time.time(),sessions=run)).encode()); os.close(o); os.rename(S+'.new',S); print(len(run),'sessions written to',S)
except OSError as e: print('stopped.json NOT written:',e)
at=lambda s: time.strftime('%FT%TZ',time.gmtime(s)) if s else ''; q=lambda s: ' '.join(str(s or '').split())
o=os.open(sys.argv[1],os.O_WRONLY|os.O_CREAT|os.O_TRUNC,0o600); L=[]
for j in J.values():
    if j.get('state') not in ('running','queued'): continue
    p=J.get(j.get('parent')) or {}; u=j.get('turn') or {}
    L.append('\t'.join(map(q,(j.get('session'),j['state'],j.get('kind'),at(j.get('updated_at')),p.get('session') or j.get('parent'),u.get('starter') or u.get('prompter') or u.get('prompted_by'),j.get('title')))))
os.write(o,('session\tstate\tkind\tsince\tstarted by session\tturn prompted by\ttitle\n'+'\n'.join(sorted(L))+'\n').encode()); os.close(o); print(len(L),'running turns written to',sys.argv[1])
P
}
own() { mkdir -p "$B/.own/$NS" && install -m 755 "$NEW" "$B/.own/$NS/.rho.next" && mv -f "$B/.own/$NS/.rho.next" "$B/.own/$NS/rho" && [ "$(sum "$B/.own/$NS/rho")" = "$NS" ] && ln -sfn "$NS/rho" "$B/.own/.rho.next" && mv -Tf "$B/.own/.rho.next" "$B/.own/rho"; }
pid() { python3 -c 'import json,os; print(json.load(open(os.path.expanduser("~/.rho/daemon/daemon.json")))["pid"])' 2>/dev/null; }
[ "$(sum $NEW)" = $NS ] && [ "$(sum $B/rho)" = $OS ] && grep -q '^RHO_OWN_BUILD=1' $E && grep -q "^RHO_OWN_BUILD_SHA=$OS" $E || { say "ABORT files or stack.env not as expected: live $(sum $B/rho | cut -c1-12)"; exit 1; }
python3 -I $W/queuecure.py count >/dev/null || { say "ABORT queuecure.py is missing"; exit 1; }
[ "$1" != check ] || { say "check ok"; exit 0; }
left=$(( $1 - $(date +%s) )); [ $left -gt 0 ] && sleep $left
calm
pgrep -u "$(id -u)" -xaf '[^ ]*rho worktrees prune.*' && { say "ABORT rho worktrees prune runs"; exit 1; }
own || { say "ABORT .own, stack.env and the live file are untouched"; exit 1; }
cp -p $E $E.before-f340; sed "s|^RHO_OWN_BUILD_FILE=.*|RHO_OWN_BUILD_FILE=$NEW|; s|^RHO_OWN_BUILD_SHA=.*|RHO_OWN_BUILD_SHA=$NS|" $E > $E.new && chmod --reference=$E $E.new && mv -f $E.new $E || { say ABORT env; exit 1; }
install -m 755 $NEW $B/.rho.next && was=$(pid) && mv -f $B/.rho.next $B/rho || { say ABORT; exit 1; }
turns & t=$!; for i in $(seq 14); do kill -0 $t 2>/dev/null || break; sleep .5; done   # not `wait`: a read stuck in the disk can not be killed
[ "$2" != go ] || [ ! -e ~/.rho/run/swap-index ] || say "the swap of the search index is armed; what it did: ~/.rho/run/swap-index.log"
say "restarting in place, daemon $was"
cli() { env -i HOME="$HOME" RHO_HOME="$HOME/.rho" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" PATH=/usr/bin:/bin timeout 300 $B/rho daemon "$1" || say "rho daemon $1: exit $?, waiting"; }
# Background commands that outlive the daemon are unknown to f9g: nobody would watch them, and the next upgrade would deliver their old results. Only a real stop ends them. It also leaves the running turns to rho-resume, so without such commands it is the restart in place.
helpers() { n=0; for p in $(pgrep -u "$(id -u)" -xf 'rho-process-v1'); do [ "$(readlink /proc/$p/cwd)" != "$(realpath "$HOME/.rho")" ] || n=$((n+1)); done; echo $n; }
# After a real stop messages that waited stay held, and rho-resume may not release them: name them, never their text
held() { timeout 60 python3 -I - <<'EOF' || say "waiting messages: could not be read"
import glob,json,os,collections
for f in sorted(glob.glob(os.path.expanduser('~/.rho/daemon/queues/*.json'))):
    try: m=json.load(open(f)).get('messages') or []
    except (OSError,ValueError,AttributeError) as e: print('waiting messages:',os.path.basename(f),'unreadable',type(e).__name__); continue
    who=collections.Counter(o if isinstance(o,str) else next(iter(o),'?') for o in (x.get('owner') or '?' for x in m))
    if m: print('waiting messages, held until their sender or a person writes there:',os.path.basename(f)[:-5],dict(who))
EOF
}
h=0 q=0; [ "$2" = go ] || { h=$(helpers); q=$(timeout 60 python3 -I $W/queuecure.py count | tail -1); q=${q:-0}; }
# f9g sets a whole queue file aside for the field `about`. queuecure.py takes the daemon's lock as the stopped daemon lets go of it, so no f9g starts before the files are done.
cured() { f=$(mktemp) && { timeout 420 python3 -I $W/queuecure.py wait > $f 2>&1 & c=$!; for i in $(seq 100); do grep -q READY $f && break; sleep .1; done; cli stop; wait $c; r=$?; cat $f; rm -f $f; [ $r = 0 ] || say "QUEUE CURE ended with $r: look at the lines above"; }; }
if [ "$h" -gt 0 ] || [ "$q" != 0 ]; then say "$h background commands would go on unwatched, $q queues with replies or reactions f9g can not read: a real stop, then a start"; cured; held; cli start; say "background commands left: $(helpers)"; else cli restart; fi
for i in $(seq 600); do p=$(pid); [ -n "$p" ] && [ "$(sum /proc/$p/exe 2>/dev/null)" = $NS ] && timeout 20 $B/rho daemon status >/dev/null 2>&1 && { [ "$2" = go ] || index9 || say "SEARCH stays off until the index says version 9: run index9 again"; [ "$2" = go ] || say "queue files f9g set aside in the last 15 minutes: $(find ~/.rho/daemon/queues -name "*.unreadable*" -mmin -15 2>/dev/null | wc -l)"; say "RESULT $2 runs and answers, daemon $p"; exit 0; }
  [ $i = 240 ] && { say "not up after two minutes, starting the unit"; timeout 60 systemctl --user start --no-block rho-daemon.service; }; sleep 1; done
say "RESULT not up as $NS, live file $(sum $B/rho | cut -c1-12), daemon $(pid): look by hand"
