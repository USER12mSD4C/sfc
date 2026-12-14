sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_shuf
    u8* data = null;
    u64 dcap = 0;
    u64 dlen = 0;
    u64* offs = null;
    u64 ocap = 0;
    u64 noffs = 0;
    u64 rng = 0;
    u8 sep = 10;
EOS

fn rnd() -> u64 {
    u64 x = ewil_shuf:rng;
    x = x ^ (x >> 12);
    x = x ^ (x << 25);
    x = x ^ (x >> 27);
    ewil_shuf:rng = x;
    return(x * 2685821657736338717);
}

fn seed_rng() {
    u64 ts[2];
    ts[0] = 0;
    ts[1] = 0;
    sys_clock_gettime(1, ts*adr);
    u64 t = mem_load_u64(ts*adr) * 1000000000 + mem_load_u64(ts*adr + 8);
    u64 p = sys_getpid();
    ewil_shuf:rng = t ^ (p << 32) ^ 0x9e3779b97f4a7c15;
    if (ewil_shuf:rng == 0) { ewil_shuf:rng = 1; }
    rnd();
    rnd();
}

fn data_reserve(u64 extra) -> u64 {
    if (ewil_shuf:dlen + extra <= ewil_shuf:dcap) { return(1); }
    u64 ncap = ewil_shuf:dcap * 2;
    if (ncap < ewil_shuf:dlen + extra) { ncap = ewil_shuf:dlen + extra + 65536; }
    u8* nd = malloc(ncap);
    if (nd == null) { return(0); }
    u64 i = 0;
    while (i < ewil_shuf:dlen) { nd[i] = ewil_shuf:data[i]; i = i + 1; }
    ewil_shuf:data = nd;
    ewil_shuf:dcap = ncap;
    return(1);
}

fn add_line(u8* line, u64 len) {
    if (data_reserve(len + 1) == 0) { return; }
    if (ewil_shuf:noffs + 1 > ewil_shuf:ocap) {
        u64 ncap = ewil_shuf:ocap * 2;
        if (ncap < ewil_shuf:noffs + 1) { ncap = ewil_shuf:noffs + 1024; }
        u64* no = malloc(ncap * 8);
        if (no == null) { return; }
        u64 i = 0;
        while (i < ewil_shuf:noffs) { no[i] = ewil_shuf:offs[i]; i = i + 1; }
        ewil_shuf:offs = no;
        ewil_shuf:ocap = ncap;
    }
    ewil_shuf:offs[ewil_shuf:noffs] = ewil_shuf:dlen;
    ewil_shuf:noffs = ewil_shuf:noffs + 1;
    u64 i = 0;
    while (i < len) { ewil_shuf:data[ewil_shuf:dlen] = line[i]; ewil_shuf:dlen = ewil_shuf:dlen + 1; i = i + 1; }
    ewil_shuf:data[ewil_shuf:dlen] = 0;
    ewil_shuf:dlen = ewil_shuf:dlen + 1;
}

fn line_len(u64 idx) -> u64 {
    u64 st = ewil_shuf:offs[idx];
    u64 i = st;
    while (ewil_shuf:data[i] != 0) { i = i + 1; }
    return(i - st);
}

fn read_all(u64 fd) -> u64 {
    u8 buf[32768];
    u64 start = 0;
    u64 total = 0;
    u64 field = 0;
    u64 rem = 0;
    u64 m = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr + start, 32768 - start);
        if (n < 0) { return(1); }
        if (n == 0) { break; }
        total = start + (u64)n;
        field = 0;
        u64 k = 0;
        while (k < total) {
            if (buf[k] == ewil_shuf:sep) {
                add_line(buf*adr + field, k - field);
                field = k + 1;
            }
            k = k + 1;
        }
        rem = total - field;
        m = 0;
        while (m < rem) { buf[m] = buf[field + m]; m = m + 1; }
        start = rem;
        if (start == 32768) {
            add_line(buf*adr, start);
            start = 0;
        }
    }
    if (start > 0) { add_line(buf*adr, start); }
    return(0);
}

fn shuffle() {
    u64 i = ewil_shuf:noffs;
    while (i > 1) {
        i = i - 1;
        u64 j = rnd() % (i + 1);
        u64 t = ewil_shuf:offs[i];
        ewil_shuf:offs[i] = ewil_shuf:offs[j];
        ewil_shuf:offs[j] = t;
    }
}

fn out_line(u64 idx) {
    u64 st = ewil_shuf:offs[idx];
    u64 len = line_len(idx);
    write_all(1, ewil_shuf:data + st, len);
    u8 s[1];
    s[0] = ewil_shuf:sep;
    write_all(1, s*adr, 1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(4 * 1024 * 1024);
    u64 echo = 0;
    u64 repeat = 0;
    u64 zero = 0;
    u64 have_n = 0;
    u64 ncount = 0;
    u64 range = 0;
    u64 rlo = 0;
    u64 rhi = 0;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u8 numbuf[32];
    ewil_shuf:dcap = 65536;
    ewil_shuf:data = malloc(65536);
    ewil_shuf:ocap = 1024;
    ewil_shuf:offs = malloc(8192);
    if (ewil_shuf:data == null || ewil_shuf:offs == null) { eprint("shuf: out of memory\n"); return(1); }

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-e") == 0 || strcmp(a, "--echo") == 0) { echo = 1; i = i + 1; continue; }
        if (strcmp(a, "-r") == 0 || strcmp(a, "--repeat") == 0) { repeat = 1; i = i + 1; continue; }
        if (strcmp(a, "-z") == 0 || strcmp(a, "--zero-terminated") == 0) { zero = 1; i = i + 1; continue; }
        if ((strcmp(a, "-n") == 0 || strcmp(a, "--head-count") == 0) && i + 1 < argc) {
            ncount = atoi(get_arg(argv, i + 1));
            have_n = 1;
            i = i + 2;
            continue;
        }
        if ((strcmp(a, "-i") == 0 || strcmp(a, "--input-range") == 0) && i + 1 < argc) {
            u8* v = get_arg(argv, i + 1);
            u64 k = 0;
            while (v[k] >= 48 && v[k] <= 57) { rlo = rlo * 10 + (u64)(v[k] - 48); k = k + 1; }
            if (v[k] == 45) { k = k + 1; }
            while (v[k] >= 48 && v[k] <= 57) { rhi = rhi * 10 + (u64)(v[k] - 48); k = k + 1; }
            range = 1;
            i = i + 2;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) { eprint("shuf: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (zero == 1) { ewil_shuf:sep = 0; }
    seed_rng();

    if (range == 1) {
        if (rhi < rlo) { eprint("shuf: invalid range\n"); return(1); }
        u64 v = rlo;
        while (v <= rhi) {
            u64 m = v;
            u64 d = 0;
            if (m == 0) { numbuf[0] = 48; d = 1; }
            while (m > 0) { d = d + 1; numbuf[32 - d] = (u8)(48 + m % 10); m = m / 10; }
            add_line(numbuf*adr + 32 - d, d);
            if (v == rhi) { break; }
            v = v + 1;
        }
    } else if (echo == 1) {
        while (first < argc) {
            u8* a = get_arg(argv, first);
            add_line(a, strlen(a));
            first = first + 1;
        }
    } else {
        u64 fd = 0;
        if (first < argc && strcmp(get_arg(argv, first), "-") != 0) {
            fd = sys_open(get_arg(argv, first), O_RDONLY, 0);
            if (syscall_error(fd) == 1) { eprint("shuf: cannot open\n"); return(1); }
        }
        rc = read_all(fd);
        if (fd != 0) { sys_close(fd); }
    }

    if (repeat == 1) {
        if (have_n == 0) { eprint("shuf: --repeat needs --head-count\n"); return(1); }
        u64 done = 0;
        while (done < ncount && ewil_shuf:noffs > 0) {
            out_line(rnd() % ewil_shuf:noffs);
            done = done + 1;
        }
    } else {
        shuffle();
        u64 limit = ewil_shuf:noffs;
        if (have_n == 1 && ncount < limit) { limit = ncount; }
        i = 0;
        while (i < limit) { out_line(i); i = i + 1; }
    }
    out_flush();
    return(rc);
}
