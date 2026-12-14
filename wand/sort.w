sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn line_cmp(u8* a, u8* b, u64 numeric) -> i64 {
    if (numeric == 1) {
        i64 av = 0; i64 bv = 0;
        strtoi64(a, av*adr);
        strtoi64(b, bv*adr);
        if (av < bv) { return(-1); }
        if (av > bv) { return(1); }
        return(0);
    }
    return(strcmp(a, b));
}

fn sort_lines(u64* arr, u64 n, u64 numeric, u64 rev) {
    u64* aux = malloc(n * 8 + 8);
    u64 width = 1;
    u64 lo = 0;
    u64 mid = 0;
    u64 hi = 0;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 cp = 0;
    if (aux == null) { return; }
    while (width < n) {
        lo = 0;
        while (lo < n) {
            mid = lo + width;
            if (mid > n) { mid = n; }
            hi = lo + width * 2;
            if (hi > n) { hi = n; }
            i = lo;
            j = mid;
            k = lo;
            while (i < mid && j < hi) {
                i64 c = line_cmp((u8*)arr[i], (u8*)arr[j], numeric);
                u64 take_left = 0;
                if (rev == 0 && c <= 0) { take_left = 1; }
                if (rev == 1 && c >= 0) { take_left = 1; }
                if (take_left == 1) {
                    aux[k] = arr[i];
                    i = i + 1;
                } else {
                    aux[k] = arr[j];
                    j = j + 1;
                }
                k = k + 1;
            }
            while (i < mid) {
                aux[k] = arr[i];
                i = i + 1;
                k = k + 1;
            }
            while (j < hi) {
                aux[k] = arr[j];
                j = j + 1;
                k = k + 1;
            }
            lo = lo + width * 2;
        }
        cp = 0;
        while (cp < n) {
            arr[cp] = aux[cp];
            cp = cp + 1;
        }
        width = width * 2;
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 numeric = 0;
    u64 rev = 0;
    u64 unique = 0;
    u64 i = 1;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-n") == 0) { numeric = 1; i = i + 1; continue; }
        if (strcmp(a, "-r") == 0) { rev = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0) { unique = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; continue; }
        first = i; break;
    }

    u64 cap = 4096;
    u64 n = 0;
    u64* arr = malloc(cap * 8);

    u64 nf = 0;
    if (first >= argc) { nf = 1; } else { nf = argc - first; }
    u64 fi = 0;
    while (fi < nf) {
        u64 fd = 0;
        if (first >= argc) { fd = 0; }
        else {
            u8* path = get_arg(argv, first + fi);
            if (strcmp(path, "-") == 0) { fd = 0; }
            else {
                fd = sys_open(path, O_RDONLY, 0);
                if (syscall_error(fd) == 1) { eprint("sort: cannot open\n"); return(1); }
            }
        }
        FileReader r; file_reader_init(r*adr, fd);
        u8 line[65536];
        while (1) {
            i64 got = file_reader_next_line(r*adr, line*adr, 65536);
            if (got < 0) { break; }
            u64 len = (u64)got;
            u8* cp = malloc(len + 1);
            memcpy(cp, line*adr, len); cp[len] = 0;
            if (n >= cap) {
                u64 ncap = cap * 2;
                u64* na = malloc(ncap * 8);
                memcpy(na, arr, cap * 8);
                arr = na; cap = ncap;
            }
            arr[n] = (u64)cp;
            n = n + 1;
        }
        if (fd != 0) { sys_close(fd); }
        fi = fi + 1;
    }

    sort_lines(arr, n, numeric, rev);

    u64 j = 0;
    u8* prev = null;
    while (j < n) {
        u8* cur = (u8*)arr[j];
        if (unique == 1 && prev != null && strcmp(cur, prev) == 0) { j = j + 1; continue; }
        out_str(cur); out_char(10);
        prev = cur;
        j = j + 1;
    }
    out_flush();
    return(0);
}
