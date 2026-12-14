sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

// Read the next line and diagnose unsorted input like GNU comm: remember the
// previous line per file, and report the file number in bad[0] on disorder.
fn next_chk(FileReader* r, u8* line, u8* last, u64* have, i64* g, u64* bad, u64 fnum) {
    g[0] = file_reader_next_line(r, line, 65536);
    if (g[0] >= 0) {
        if (have[0] == 1 && strcmp(line, last) < 0) { bad[0] = fnum; }
        memcpy(last, line, strlen(line) + 1);
        have[0] = 1;
    }
}

// Prefix for a line from column k (1 = file1-only, 2 = file2-only, 3 = common):
// one delimiter per unsuppressed column before k.
fn prefix(u64 k, u64 sup1, u64 sup2, u8* delim) {
    if (k >= 2 && sup1 == 0) { out_str(delim); }
    if (k >= 3 && sup2 == 0) { out_str(delim); }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 sup1 = 0;
    u64 sup2 = 0;
    u64 sup3 = 0;
    u64 i = 1;
    u64 j = 0;
    u64 rc = 0;
    i64 c = 0;
    u64 fd1 = 0;
    u64 fd2 = 0;
    u64 h1 = 0;
    u64 h2 = 0;
    u64 bad = 0;
    i64 g1 = 0;
    i64 g2 = 0;
    u8* delim = "\t";
    FileReader r1;
    FileReader r2;
    u8 l1[65536];
    u8 l2[65536];
    u8 last1[65536];
    u8 last2[65536];

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (a[0] == 45 && a[1] == 45) {
            if (strcmp(a, "--") == 0) { i = i + 1; break; }
            if (strcmp(a, "--output-delimiter") == 0 && i + 1 < argc) { delim = get_arg(argv, i + 1); i = i + 2; continue; }
            if (a[2] == 'o' && a[3] == 'u') {
                u64 k = 0;
                while (a[k] != 0 && a[k] != 61) { k = k + 1; }
                if (a[k] == 61) { delim = a + k + 1; }
            }
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) {
            j = 1;
            while (a[j] != 0) {
                if (a[j] == '1') { sup1 = 1; }
                else if (a[j] == '2') { sup2 = 1; }
                else if (a[j] == '3') { sup3 = 1; }
                j = j + 1;
            }
            i = i + 1;
            continue;
        }
        break;
    }
    if (i + 1 >= argc) { eprint("comm: missing operand\n"); return(1); }
    fd1 = sys_open(get_arg(argv, i), O_RDONLY, 0);
    fd2 = sys_open(get_arg(argv, i + 1), O_RDONLY, 0);
    if (syscall_error(fd1) == 1 || syscall_error(fd2) == 1) {
        eprint("comm: cannot open\n");
        return(1);
    }
    file_reader_init(r1*adr, fd1);
    file_reader_init(r2*adr, fd2);

    next_chk(r1*adr, l1*adr, last1*adr, h1*adr, g1*adr, bad*adr, 1);
    next_chk(r2*adr, l2*adr, last2*adr, h2*adr, g2*adr, bad*adr, 2);
    while ((g1 >= 0 || g2 >= 0) && bad == 0) {
        if (g1 >= 0 && g2 >= 0) {
            c = strcmp(l1*adr, l2*adr);
            if (c == 0) {
                if (sup3 == 0) { prefix(3, sup1, sup2, delim); out_write(l1*adr, (u64)g1); out_char(10); }
                next_chk(r1*adr, l1*adr, last1*adr, h1*adr, g1*adr, bad*adr, 1);
                next_chk(r2*adr, l2*adr, last2*adr, h2*adr, g2*adr, bad*adr, 2);
            } else if (c < 0) {
                if (sup1 == 0) { prefix(1, sup1, sup2, delim); out_write(l1*adr, (u64)g1); out_char(10); }
                next_chk(r1*adr, l1*adr, last1*adr, h1*adr, g1*adr, bad*adr, 1);
            } else {
                if (sup2 == 0) { prefix(2, sup1, sup2, delim); out_write(l2*adr, (u64)g2); out_char(10); }
                next_chk(r2*adr, l2*adr, last2*adr, h2*adr, g2*adr, bad*adr, 2);
            }
        } else if (g1 >= 0) {
            if (sup1 == 0) { prefix(1, sup1, sup2, delim); out_write(l1*adr, (u64)g1); out_char(10); }
            next_chk(r1*adr, l1*adr, last1*adr, h1*adr, g1*adr, bad*adr, 1);
        } else {
            if (sup2 == 0) { prefix(2, sup1, sup2, delim); out_write(l2*adr, (u64)g2); out_char(10); }
            next_chk(r2*adr, l2*adr, last2*adr, h2*adr, g2*adr, bad*adr, 2);
        }
    }
    if (bad != 0) {
        eprint("comm: file ");
        eprint_number(bad);
        eprint(" is not in sorted order\n");
        rc = 1;
    }
    sys_close(fd1);
    sys_close(fd2);
    out_flush();
    return(rc);
}
