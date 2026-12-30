// LD_PRELOAD: makes `rho daemon run` hold as many GB of touched 4 KB pages as the file $BALLAST says, and grows as that number grows. Writes the size to $BALLAST.is
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#define T 8
#define GB (1ul << 30)
static void *touch(void *p) { for (size_t i = 0; i < GB / T; i += 4096) ((char *)p)[i] = 1; return 0; }
static void *grow(void *a) { const char *f = getenv("BALLAST"); char is[4096]; snprintf(is, sizeof is, "%s.is", f); long has = 0;
    for (;; usleep(200000)) { FILE *r = fopen(f, "r"); long want = 0; if (r) { if (fscanf(r, "%ld", &want) != 1) want = 0; fclose(r); }
        if (want <= has) continue;
        while (has < want) { char *p = mmap(0, GB, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0); if (p == MAP_FAILED) break; madvise(p, GB, MADV_NOHUGEPAGE);
            pthread_t t[T]; for (int i = 0; i < T; i++) pthread_create(t + i, 0, touch, p + i * (GB / T)); for (int i = 0; i < T; i++) pthread_join(t[i], 0); has++; }
        r = fopen(is, "w"); if (r) { fprintf(r, "%ld", has); fclose(r); } } }
__attribute__((constructor)) static void init(void) { if (!getenv("BALLAST")) return; char c[256] = {0}; FILE *f = fopen("/proc/self/cmdline", "r"); if (!f) return; size_t n = fread(c, 1, 255, f); fclose(f);
    if (n > 12 && memmem(c, n, "\0daemon\0run", 11)) { pthread_t t; pthread_create(&t, 0, grow, 0); } }
