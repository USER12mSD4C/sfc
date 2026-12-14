sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_pr
    u8* data = null;
    u64 dcap = 0;
    u64 dlen = 0;
    u64* offs = null;
    u64 ocap = 0;
    u64 nlines = 0;
EOS

fn load_all(u64 fd) -> u64 {
    u8 buf[32768];
    u64 i = 0;
    i64 n = 0;
    ewil_pr:dcap = 65536;
    ewil_pr:data = malloc(65536);
    ewil_pr:ocap = 4096;
    ewil_pr:offs = malloc(4096 * 8);
    if (ewil_pr:data == null || ewil_pr:offs == null) { return(1); }
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        if (ewil_pr:dlen + (u64)n > ewil_pr:dcap) {
            u64 nc = ewil_pr:dcap * 2;
            u8* nd = malloc(nc);
            if (nd == null) { return(1); }
            u64 k = 0;
            while (k < ewil_pr:dlen) { nd[k] = ewil_pr:data[k]; k = k + 1; }
            ewil_pr:data = nd;
            ewil_pr:dcap = nc;
        }
        i = 0;
        while (i < (u64)n) { ewil_pr:data[ewil_pr:dlen] = buf[i]; ewil_pr:dlen = ewil_pr:dlen + 1; i = i + 1; }
    }
    // line starts
    ewil_pr:nlines = 0;
    if (ewil_pr:dlen == 0) { return(0); }
    ewil_pr:offs[0] = 0;
    ewil_pr:nlines = 1;
    i = 0;
    while (i < ewil_pr:dlen) {
        if (ewil_pr:data[i] == 10 && i + 1 < ewil_pr:dlen) {
            if (ewil_pr:nlines >= ewil_pr:ocap) {
                u64 nc = ewil_pr:ocap * 2;
                u64* no = malloc(nc * 8);
                if (no == null) { return(1); }
                u64 k = 0;
                while (k < ewil_pr:nlines) { no[k] = ewil_pr:offs[k]; k = k + 1; }
                ewil_pr:offs = no;
                ewil_pr:ocap = nc;
            }
            ewil_pr:offs[ewil_pr:nlines] = i + 1;
            ewil_pr:nlines = ewil_pr:nlines + 1;
        }
        i = i + 1;
    }
    return(0);
}

fn line_len(u64 idx) -> u64 {
    u64 st = ewil_pr:offs[idx];
    u64 i = st;
    while (i < ewil_pr:dlen && ewil_pr:data[i] != 10) { i = i + 1; }
    return(i - st);
}

fn print_line(u64 idx) {
    out_write(ewil_pr:data + ewil_pr:offs[idx], line_len(idx));
}

fn pad_to(u64 pos, u64 target) -> u64 {
    while ((pos / 8 + 1) * 8 <= target) {
        out_char(9);
        pos = (pos / 8 + 1) * 8;
    }
    while (pos < target) { out_char(32); pos = pos + 1; }
    return(pos);
}

fn pad2(u64 v) {
    if (v < 10) { out_char(48); }
    out_num(v);
}

fn print_header(u64 page_no, u64 width) {
    u64 ts[2];
    u64 t = 0;
    u64 secs = 0;
    u64 days = 0;
    u64 h = 0;
    u64 mi = 0;
    u64 z = 0;
    u64 era = 0;
    u64 doe = 0;
    u64 yoe = 0;
    u64 y = 0;
    u64 doy = 0;
    u64 mp = 0;
    u64 d = 0;
    u64 mo = 0;
    u64 total = 0;
    u64 nn = 0;
    u64 digits = 1;
    ts[0] = 0;
    ts[1] = 0;
    sys_clock_gettime(0, ts*adr);
    t = mem_load_u64(ts*adr);
    secs = t % 86400;
    days = t / 86400;
    h = secs / 3600;
    mi = (secs % 3600) / 60;
    z = days + 719468;
    era = z / 146097;
    doe = z - era * 146097;
    yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    y = yoe + era * 400;
    doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    mp = (5 * doy + 2) / 153;
    d = doy - (153 * mp + 2) / 5 + 1;
    mo = mp + 3;
    if (mp >= 10) { mo = mp - 9; y = y + 1; }
    out_num(y);
    out_char(45);
    pad2(mo);
    out_char(45);
    pad2(d);
    out_char(32);
    pad2(h);
    out_char(58);
    pad2(mi);
    nn = page_no;
    while (nn >= 10) { nn = nn / 10; digits = digits + 1; }
    total = 16 + 5 + digits;
    while (total < width) { out_char(32); total = total + 1; }
    out_str("Page ");
    out_num(page_no);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(4194304);
    u64 omit = 0;
    u64 page = 66;
    u64 width = 72;
    u64 cols = 1;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u64 p = 0;
    u64 capacity = 0;
    u64 n = 0;
    u64 base = 0;
    u64 extra = 0;
    u64 row = 0;
    u64 maxrow = 0;
    u64 c = 0;
    u64 pos = 0;
    u64 fw = 0;
    u64 start = 0;
    u64 clen = 0;
    u64 idx = 0;
    u64 page_no = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-t") == 0 || strcmp(a, "--omit-header") == 0) { omit = 1; i = i + 1; continue; }
        if ((strcmp(a, "-l") == 0) && i + 1 < argc) { page = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if ((strcmp(a, "-w") == 0) && i + 1 < argc) { width = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] >= 48 && a[1] <= 57) { cols = atoi(a + 1); i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { eprint("pr: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (page == 0) { page = 1; }
    if (cols == 0) { cols = 1; }
    if (width == 0) { width = 1; }
    if (first >= argc) { rc = load_all(0); }
    else { u64 fd = sys_open(get_arg(argv, first), O_RDONLY, 0); rc = load_all(fd); sys_close(fd); }
    if (rc != 0) { return(rc); }

    u64 body = page;
    if (omit == 0) {
        if (page <= 10) { omit = 1; }
        else { body = page - 10; }
    }
    capacity = cols * body;
    fw = (width + cols / 2) / cols;
    if (fw == 0) { fw = 1; }
    while (p < ewil_pr:nlines) {
        if (omit == 0) {
            out_char(10);
            out_char(10);
            print_header(page_no, width);
            out_char(10);
            out_char(10);
            out_char(10);
        }
        n = ewil_pr:nlines - p;
        if (n > capacity) { n = capacity; }
        base = n / cols;
        extra = n % cols;
        maxrow = base;
        if (extra > 0) { maxrow = base + 1; }
        // GNU pads the final page's body to the full page height.
        if (omit == 0) { maxrow = body; }
        row = 0;
        while (row < maxrow) {
            u64 lastc = 0;
            c = 0;
            while (c < cols) {
                clen = base;
                if (c < extra) { clen = clen + 1; }
                if (row < clen) { lastc = c; }
                c = c + 1;
            }
            c = 0;
            start = p;
            pos = 0;
            while (c < cols) {
                clen = base;
                if (c < extra) { clen = clen + 1; }
                idx = start + row;
                if (row < clen) {
                    print_line(idx);
                    pos = pos + line_len(idx);
                }
                start = start + clen;
                if (c < lastc) { pos = pad_to(pos, (c + 1) * fw); }
                c = c + 1;
            }
            out_char(10);
            row = row + 1;
        }
        if (omit == 0) {
            u64 kk = 0;
            while (kk < 5) { out_char(10); kk = kk + 1; }
            page_no = page_no + 1;
        }
        p = p + n;
    }
    out_flush();
    return(0);
}
