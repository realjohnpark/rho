#!/usr/bin/env python3
"""Messages that wait in main's queue files (<rho home>/daemon/queues), for a way back to a rho that doesn't read them.
  queues.py check [HOME]        before the way back: names the sessions with waiting messages. 0 none, 3 some, 2 can't tell
  queues.py take OUT [HOME]     once the older rho runs (or none does): writes them to OUT/messages.json and moves the queue files to OUT/files
  queues.py give OUT [HOME]     before resume.py: gives each session its messages. 0 all given, 4 some left (run it again, none is given twice)
Never prints the text of a message."""
import fcntl, glob, hashlib, json, os, re, socket, sys, time
def say(*a): print(time.strftime("%FT%TZ", time.gmtime()), *a, flush=True)
def stop(code, *a): say(*a); sys.exit(code)
cmd = sys.argv[1] if len(sys.argv) > 1 else ""
if cmd not in ("check", "take", "give"): stop(2, __doc__)
rest = sys.argv[2:]; OUT = os.path.abspath(rest.pop(0)) if cmd != "check" and rest else None
if cmd != "check" and not OUT: stop(2, __doc__)
H = os.path.abspath(rest[0] if rest else os.path.expanduser("~/.rho")); D = H + "/daemon"; Q = D + "/queues"
WAIT = int(os.environ.get("QUEUES_WAIT", "900")); os.umask(0o077)

def write(path, value):
    with open(path + ".new", "w") as f: json.dump(value, f, indent=1); f.flush(); os.fsync(f.fileno())
    os.rename(path + ".new", path); d = os.open(os.path.dirname(path), os.O_RDONLY); os.fsync(d); os.close(d)

class Rho:
    def __init__(s):
        pid = json.load(open(D + "/daemon.json"))["pid"]
        env = dict(e.split("=", 1) for e in open(f"/proc/{pid}/environ").read().split("\0") if "=" in e)
        run = env.get("RHO_DAEMON_RUNTIME_DIR") or (env.get("XDG_RUNTIME_DIR") or f"/run/user/{os.getuid()}") + "/rho"
        err = OSError("no socket under " + run)
        for path in glob.glob(run + "/**/daemon.sock", recursive=True):
            s.s = socket.socket(socket.AF_UNIX); s.s.settimeout(180)
            try:
                s.s.connect(path); s.f = s.s.makefile("rb"); s.n = 0
                s.hello = s.call("rho/hello", {"protocol": {"major": 0, "minor": 1}, "client": {"name": "queues-script", "version": "1"}, "role": "agent", "capabilities": []})
                if s.hello["daemon"].get("pid") == pid: return
            except (OSError, EOFError) as e: err = e
        raise err
    def call(s, method, params):
        s.n += 1; s.s.sendall((json.dumps({"jsonrpc": "2.0", "id": s.n, "method": method, "params": params}) + "\n").encode())
        while True:
            line = s.f.readline()
            if not line: raise EOFError("connection closed")
            m = json.loads(line)
            if m.get("id") == s.n and "method" not in m:
                if "error" in m: raise RuntimeError(json.dumps(m["error"])[:300])
                return m["result"]
def daemon_runs():
    try: f = open(D + "/daemon.lock")
    except FileNotFoundError: return False
    try: fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB); return False
    except BlockingIOError: return True
def knows_queues(): return '"prompt_queue"' in json.dumps(Rho().hello)

def last_turns():
    """per session, the last turn of its newest job"""
    new = {}
    for p in glob.glob(D + "/jobs/*.json"):
        try: r = json.load(open(p))
        except (OSError, ValueError): continue
        s, t = r.get("session"), r.get("turn")
        if s and t and r.get("updated_at", 0) >= new.get(s, (-1,))[0]: new[s] = (r.get("updated_at", 0), t, r.get("title"))
    return new
def began(session, m, last):
    """a message leaves its queue only after its turn began, so a killed daemon can leave one that ran"""
    t = last.get(session, (0, {}))[1]
    if isinstance(t, dict) and t.get("began") and t.get("key_digest") == m["key"]: return True
    want = b"prompt-" + m["key"].encode() + b"-"
    for p in glob.glob(f"{glob.escape(H)}/sessions/*/*{glob.escape(session)}/session.jsonl"):
        with open(p, "rb") as f:
            if any(want in line for line in f): return True
    return False
def read():
    """what waits, and the files that don't read"""
    found, bad = [], []
    try: names = sorted(os.listdir(Q))
    except FileNotFoundError: return found, bad
    last = last_turns()
    for n in names:
        p = Q + "/" + n
        if n.endswith(".told") or not os.path.isfile(p): continue
        if ".unreadable" in n: 
            if not os.path.exists(p + ".told"): bad.append(p)
            continue
        if not n.endswith(".json"): bad.append(p); continue
        s = n[:-5]
        try:
            q = json.load(open(p))
            if set(q) - {"run_on", "messages", "settings"}: raise ValueError("unknown field")
            ms = []
            for m in q["messages"]:
                if not isinstance(m["content"], list) or not m["content"] or not isinstance(m["turn"], str): raise ValueError("no content")
                m["grant"]["scope"]; m["owner"]; ms.append(m)
        except (OSError, ValueError, KeyError, TypeError): bad.append(p); continue
        ran = [m["turn"] for m in ms if began(s, m, last)]
        found.append({"session": s, "title": last.get(s, (0, 0, None))[2], "file": p, "ran": ran, "messages": [m for m in ms if m["turn"] not in ran], "settings": q.get("settings", [])})
    return found, bad
def who(m):
    o = m["owner"]
    if o == "person": return "the person"
    if isinstance(o, dict) and "session" in o:
        a = o["session"]; return "session " + (a if isinstance(a, str) else a.get("session", "?") + " of another machine")
    return {"agent": "an agent", "bot": "the bot"}.get(o if isinstance(o, str) else "", "another machine")
def tell(e):
    c = {}
    for m in e["messages"]: c[who(m)] = c.get(who(m), 0) + 1
    say("  ", e["session"], f"({e['title']})" if isinstance(e["title"], str) else "", "waiting:", ", ".join(f"{n} from {w}" for w, n in c.items()) or "none", f"| settings that wait: {len(e['settings'])}" if e["settings"] else "")

if cmd == "check":
    try: found, bad = read()
    except OSError as e: stop(2, "can't read the queue folder:", e)
    waits = [e for e in found if e["messages"] or e["settings"]]
    for e in waits: tell(e)
    for p in bad: say("   UNREADABLE", os.path.basename(p))
    say(f"{sum(len(e['messages']) for e in waits)} messages wait in {len(waits)} sessions, {len(bad)} files don't read"); sys.exit(2 if bad else 3 if waits else 0)

if cmd == "take":
    if daemon_runs():
        try: known = knows_queues()
        except Exception as e: stop(2, "the running daemon doesn't answer, nothing taken:", e)
        if known: stop(2, "the running daemon works on these queues itself, nothing taken")
    os.makedirs(OUT + "/files", exist_ok=True); L = OUT + "/messages.json"
    have = json.load(open(L)) if os.path.exists(L) else []
    found, bad = read(); known = {(e["session"], m["turn"]) for e in have for m in e["messages"]}
    for e in found:
        e["messages"] = [m for m in e["messages"] if (e["session"], m["turn"]) not in known]; e["given"] = []
        have.append(e)
    write(L, have); assert json.load(open(L)) == have
    for p in [e["file"] for e in found] + bad:
        to = f"{OUT}/files/{os.path.basename(p)}"; k = 1
        while os.path.exists(to): k += 1; to = f"{OUT}/files/{os.path.basename(p)}.{k}"
        try: os.rename(p, to)
        except OSError:   # another file system
            import shutil; shutil.copy2(p, to); assert open(p, "rb").read() == open(to, "rb").read(); os.remove(p)
    for e in found: tell(e)
    for p in bad: say("   UNREADABLE, kept in files:", os.path.basename(p))
    say(f"taken: {sum(len(e['messages']) for e in found)} messages of {len(found)} sessions, {sum(len(e['ran']) for e in found)} left out because they ran already, in {OUT}"); sys.exit(2 if bad else 0)

# give
L = OUT + "/messages.json"
if not os.path.exists(L): stop(0, "nothing was taken")
have = json.load(open(L)); c = Rho()
if '"prompt_queue"' in json.dumps(c.hello): say("the running rho keeps queues itself; giving the messages all the same")
FULL = {"access": "write", "workspaces": "any"}
HEAD = "Rho was changed to an older build that doesn't read the queue of waiting messages. A script gives you what waited for you, in order. If your turn was cut off by it, go on where you left off, after a look at what really went through."
def limited(m): return {k: v for k, v in m["grant"]["scope"].items() if v is not None} != FULL
def wire(g): s = g["scope"]; return {k: v for k, v in dict(depth=g["depth"], access=s["access"], workspaces=s["workspaces"], origin=s.get("origin"), max_permission_mode=s.get("max_mode")).items() if v is not None}
def content(ms):
    out = [{"type": "text", "text": HEAD}]
    for m in ms:
        at = time.strftime(" at %FT%TZ", time.gmtime(m["sent_ms"] / 1000)) if m.get("sent_ms") else ""
        out += [{"type": "text", "text": f"\n[Message from {who(m)}, sent{at}]"}] + m["content"]
    return out
def groups(e):
    left = [m for m in e["messages"] if m["turn"] not in e["given"] and not m.get("triggered")]
    free = [m for m in left if not limited(m)]
    return ([free] if free else []) + [[m] for m in left if limited(m)]   # one that may do less gets a turn of its own, with its own limits
end = time.time() + WAIT; err = {}
while True:
    todo = [(e, g[0]) for e in have for g in [groups(e)] if g]
    if not todo: break
    moved = False
    for e, ms in todo:
        s = e["session"]; key = "queues-" + hashlib.sha256(" ".join([s] + [m["turn"] for m in ms]).encode()).hexdigest()[:40]
        p = {"session": s, "content": content(ms), "environment": {}, "idempotency_key": key}
        if len(ms) == 1 and limited(ms[0]): p["grant"] = wire(ms[0]["grant"])
        try:
            c.call("rho/session/attach", {"session": s, "environment": {}, "setup": {"idle_wake": "turn"}}); c.call("rho/session/prompt", p)
            e["given"] += [m["turn"] for m in ms]; write(L, have); err.pop(s, None); moved = True; say("  ", s, "given", len(ms))
        except (RuntimeError, OSError, EOFError) as x:
            err[s] = re.sub(r"\s+", " ", str(x))[:200]
            if not isinstance(x, RuntimeError):
                try: c = Rho()
                except Exception: pass
    if time.time() > end: break
    if not moved: time.sleep(2)
left = [e for e in have if any(m["turn"] not in e["given"] for m in e["messages"])]
for e in left:
    n = sum(m["turn"] not in e["given"] for m in e["messages"]); t = sum(bool(m.get("triggered")) for m in e["messages"] if m["turn"] not in e["given"])
    say("   LEFT", e["session"], n, "messages", f"({t} from a trigger's run, give them by hand)" if t else "", err.get(e["session"], ""))
for e in have:
    if e["settings"]: say("   setting that waited, set it by hand:", e["session"], [x.get("type") or x.get("setting") or sorted(x)[0] if isinstance(x, dict) else "?" for x in e["settings"]])
say(f"given {sum(len(e['given']) for e in have)} of {sum(len(e['messages']) for e in have)}"); sys.exit(4 if left else 0)
