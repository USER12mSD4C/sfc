sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

fn parse_size(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    while (s[i] >= 48 && s[i] <= 57) { v = v * 10 + (u64)(s[i] - 48); i = i + 1; }
    if (s[i] == 0) { return(v); }
    u64 mult = 1;
    if (s[i] == 99) { mult = 1; }
    else if (s[i] == 119) { mult = 2; }
    else if (s[i] == 98) { mult = 512; }
    else if (s[i] == 107 || s[i] == 75) { mult = 1024; }
    else if (s[i] == 77) { mult = 1024 * 1024; }
    else if (s[i] == 71) { mult = 1024 * 1024 * 1024; }
    return(v * mult);
}

// Comma-separated conv= / iflag= token test.
fn list_has(u8* list, u8* name) -> u64 {
    u64 i = 0;
    while (list[i] != 0) {
        while (list[i] == 44) { i = i + 1; }
        u64 st = i;
        while (list[i] != 0 && list[i] != 44) { i = i + 1; }
        u64 n = i - st;
        u64 j = 0;
        u64 ok = 1;
        while (name[j] != 0) {
            if (j >= n || list[st + j] != name[j]) { ok = 0; break; }
            j = j + 1;
        }
        if (ok == 1 && j == n) { return(1); }
    }
    return(0);
}

fn skip_input(u64 fd, u64 bytes) -> u64 {
    u64 r = sys_lseek(fd, bytes, 0);
    if (syscall_error(r) == 0) { return(0); }
    u8 buf[32768];
    u64 left = bytes;
    while (left > 0) {
        u64 want = 32768;
        if (want > left) { want = left; }
        i64 got = sys_read(fd, buf*adr, want);
        if (got <= 0) { break; }
        left = left - (u64)got;
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1048576);
    u8* if_path = null;
    u8* of_path = null;
    u64 ibs = 512;
    u64 obs = 512;
    u64 count = 18446744073709551615;
    u64 skip = 0;
    u64 seek = 0;
    u64 notrunc = 0;
    u64 sync = 0;
    u64 fsync_out = 0;
    u64 quiet = 0;
    u64 i = 1;
    u64 rc = 0;
    u64 in_fd = 0;
    u64 out_fd = 1;
    u64 rin = 0;
    u64 rpart = 0;
    u64 rout = 0;
    u64 wpart = 0;
    u64 total = 0;
    u64 pos = 0;
    u8* rec = null;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        u64 eq = 0;
        while (a[eq] != 0 && a[eq] != 61) { eq = eq + 1; }
        if (a[eq] != 61) { eprint("dd: unrecognized operand\n"); return(1); }
        u8* val = a + eq + 1;
        if (eq == 2 && a[0] == 'i' && a[1] == 'f') { if_path = val; }
        else if (eq == 2 && a[0] == 'o' && a[1] == 'f') { of_path = val; }
        else if (eq == 2 && a[0] == 'b' && a[1] == 's') { ibs = parse_size(val); obs = ibs; }
        else if (eq == 3 && a[0] == 'i' && a[1] == 'b' && a[2] == 's') { ibs = parse_size(val); }
        else if (eq == 3 && a[0] == 'o' && a[1] == 'b' && a[2] == 's') { obs = parse_size(val); }
        else if (eq == 5 && a[0] == 'c' && a[1] == 'o' && a[2] == 'u' && a[3] == 'n' && a[4] == 't') { count = parse_size(val); }
        else if (eq == 4 && a[0] == 's' && a[1] == 'k' && a[2] == 'i' && a[3] == 'p') { skip = parse_size(val); }
        else if (eq == 4 && a[0] == 's' && a[1] == 'e' && a[2] == 'e' && a[3] == 'k') { seek = parse_size(val); }
        else if (eq == 4 && a[0] == 'c' && a[1] == 'o' && a[2] == 'n' && a[3] == 'v') {
            if (list_has(val, "notrunc") == 1) { notrunc = 1; }
            if (list_has(val, "sync") == 1) { sync = 1; }
            if (list_has(val, "fsync") == 1) { fsync_out = 1; }
        }
        else if (eq == 6 && a[0] == 's' && a[1] == 't' && a[2] == 'a' && a[3] == 't' && a[4] == 'u' && a[5] == 's') {
            if (strcmp(val, "none") == 0) { quiet = 1; }
        }
        else { eprint("dd: unrecognized operand\n"); return(1); }
        i = i + 1;
    }
    if (ibs == 0) { ibs = 1; }
    if (obs == 0) { obs = 1; }

    if (if_path != null) {
        in_fd = sys_open(if_path, O_RDONLY, 0);
        if (syscall_error(in_fd) == 1) {
            eprint("dd: failed to open input\n");
            return(1);
        }
    }
    if (of_path != null) {
        u64 flags = O_WRONLY | O_CREAT;
        if (notrunc == 0 && seek == 0) { flags = flags | O_TRUNC; }
        out_fd = sys_open(of_path, flags, 438);
        if (syscall_error(out_fd) == 1) {
            eprint("dd: failed to open output\n");
            return(1);
        }
    }
    if (skip > 0) { skip_input(in_fd, skip * ibs); }
    if (seek > 0) {
        pos = seek * obs;
        sys_lseek(out_fd, pos, 0);
    } else {
        pos = 0;
    }

    rec = malloc(ibs);
    if (rec == null) { eprint("dd: out of memory\n"); return(1); }
    while (count > 0) {
        i64 got = sys_read(in_fd, rec, ibs);
        if (got < 0) { rc = 1; break; }
        if (got == 0) { break; }
        count = count - 1;
        u64 n = (u64)got;
        if (n == ibs) { rin = rin + 1; } else { rpart = rpart + 1; }
        if (sync == 1 && n < ibs) {
            u64 k = n;
            while (k < ibs) { rec[k] = 0; k = k + 1; }
            n = ibs;
        }
        u64 done = 0;
        while (done < n) {
            u64 want = obs;
            if (want > n - done) { want = n - done; }
            u64 w = write_all(out_fd, rec + done, want);
            if (w != 0) { rc = 1; break; }
            if (want == obs) { rout = rout + 1; } else { wpart = wpart + 1; }
            done = done + want;
            pos = pos + want;
            total = total + want;
        }
        if (rc != 0) { break; }
    }
    if (rc == 0 && seek > 0 && notrunc == 0) { sys_ftruncate(out_fd, pos); }
    if (fsync_out == 1) { sys_fsync(out_fd); }
    if (quiet == 0) {
        eprint_number(rin);
        eprint("+");
        eprint_number(rpart);
        eprint(" records in\n");
        eprint_number(rout);
        eprint("+");
        eprint_number(wpart);
        eprint(" records out\n");
        eprint_number(total);
        eprint(" bytes copied\n");
    }
    out_flush();
    return(rc);
}
