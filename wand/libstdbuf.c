/* libstdbuf.so - preload library for stdbuf (Wand implementation).
 *
 * Applied via LD_PRELOAD by the stdbuf frontend: reads the
 * _STDBUF_I/_STDBUF_O/_STDBUF_E environment variables set by stdbuf
 * and adjusts the buffering of stdin/stdout/stderr accordingly.
 * Values are "L" (line buffered), "0" (unbuffered), or a byte count
 * optionally followed by a unit suffix (K/KB/M/MB/G/GB/T/TB/P/PB/E/EB
 * and the *iB forms), matching GNU stdbuf's mode syntax.
 */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <inttypes.h>

static unsigned long long suffix_mult(const char *s) {
    if (strcmp(s, "KB") == 0) return 1000ULL;
    if (strcmp(s, "MB") == 0) return 1000000ULL;
    if (strcmp(s, "GB") == 0) return 1000000000ULL;
    if (strcmp(s, "TB") == 0) return 1000000000000ULL;
    if (strcmp(s, "PB") == 0) return 1000000000000000ULL;
    if (strcmp(s, "EB") == 0) return 1000000000000000000ULL;
    if (strcmp(s, "k") == 0 || strcmp(s, "K") == 0 || strcmp(s, "KiB") == 0) return 1024ULL;
    if (strcmp(s, "M") == 0 || strcmp(s, "MiB") == 0) return 1048576ULL;
    if (strcmp(s, "G") == 0 || strcmp(s, "GiB") == 0) return 1073741824ULL;
    if (strcmp(s, "T") == 0 || strcmp(s, "TiB") == 0) return 1099511627776ULL;
    if (strcmp(s, "P") == 0 || strcmp(s, "PiB") == 0) return 1125899906842624ULL;
    if (strcmp(s, "E") == 0 || strcmp(s, "EiB") == 0) return 1152921504606846976ULL;
    return 0;
}

static void apply_env(const char *name, FILE *f) {
    const char *v = getenv(name);
    char *end = NULL;
    unsigned long long n;
    unsigned long long mult;
    __uint128_t total;
    char *buf;
    if (v == NULL || *v == '\0') {
        return;
    }
    if (strcmp(v, "L") == 0) {
        setvbuf(f, NULL, _IOLBF, 0);
        return;
    }
    n = strtoull(v, &end, 10);
    if (end == v) {
        return;
    }
    if (*end != '\0') {
        mult = suffix_mult(end);
        if (mult == 0) {
            return;
        }
    } else {
        mult = 1;
    }
    if (n == 0) {
        setvbuf(f, NULL, _IONBF, 0);
        return;
    }
    total = (__uint128_t)n * mult;
    if (total > ( (__uint128_t)SIZE_MAX)) {
        total = SIZE_MAX;
    }
    buf = (char *)malloc((size_t)total);
    if (buf == NULL) {
        fprintf(stderr, "failed to allocate a %ju byte stdio buffer\n",
                (uintmax_t)total);
        setvbuf(f, NULL, _IOFBF, 0);
        return;
    }
    setvbuf(f, buf, _IOFBF, (size_t)total);
}

__attribute__((constructor)) static void stdbuf_init(void) {
    apply_env("_STDBUF_I", stdin);
    apply_env("_STDBUF_O", stdout);
    apply_env("_STDBUF_E", stderr);
}
