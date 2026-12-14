sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn print_perm(u64 octal) {
    // print as octal
    u8 buf[16];
    utoa_oct(octal & 4095, buf*adr, 4);
    print_string(buf*adr);
}

fn oct_perm(u64 mode, u8* buf) {
    u64 v = mode & 4095;
    u8 tmp[16];
    u64 t = 0;
    u64 n = 0;
    if (v == 0) { buf[0] = 48; n = 1; }
    while (v > 0) { tmp[t] = (u8)(48 + v % 8); t = t + 1; v = v / 8; }
    while (t > 0) { t = t - 1; buf[n] = tmp[t]; n = n + 1; }
    buf[n] = 0;
}

fn print_hex(u64 v) {
    u8 d[16];
    u64 n = 0;
    if (v == 0) { print_char(48); return; }
    while (v > 0) {
        u64 r = v & 15;
        if (r < 10) { d[n] = (u8)(48 + r); } else { d[n] = (u8)(97 + r - 10); }
        n = n + 1;
        v = v >> 4;
    }
    while (n > 0) { n = n - 1; print_char(d[n]); }
}

fn print_type(u64 mode) {
    u64 t = mode & 61440;
    if (t == 32768) { print_string("regular file"); }
    else if (t == 16384) { print_string("directory"); }
    else if (t == 40960) { print_string("symbolic link"); }
    else if (t == 8192) { print_string("character special file"); }
    else if (t == 24576) { print_string("block special file"); }
    else if (t == 4096) { print_string("fifo"); }
    else if (t == 49152) { print_string("socket"); }
    else { print_string("weird file"); }
}

fn pad2(u64 v) {
    if (v < 10) { print_char(48); }
    print_number(v);
}

fn print_utc(i64 ts) {
    u64 t = (u64)ts;
    u64 secs = t % 86400;
    u64 days = t / 86400;
    u64 h = secs / 3600;
    u64 m = (secs % 3600) / 60;
    u64 s = secs % 60;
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
    pad2(h); print_char(58); pad2(m); print_char(58); pad2(s);
    print_string(".000000000 +0000");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 rc = 0;
    u64 deref = 0;
    u64 fi = 0;
    u8 sc = 0;
    u8* fmt = null;
    Stat st;
    u8 mbuf[11];
    u8 pbuf[16];

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-L") == 0 || strcmp(a, "--dereference") == 0) { deref = 1; i = i + 1; continue; }
        if (strcmp(a, "-c") == 0 || strcmp(a, "--format") == 0) {
            if (i + 1 >= argc) { eprint("stat: option requires an argument -- 'c'\n"); return(1); }
            fmt = get_arg(argv, i + 1);
            i = i + 2;
            continue;
        }
        if (strcmp(a, "-t") == 0 || strcmp(a, "--terse") == 0) { i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; continue; }

        u64 r = 0;
        if (deref == 1) { r = path_stat(a, st*adr); }
        else { r = path_lstat(a, st*adr); }
        if (r != 0) {
            eprint("stat: cannot stat '"); eprint(a); eprint("': "); eprint(strerror(r)); eprint("\n");
            rc = 1; i = i + 1; continue;
        }

        if (fmt != null) {
            fi = 0;
            while (fmt[fi] != 0) {
                if (fmt[fi] != 37) { print_char(fmt[fi]); fi = fi + 1; continue; }
                fi = fi + 1;
                sc = fmt[fi];
                if (sc == 0) { print_char(37); break; }
                if (sc == 'n') { print_string(a); }
                else if (sc == 'N') { print_char(39); print_string(a); print_char(39); }
                else if (sc == 's') { print_number(st.size); }
                else if (sc == 'b') { print_number(st.blocks); }
                else if (sc == 'B') { print_number(512); }
                else if (sc == 'o') { print_number(st.blksize); }
                else if (sc == 'f') { print_hex(st.mode); }
                else if (sc == 'F') { print_type(st.mode); }
                else if (sc == 'a') { oct_perm(st.mode, pbuf*adr); print_string(pbuf*adr); }
                else if (sc == 'A') { strmode(st.mode, mbuf*adr); print_string(mbuf*adr); }
                else if (sc == 'u') { print_number(st.uid); }
                else if (sc == 'g') { print_number(st.gid); }
                else if (sc == 'U') { print_number(st.uid); }
                else if (sc == 'G') { print_number(st.gid); }
                else if (sc == 'h') { print_number(st.nlink); }
                else if (sc == 'i') { print_number(st.ino); }
                else if (sc == 'd') { print_number(st.dev); }
                else if (sc == 't') { print_hex((st.dev >> 8) & 4095); }
                else if (sc == 'T') { print_hex((st.dev & 255) | ((st.dev >> 12) & 268435200)); }
                else if (sc == 'X') { print_number(st.atime_sec); }
                else if (sc == 'Y') { print_number(st.mtime_sec); }
                else if (sc == 'Z') { print_number(st.ctime_sec); }
                else if (sc == 'x') { print_utc((i64)st.atime_sec); }
                else if (sc == 'y') { print_utc((i64)st.mtime_sec); }
                else if (sc == 'z') { print_utc((i64)st.ctime_sec); }
                else if (sc == '%') { print_char(37); }
                else { print_char(37); print_char(sc); }
                fi = fi + 1;
            }
            print_char(10);
            i = i + 1;
            continue;
        }

        strmode(st.mode, mbuf*adr);
        print_string("  File: "); print_string(a); print_char(10);
        print_string("  Size: "); print_number(st.size);
        print_string("\tBlocks: "); print_number(st.blocks);
        print_string("\tIO Block: "); print_number(st.blksize);
        print_char(10);
        print_string("Device: "); print_number(st.dev);
        print_string("\tInode: "); print_number(st.ino);
        print_string("\tLinks: "); print_number(st.nlink);
        print_char(10);
        print_string("Access: ("); print_perm(st.mode); print_char(47); print_string(mbuf*adr);
        print_string(")\tUid: "); print_number(st.uid);
        print_string("\tGid: "); print_number(st.gid);
        print_char(10);
        print_string("Access: "); print_number(st.atime_sec); print_char(10);
        print_string("Modify: "); print_number(st.mtime_sec); print_char(10);
        print_string("Change: "); print_number(st.ctime_sec); print_char(10);
        i = i + 1;
    }
    return(rc);
}
