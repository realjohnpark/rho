#!/usr/bin/env python3
"""Waiting messages of rho 3.40 for f9g, which sets a whole queue file aside for the field `about` (what a reply or reaction is about).
  queuecure.py count [HOME]   how many files and messages hold the field. Changes nothing
  queuecure.py wait [HOME]    start it BEFORE the daemon is stopped: prints READY, takes the daemon's lock as soon as the daemon let go,
                              removes the field, lets go of the lock. While it holds the lock no daemon starts
Copies of the changed files: HOME/daemon/queues-before-TIME. Prints counts and file names, never a text. 0 done, 3 a file was left alone, 2 nothing done."""
import errno, fcntl, json, os, sys, time
cmd = sys.argv[1] if len(sys.argv) > 1 else ""; H = os.path.abspath(sys.argv[2] if len(sys.argv) > 2 else os.path.expanduser("~/.rho"))
D = H + "/daemon"; Q = D + "/queues"; FIELD = "about"
def say(*a): print(time.strftime("%FT%TZ", time.gmtime()), "queue cure:", *a, flush=True)
def files():
    try: names = sorted(n for n in os.listdir(Q) if n.endswith(".json"))
    except FileNotFoundError: names = []
    for n in names:
        try:
            raw = open(f"{Q}/{n}", "rb").read(); doc = json.loads(raw); hits = sum(FIELD in m for m in doc["messages"])
            yield n, raw, doc, hits, None
        except (OSError, ValueError, KeyError, TypeError) as e: yield n, None, None, 0, type(e).__name__
def sync(d):
    f = os.open(d, os.O_RDONLY | os.O_DIRECTORY)
    try: os.fsync(f)
    finally: os.close(f)
def put(path, data):
    f = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    try:
        while data: data = data[os.write(f, data):]
        os.fsync(f)
    finally: os.close(f)
def cure():
    copy = f"{D}/queues-before-{time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())}"; seen = done = gone = 0; left = []
    for n, raw, doc, hits, bad in files():
        seen += 1
        if bad: left.append(n); say(f"{n} can't be read ({bad}) and stays as it is"); continue
        if not hits: continue
        try:
            if not os.path.isdir(copy): os.mkdir(copy, 0o700); sync(D)
            put(f"{copy}/{n}", raw); sync(copy)
            for m in doc["messages"]: m.pop(FIELD, None)
            new = f"{Q}/{n}.cure"
            if os.path.lexists(new): os.unlink(new)
            put(new, json.dumps(doc, ensure_ascii=False, separators=(",", ":")).encode()); os.rename(new, f"{Q}/{n}"); sync(Q)
            done += 1; gone += hits
        except OSError as e: left.append(n); say(f"{n} could not be changed ({errno.errorcode.get(e.errno)}) and stays as it is")
    say(f"{seen} files, {done} changed, the field removed from {gone} messages, {len(left)} left alone" + (f". Copies in {copy}" if done else "")); return 3 if left else 0
if cmd == "count":
    F = list(files()); say(f"{len(F)} files, {sum(f[3] > 0 for f in F)} with the field, {sum(f[3] for f in F)} messages, {sum(f[4] is not None for f in F)} unreadable"); print(sum(f[3] > 0 for f in F)); sys.exit(0)
if cmd != "wait": print(__doc__); sys.exit(2)
limit = time.monotonic() + float(os.environ.get("CURE_WAIT", "300")); lock = os.open(D + "/daemon.lock", os.O_RDWR | os.O_CREAT | os.O_CLOEXEC, 0o600); print("READY", flush=True)
while True:
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if os.path.samestat(os.stat(D + "/daemon.lock"), os.fstat(lock)): break
        os.close(lock); lock = os.open(D + "/daemon.lock", os.O_RDWR | os.O_CREAT | os.O_CLOEXEC, 0o600)
    except BlockingIOError: time.sleep(.002)
    if time.monotonic() > limit: say("the daemon still holds its lock. NOTHING was changed"); sys.exit(2)
sys.exit(cure())
