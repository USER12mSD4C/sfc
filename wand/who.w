sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.who
    u8 ubuf[1048576];
    u8 nbuf[65536];
    u64 count = 0;
    i64 tzoff = 0;
EOS

fn pad2(u64 v) {
    if (v < 10) { print_char(48); }
    print_number(v);
}

fn pad_field(u8* s, u64 w) {
    u64 n = strlen(s);
    print_string(s);
    while (n < w) { print_char(32); n = n + 1; }
}

// Copy a NUL-terminated (or field-bounded) string into dst, max w chars.
fn copy_field(u8* dst, u8* src, u64 w) {
    u64 i = 0;
    while (i < w - 1 && src[i] != 0) { dst[i] = src[i]; i = i + 1; }
    dst[i] = 0;
}

fn print_time(i64 ts) {
    i64 t = ts + who:tzoff;
    u64 ut = (u64)t;
    u64 secs = ut % 86400;
    u64 days = ut / 86400;
    u64 h = secs / 3600;
    u64 mi = (secs % 3600) / 60;
    u64 z = days + 719468;
    u64 era = z / 146097;
    u64 doe = z - era * 146097;
    u64 yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    u64 y = yoe + era * 400;
    u64 doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    u64 mp = (5 * doy + 2) / 153;
    u64 d = doy - (153 * mp + 2) / 5 + 1;
    u64 mo = mp + 3;
    if (mp >= 10) { mo = mp - 9; y = y + 1; }
    print_number(y); print_char(45); pad2(mo); print_char(45); pad2(d);
    print_char(32);
    pad2(h); print_char(58); pad2(mi);
}

fn rec_type(u64 rec) -> u64 {
    return((u64)who:ubuf[rec] + ((u64)who:ubuf[rec + 1] << 8));
}

fn rec_time(u64 rec) -> i64 {
    u64 v = (u64)who:ubuf[rec + 340] | ((u64)who:ubuf[rec + 341] << 8)
        | ((u64)who:ubuf[rec + 342] << 16) | ((u64)who:ubuf[rec + 343] << 24);
    if (v >= 2147483648) { return((i64)v - 4294967296); }
    return((i64)v);
}

fn print_user_line(u64 rec) {
    copy_field(who:nbuf*adr, who:ubuf*adr + rec + 44, 32);
    pad_field(who:nbuf*adr, 8);
    print_char(32);
    copy_field(who:nbuf*adr, who:ubuf*adr + rec + 8, 32);
    pad_field(who:nbuf*adr, 12);
    print_char(32);
    print_time(rec_time(rec));
    print_char(10);
}

fn header() {
    pad_field("NAME", 8);
    print_char(32);
    pad_field("LINE", 12);
    print_char(32);
    pad_field("TIME", 16);
    print_char(32);
    print_string("COMMENT");
    print_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 opt_h = 0;
    u64 opt_q = 0;
    u64 opt_b = 0;
    u64 i = 1;
    u64 fd = 0;
    u64 n = 0;
    i64 r = 0;
    u64 rec = 0;
    u64 type = 0;
    u8* a = null;
    u64 ts[2];
    u8 tzbuf[8];
    u64 k = 0;
    u32 west_u = 0;
    i64 west = 0;
    u64 first = 1;

    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "-H") == 0 || strcmp(a, "--heading") == 0) { opt_h = 1; }
        else if (strcmp(a, "-q") == 0 || strcmp(a, "--count") == 0) { opt_q = 1; }
        else if (strcmp(a, "-b") == 0 || strcmp(a, "--boot") == 0) { opt_b = 1; }
        else if (strcmp(a, "-s") == 0 || strcmp(a, "--short") == 0) { }
        else if (strcmp(a, "--help") == 0) {
            print_string("Usage: who [OPTION]... [ FILE | ARG1 ARG2 ]\n  -b, --boot       time of last system boot\n  -H, --heading    print line of column headings\n  -q, --count      all logins, with the user's login time\n");
            return(0);
        }
        else if (strcmp(a, "--version") == 0) { print_string("who (sfc wand coreutils) 1.0\n"); return(0); }
        else { eprint("who: invalid option\n"); return(1); }
        i = i + 1;
    }

    // Local time offset, from gettimeofday's timezone (minutes west of UTC).
    k = 0;
    while (k < 8) { tzbuf[k] = 0; k = k + 1; }
    sys_gettimeofday(ts*adr, tzbuf*adr);
    west_u = (u32)tzbuf[0] | ((u32)tzbuf[1] << 8) | ((u32)tzbuf[2] << 16) | ((u32)tzbuf[3] << 24);
    west = (i64)west_u;
    if (west >= 2147483648) { west = west - 4294967296; }
    who:tzoff = 0 - west * 60;

    fd = sys_open("/var/run/utmp", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { fd = sys_open("/run/utmp", O_RDONLY, 0); }
    if (syscall_error(fd) == 0) {
        while (n < 1048576) {
            r = (i64)sys_read(fd, who:ubuf*adr + n, 1048576 - n);
            if (r <= 0) { break; }
            n = n + (u64)r;
        }
        sys_close(fd);
    }

    if (opt_b == 1) {
        rec = 0;
        while (rec + 384 <= n) {
            if (rec_type(rec) == 2) {
                pad_field("", 8); print_char(32);
                pad_field("system boot", 12); print_char(32);
                print_time(rec_time(rec)); print_char(10);
                break;
            }
            rec = rec + 384;
        }
        return(0);
    }

    who:count = 0;
    rec = 0;
    while (rec + 384 <= n) {
        type = rec_type(rec);
        if (type == 7) {
            if (who:count < 2048) {
                copy_field(who:nbuf*adr + who:count * 32, who:ubuf*adr + rec + 44, 32);
                who:count = who:count + 1;
            }
        }
        rec = rec + 384;
    }

    if (opt_q == 1) {
        i = 0;
        while (i < who:count) {
            if (i > 0) { print_char(32); }
            print_string(who:nbuf*adr + i * 32);
            i = i + 1;
        }
        print_char(10);
        print_string("# users=");
        print_number(who:count);
        print_char(10);
        return(0);
    }

    if (opt_h == 1) { header(); }
    rec = 0;
    while (rec + 384 <= n) {
        if (rec_type(rec) == 7) { print_user_line(rec); }
        rec = rec + 384;
    }
    return(0);
}
