sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import "bre"

sect.ewil_cs
    u8* data = null;
    u64 dcap = 0;
    u64 len = 0;
    u64* starts = null;
    u64 scap = 0;
    u64 nlines = 0;
    u8 prefix[256];
    u64 plen = 0;
    u64 digits = 2;
    u64 quiet = 0;
    u64 keep = 0;
    u64 piece = 0;
    u64 cur = 0;
    u64 rc = 0;
    u8 name[512];
    u8 re[1024];
    u64 rlen = 0;
EOS

fn read_file(u8* path) -> u64 {
    u8 buf[32768];
    u64 fd = sys_open(path, O_RDONLY, 0);
    if (syscall_error(fd) == 1) { eprint("csplit: cannot open\n"); return(1); }
    ewil_cs:dcap = 65536;
    ewil_cs:data = malloc(65536);
    if (ewil_cs:data == null) { return(1); }
    while (1) {
        i64 n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        if (ewil_cs:len + (u64)n > ewil_cs:dcap) {
            u64 nc = ewil_cs:dcap * 2;
            u8* nd = malloc(nc);
            if (nd == null) { sys_close(fd); return(1); }
            u64 k = 0;
            while (k < ewil_cs:len) { nd[k] = ewil_cs:data[k]; k = k + 1; }
            ewil_cs:data = nd;
            ewil_cs:dcap = nc;
        }
        u64 k = 0;
        while (k < (u64)n) { ewil_cs:data[ewil_cs:len] = buf[k]; ewil_cs:len = ewil_cs:len + 1; k = k + 1; }
    }
    sys_close(fd);
    return(0);
}

fn build_lines() {
    u64 i = 0;
    ewil_cs:scap = 4096;
    ewil_cs:starts = malloc(4096 * 8);
    ewil_cs:nlines = 0;
    if (ewil_cs:len == 0) { return; }
    ewil_cs:starts[0] = 0;
    ewil_cs:nlines = 1;
    while (i < ewil_cs:len) {
        if (ewil_cs:data[i] == 10 && i + 1 < ewil_cs:len) {
            if (ewil_cs:nlines >= ewil_cs:scap) {
                u64 nc = ewil_cs:scap * 2;
                u64* ns = malloc(nc * 8);
                u64 k = 0;
                while (k < ewil_cs:nlines) { ns[k] = ewil_cs:starts[k]; k = k + 1; }
                ewil_cs:starts = ns;
                ewil_cs:scap = nc;
            }
            ewil_cs:starts[ewil_cs:nlines] = i + 1;
            ewil_cs:nlines = ewil_cs:nlines + 1;
        }
        i = i + 1;
    }
}

fn line_end(u64 idx) -> u64 {
    u64 e = 0;
    if (idx + 1 < ewil_cs:nlines) { e = ewil_cs:starts[idx + 1] - 1; }
    else { e = ewil_cs:len; }
    return(e);
}

fn cs_match(u8* line, u64 len, u8* pat, u64 plen) -> u64 {
    u64 st = 0;
    while (st <= len) {
        if (bre_match(line + st, len - st, pat, plen) >= 0) { return(1); }
        st = st + 1;
    }
    return(0);
}

fn make_name() {
    u8 d[32];
    u64 n = 0;
    u64 v = ewil_cs:piece;
    u64 i = 0;
    if (v == 0) { d[0] = 48; n = 1; }
    while (v > 0) { d[n] = (u8)(48 + v % 10); n = n + 1; v = v / 10; }
    while (n < ewil_cs:digits) { d[n] = 48; n = n + 1; }
    i = 0;
    while (i < ewil_cs:plen) { ewil_cs:name[i] = ewil_cs:prefix[i]; i = i + 1; }
    while (n > 0) { n = n - 1; ewil_cs:name[i] = d[n]; i = i + 1; }
    ewil_cs:name[i] = 0;
}

fn write_piece(u64 end) {
    make_name();
    u64 fd = sys_open(ewil_cs:name*adr, O_WRONLY | O_CREAT | O_TRUNC, 438);
    if (syscall_error(fd) == 1) {
        eprint("csplit: cannot create ");
        eprint(ewil_cs:name*adr);
        eprint("\n");
        ewil_cs:rc = 1;
        return;
    }
    u64 n = end - ewil_cs:cur;
    if (n > 0) { write_all(fd, ewil_cs:data + ewil_cs:cur, n); }
    sys_close(fd);
    if (ewil_cs:quiet == 0) { print_number(n); print_char(10); }
    ewil_cs:cur = end;
    ewil_cs:piece = ewil_cs:piece + 1;
}

fn split_at(u64 off) {
    if (off < ewil_cs:cur) { off = ewil_cs:cur; }
    if (off > ewil_cs:len) { off = ewil_cs:len; }
    write_piece(off);
}

// Returns 1 when the pattern was applied, 0 on error.
fn apply_pattern(u8* a) -> u64 {
    u64 i = 0;
    u64 off = 0;
    u64 neg = 0;
    if (a[0] >= 48 && a[0] <= 57) {
        u64 ln = 0;
        while (a[i] >= 48 && a[i] <= 57) { ln = ln * 10 + (u64)(a[i] - 48); i = i + 1; }
        if (ln == 0 || ln > ewil_cs:nlines + 1) {
            eprint("csplit: line number out of range\n");
            return(0);
        }
        if (ln == ewil_cs:nlines + 1) { split_at(ewil_cs:len); }
        else { split_at(ewil_cs:starts[ln - 1]); }
        return(1);
    }
    // /regexp/[+N|-N]
    i = 1;
    ewil_cs:rlen = 0;
    while (a[i] != 0 && a[i] != 47 && ewil_cs:rlen < 1023) {
        ewil_cs:re[ewil_cs:rlen] = a[i];
        ewil_cs:rlen = ewil_cs:rlen + 1;
        i = i + 1;
    }
    if (a[i] == 47) { i = i + 1; }
    if (a[i] == 43) { neg = 0; i = i + 1; }
    else if (a[i] == 45) { neg = 1; i = i + 1; }
    while (a[i] >= 48 && a[i] <= 57) { off = off * 10 + (u64)(a[i] - 48); i = i + 1; }

    u64 li = 0;
    while (li < ewil_cs:nlines && ewil_cs:starts[li] < ewil_cs:cur) { li = li + 1; }
    u64 found = ewil_cs:nlines;
    while (li < ewil_cs:nlines) {
        u64 st = ewil_cs:starts[li];
        u64 en = line_end(li);
        if (cs_match(ewil_cs:data + st, en - st, ewil_cs:re*adr, ewil_cs:rlen) == 1) { found = li; break; }
        li = li + 1;
    }
    if (found >= ewil_cs:nlines) {
        eprint("csplit: match not found\n");
        return(0);
    }
    u64 target = found;
    if (neg == 1) {
        if (off > target) { target = 0; } else { target = target - off; }
    } else {
        target = target + off;
    }
    if (target >= ewil_cs:nlines) { split_at(ewil_cs:len); }
    else { split_at(ewil_cs:starts[target]); }
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(4194304);
    u64 i = 1;
    u64 first = argc;
    u64 last_pi = 0;
    u64 have_last = 0;
    u64 count = 0;
    u64 done = 0;
    u8* a = null;
    ewil_cs:prefix[0] = 120;
    ewil_cs:prefix[1] = 120;
    ewil_cs:prefix[2] = 0;
    ewil_cs:plen = 2;
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-f") == 0 && i + 1 < argc) {
            u8* p = get_arg(argv, i + 1);
            u64 k = 0;
            while (p[k] != 0 && k < 250) { ewil_cs:prefix[k] = p[k]; k = k + 1; }
            ewil_cs:prefix[k] = 0;
            ewil_cs:plen = k;
            i = i + 2;
            continue;
        }
        if (strcmp(a, "-n") == 0 && i + 1 < argc) { ewil_cs:digits = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "-s") == 0 || strcmp(a, "--quiet") == 0 || strcmp(a, "--silent") == 0) { ewil_cs:quiet = 1; i = i + 1; continue; }
        if (strcmp(a, "-k") == 0 || strcmp(a, "--keep-files") == 0) { ewil_cs:keep = 1; i = i + 1; continue; }
        if (strcmp(a, "-z") == 0 || strcmp(a, "--elide-empty-files") == 0) { i = i + 1; continue; }
        first = i;
        break;
    }
    if (first >= argc) { eprint("csplit: missing operand\n"); return(1); }
    if (read_file(get_arg(argv, first)) != 0) { return(1); }
    build_lines();
    i = first + 1;
    while (i < argc) {
        a = get_arg(argv, i);
        if (a[0] == 123) {
            count = 0;
            u64 k = 1;
            u64 star = 0;
            while (a[k] >= 48 && a[k] <= 57) { count = count * 10 + (u64)(a[k] - 48); k = k + 1; }
            if (a[k] == 42) { star = 1; }
            if (have_last == 0) { eprint("csplit: '{' without previous pattern\n"); ewil_cs:rc = 1; break; }
            if (star == 1) {
                while (apply_pattern(get_arg(argv, last_pi)) == 1) { }
            } else {
                u64 rep = 0;
                while (rep < count && done == 0) {
                    if (apply_pattern(get_arg(argv, last_pi)) == 0) { done = 1; }
                    rep = rep + 1;
                }
            }
            if (done == 1) { break; }
        } else {
            last_pi = i;
            have_last = 1;
            if (apply_pattern(a) == 0) { done = 1; break; }
        }
        i = i + 1;
    }
    if (done == 0) { write_piece(ewil_cs:len); }
    out_flush();
    return(ewil_cs:rc);
}
