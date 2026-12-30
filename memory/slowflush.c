// LD_PRELOAD: makes every fsync and fdatasync of a job record slower and counts it: the file under .../daemon/jobs/ and the folder .../daemon/jobs itself.
// Also stalls (see stall): the fields period_us and stall_us of the shared page. O_CREAT, O_TRUNC, rename, unlink, mkdir, chmod, ftruncate, write and flush wait.
//   SLOWFLUSH_CTL=<file>  required, else nothing is delayed or counted. Shared by all processes that name it. slowflush.py reads and sets it while the program runs.
//   SLOWFLUSH_MS=<n>      optional start value of the delay, only when the file is new.
// One record write makes two such calls (file, then folder), so it takes at least twice the delay.
// Calls sleep side by side, before the real call. A removal flushes the folder only.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdint.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
struct ctl { uint64_t magic, delay_us, file, folder, slept_ns, inside, most_inside, processes, period_us, stall_us, stalled; };
static struct ctl *C; static int (*rs)(int), (*rd)(int);
#define ADD(f, n) __atomic_add_fetch(&C->f, (uint64_t)(n), __ATOMIC_RELAXED)
__attribute__((constructor)) static void init(void) {
    rs = dlsym(RTLD_NEXT, "fsync"); rd = dlsym(RTLD_NEXT, "fdatasync");
    const char *p = getenv("SLOWFLUSH_CTL"); if (!p) return;
    int f = open(p, O_RDWR | O_CREAT | O_CLOEXEC, 0600);
    if (f < 0 || ftruncate(f, 4096)) { perror("slowflush"); _exit(97); }
    C = mmap(0, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, f, 0); close(f);
    if (C == MAP_FAILED) { perror("slowflush"); _exit(97); }
    uint64_t none = 0; const char *ms = getenv("SLOWFLUSH_MS");
    if (__atomic_compare_exchange_n(&C->magic, &none, 0x4853554c46574f4cull, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST) && ms) C->delay_us = (uint64_t)(atof(ms) * 1000);
    ADD(processes, 1);
}
// SLOWFLUSH_PATH: parts of a path, split by commas; a flush of any file or folder whose path has one is slowed. Default /daemon/jobs
static int hit(const char *p) { const char *w = getenv("SLOWFLUSH_PATH"); if (!w || !*w) w = "/daemon/jobs";
    while (*w) { size_t n = strcspn(w, ","); if (n && memmem(p, strlen(p), w, n)) return 1; w += n; if (*w) w++; } return 0; }
static void nap(uint64_t us) { struct timespec t = { us / 1000000, us % 1000000 * 1000 }; while (nanosleep(&t, &t) && errno == EINTR) {} }
// A full disk journal: with period_us set, everything that changes files under the path waits for the end of the stall, stall_us long, that begins every period_us of the clock, for all processes at once.
static void stall(void) {
    uint64_t p = __atomic_load_n(&C->period_us, __ATOMIC_RELAXED); if (!p) return;
    struct timespec n; clock_gettime(CLOCK_REALTIME, &n); uint64_t at = (n.tv_sec * 1000000ull + n.tv_nsec / 1000) % p, l = __atomic_load_n(&C->stall_us, __ATOMIC_RELAXED);
    if (at < l) { int e = errno; ADD(stalled, 1); nap(l - at); errno = e; }
}
// SLOWFLUSH_ONLY=1: only flushes wait for the end of a stall, writes and renames go through
static int on(void) { return C && !getenv("SLOWFLUSH_ONLY") && __atomic_load_n(&C->period_us, __ATOMIC_RELAXED); }
static void at_path(const char *p) { if (on() && p && hit(p)) stall(); }
static void at_fd(int fd) { if (!on()) return; char l[32], p[4096]; snprintf(l, sizeof l, "/proc/self/fd/%d", fd); int e = errno; ssize_t n = readlink(l, p, sizeof p - 1); errno = e; if (n > 0 && (p[n] = 0, hit(p))) stall(); }
static int call(int (*f)(int), int fd) {
    if (!C) return f(fd);
    char l[32], p[4096]; snprintf(l, sizeof l, "/proc/self/fd/%d", fd); int e = errno;
    ssize_t n = readlink(l, p, sizeof p - 1); errno = e; if (n <= 0) return f(fd);
    p[n] = 0; if (!hit(p)) return f(fd);
    ADD(file, 1); stall();
    uint64_t us = __atomic_load_n(&C->delay_us, __ATOMIC_RELAXED);
    if (us) {
        uint64_t in = ADD(inside, 1), m = __atomic_load_n(&C->most_inside, __ATOMIC_RELAXED);
        while (in > m && !__atomic_compare_exchange_n(&C->most_inside, &m, in, 0, __ATOMIC_RELAXED, __ATOMIC_RELAXED)) {}
        struct timespec a, b, t = { us / 1000000, us % 1000000 * 1000 }; clock_gettime(CLOCK_MONOTONIC, &a);
        while (nanosleep(&t, &t) && errno == EINTR) {}
        clock_gettime(CLOCK_MONOTONIC, &b); errno = e; ADD(inside, -1);
        ADD(slept_ns, (b.tv_sec - a.tv_sec) * 1000000000ll + b.tv_nsec - a.tv_nsec);
    }
    return f(fd);
}
int fsync(int fd) { return call(rs, fd); }
int fdatasync(int fd) { return call(rd, fd); }
#define REAL(n) static __typeof__(n) *r; if (!r) r = dlsym(RTLD_NEXT, #n)
#define MODE int m = 0; if (fl & (O_CREAT | O_TMPFILE)) { va_list v; va_start(v, fl); m = va_arg(v, int); va_end(v); } if (fl & (O_CREAT | O_TRUNC))
int open(const char *p, int fl, ...) { REAL(open); MODE at_path(p); return r(p, fl, m); }
int open64(const char *p, int fl, ...) { REAL(open64); MODE at_path(p); return r(p, fl, m); }
int openat(int d, const char *p, int fl, ...) { REAL(openat); MODE at_path(p); return r(d, p, fl, m); }
int openat64(int d, const char *p, int fl, ...) { REAL(openat64); MODE at_path(p); return r(d, p, fl, m); }
int rename(const char *a, const char *b) { REAL(rename); at_path(b); return r(a, b); }
// One that is not there fails without a change to the journal, so it does not wait.
int unlink(const char *p) { REAL(unlink); if (on() && access(p, F_OK)) return r(p); at_path(p); return r(p); }
int mkdir(const char *p, mode_t m) { REAL(mkdir); at_path(p); return r(p, m); }
int chmod(const char *p, mode_t m) { REAL(chmod); at_path(p); return r(p, m); }
int fchmod(int f, mode_t m) { REAL(fchmod); at_fd(f); return r(f, m); }
int ftruncate64(int f, off64_t n) { REAL(ftruncate64); at_fd(f); return r(f, n); }
ssize_t write(int f, const void *b, size_t n) { REAL(write); if (f > 2) at_fd(f); return r(f, b, n); }
ssize_t pwrite64(int f, const void *b, size_t n, off64_t o) { REAL(pwrite64); at_fd(f); return r(f, b, n, o); }
