// killer PID SECONDS: kills PID with -9 at the moment a child of it exists that has not loaded its own program yet, else at the end. Says which child, and for how long it lived on that way
#define _GNU_SOURCE
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static long last(void) { char b[128]; FILE *f = fopen("/proc/loadavg", "r"); if (!f) exit(3); long p = 0; if (fgets(b, sizeof b, f)) p = atol(strrchr(b, ' ')); fclose(f); return p; }
static int same(long p, const char *me) { char n[64], e[4096]; snprintf(n, sizeof n, "/proc/%ld/exe", p); ssize_t k = readlink(n, e, sizeof e - 1); if (k < 0) return 0; e[k] = 0; return !strcmp(e, me); }
static long ppid(long p, char *comm) { char n[64], b[512]; snprintf(n, sizeof n, "/proc/%ld/stat", p); FILE *f = fopen(n, "r"); if (!f) return -1; size_t k = fread(b, 1, sizeof b - 1, f); fclose(f); b[k] = 0; char *e = strrchr(b, ')'), *s = strchr(b, '('); if (!e || !s) return -1; *e = 0; snprintf(comm, 32, "%s", s + 1); long q = -1; sscanf(e + 2, "%*c %ld", &q); return q; }
int main(int c, char **v) { (void)c; long d = atol(v[1]), a = last(), hit = 0; char me[4096], n[64], comm[32] = ""; snprintf(n, sizeof n, "/proc/%ld/exe", d); ssize_t k = readlink(n, me, sizeof me - 1); if (k < 0) return 4; me[k] = 0; double end = now() + atof(v[2]);
    while (now() < end && !hit) { long b = last(); if (b < a) a = b; for (long p = a + 1; p <= b && !hit; p++) if (ppid(p, comm) == d && same(p, me) && strcmp(comm, "rho-process-v1")) { snprintf(n, sizeof n, "/proc/%ld/cmdline", p); char q[256] = {0}; FILE *f = fopen(n, "r"); if (f) { size_t z = fread(q, 1, 255, f); fclose(f); if (z > 12 && memmem(q, z, "\0daemon\0run", 11)) hit = p; } } a = b; }
    kill(d, SIGKILL); double t = now(); if (!hit) { puts("no child seen"); return 0; }
    snprintf(n, sizeof n, "/proc/%ld/cmdline", hit); for (; now() - t < 60;) { char q[256] = {0}; FILE *f = fopen(n, "r"); if (!f) break; size_t z = fread(q, 1, 255, f); fclose(f); if (!(z > 12 && memmem(q, z, "\0daemon\0run", 11))) break; }
    printf("child %ld (%s) seen, still the daemon's for %.1f ms after the kill\n", hit, comm, (now() - t) * 1000); return 0; }
