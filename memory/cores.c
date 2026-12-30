// LD_PRELOAD: the program sees CORES processors (default 192), so its own choices for a large machine run on a small one.
#define _GNU_SOURCE
#include <sched.h>
#include <stdlib.h>
#include <string.h>
int sched_getaffinity(pid_t p, size_t n, cpu_set_t *s) { (void)p; const char *e = getenv("CORES"); int c = e ? atoi(e) : 192; memset(s, 0, n); for (int i = 0; i < c && (size_t)i < n * 8; i++) CPU_SET_S(i, n, s); return 0; }
