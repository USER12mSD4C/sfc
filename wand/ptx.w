sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_ptx
    u8* data = null;
    u64 dcap = 0;
    u64 dlen = 0;
    u64 line_st[8192];
    u64 line_en[8192];
    u64 nlines = 0;
    u64 wst[65536];
    u64 wen[65536];
    u64 wln[65536];
    u64 nwords = 0;
    u64 order[65536];
EOS

fn load_data(u64 fd) -> u64 {
    u8 buf[32768];
    u64 k = 0;
    i64 n = 0;
    ewil_ptx:dcap = 65536;
    ewil_ptx:data = malloc(65536);
    if (ewil_ptx:data == null) { return(1); }
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        if (ewil_ptx:dlen + (u64)n > ewil_ptx:dcap) {
            u64 nc = ewil_ptx:dcap * 2;
            u8* nd = malloc(nc);
            if (nd == null) { return(1); }
            k = 0;
            while (k < ewil_ptx:dlen) { nd[k] = ewil_ptx:data[k]; k = k + 1; }
            ewil_ptx:data = nd;
            ewil_ptx:dcap = nc;
        }
        k = 0;
        while (k < (u64)n) { ewil_ptx:data[ewil_ptx:dlen] = buf[k]; ewil_ptx:dlen = ewil_ptx:dlen + 1; k = k + 1; }
    }
    return(0);
}

fn build_index() {
    u64 i = 0;
    u64 st = 0;
    u64 w = 0;
    // ptx treats the whole input as one continuous text: newlines are just
    // word separators.
    ewil_ptx:nlines = 1;
    ewil_ptx:line_st[0] = 0;
    ewil_ptx:line_en[0] = ewil_ptx:dlen;
    ewil_ptx:nwords = 0;
    i = 0;
    while (i < ewil_ptx:dlen) {
        while (i < ewil_ptx:dlen && (ewil_ptx:data[i] == 32 || ewil_ptx:data[i] == 9
               || ewil_ptx:data[i] == 10 || ewil_ptx:data[i] == 13)) { i = i + 1; }
        if (i >= ewil_ptx:dlen) { break; }
        u64 ws = i;
        while (i < ewil_ptx:dlen && ewil_ptx:data[i] != 32 && ewil_ptx:data[i] != 9
               && ewil_ptx:data[i] != 10 && ewil_ptx:data[i] != 13) { i = i + 1; }
        if (ewil_ptx:nwords < 65536) {
            ewil_ptx:wst[ewil_ptx:nwords] = ws;
            ewil_ptx:wen[ewil_ptx:nwords] = i;
            ewil_ptx:wln[ewil_ptx:nwords] = 0;
            ewil_ptx:nwords = ewil_ptx:nwords + 1;
        }
    }
    w = 0;
    while (w < ewil_ptx:nwords) { ewil_ptx:order[w] = w; w = w + 1; }
}

fn key_cmp(u64 a, u64 b) -> i64 {
    u64 ia = ewil_ptx:wst[a];
    u64 ib = ewil_ptx:wst[b];
    while (ia < ewil_ptx:wen[a] && ib < ewil_ptx:wen[b]) {
        if (ewil_ptx:data[ia] != ewil_ptx:data[ib]) {
            if (ewil_ptx:data[ia] < ewil_ptx:data[ib]) { return(-1); }
            return(1);
        }
        ia = ia + 1;
        ib = ib + 1;
    }
    u64 la = ewil_ptx:wen[a] - ewil_ptx:wst[a];
    u64 lb = ewil_ptx:wen[b] - ewil_ptx:wst[b];
    if (la < lb) { return(-1); }
    if (la > lb) { return(1); }
    return(0);
}

fn sort_entries() {
    u64 i = 1;
    while (i < ewil_ptx:nwords) {
        u64 v = ewil_ptx:order[i];
        u64 j = i;
        while (j > 0 && key_cmp(v, ewil_ptx:order[j - 1]) < 0) {
            ewil_ptx:order[j] = ewil_ptx:order[j - 1];
            j = j - 1;
        }
        ewil_ptx:order[j] = v;
        i = i + 1;
    }
}

fn is_sp(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 13) { return(1); }
    return(0);
}

fn next_word(u64 pos, u64 lim) -> u64 {
    while (pos < lim && is_sp(ewil_ptx:data[pos]) == 1) { pos = pos + 1; }
    return(pos);
}

fn word_end(u64 pos, u64 lim) -> u64 {
    while (pos < lim && is_sp(ewil_ptx:data[pos]) == 0) { pos = pos + 1; }
    return(pos);
}

fn pw(u64 st, u64 en) {
    u64 k = st;
    while (k < en) { print_char(ewil_ptx:data[k]); k = k + 1; }
}

fn spaces(u64 n) {
    while (n > 0) { print_char(32); n = n - 1; }
}

fn emit_entry(u64 e, u64 width, u64 gap) {
    u64 key_col = width / 2 + gap;
    u64 avail = key_col - gap;
    u64 ls = ewil_ptx:line_st[ewil_ptx:wln[e]];
    u64 le = ewil_ptx:line_en[ewil_ptx:wln[e]];
    u64 ws = ewil_ptx:wst[e];
    u64 we = ewil_ptx:wen[e];
    u64 keylen = we - ws;
    u64 lend = ws;
    u64 lstart = 0;
    u64 nlen0 = 0;
    u64 nlen = 0;
    u64 cnt = 0;
    u64 p = 0;
    u64 we2 = 0;
    u64 wl = 0;
    u64 dropped = 0;
    u64 dlen = 0;
    u64 rst = we;
    u64 rend = le;
    u64 tail = 0;
    u64 printed = 0;
    u64 col = 0;
    u64 at = 0;
    u64 rlim = 0;
    u64 move_tail = 0;
    u64 show_dropped = 0;
    u64 start = 0;
    u64 tcol = 0;
    u64 q = 0;

    // ---- left context: normalized length, then right-justify ----
    while (lend > ls && is_sp(ewil_ptx:data[lend - 1]) == 1) { lend = lend - 1; }
    lstart = next_word(ls, lend);
    p = lstart;
    while (p < lend) {
        we2 = word_end(p, lend);
        if (cnt > 0) { nlen = nlen + 1; }
        nlen = nlen + (we2 - p);
        cnt = cnt + 1;
        p = next_word(we2, lend);
    }
    nlen0 = nlen;
    // Drop leading words while the right-justified text would start at or
    // before the gap column.
    while (cnt > 1 && avail <= nlen + gap) {
        we2 = word_end(lstart, lend);
        nlen = nlen - (we2 - lstart) - 1;
        lstart = next_word(we2, lend);
        cnt = cnt - 1;
        dropped = dropped + 1;
    }
    if (dropped > 0) { dlen = nlen0 - nlen - 1; }

    // ---- right context: print words while the last column is <= width ----
    while (rst < le && is_sp(ewil_ptx:data[rst]) == 1) { rst = rst + 1; }
    while (rend > rst && is_sp(ewil_ptx:data[rend - 1]) == 1) { rend = rend - 1; }
    tail = rst;
    col = key_col + keylen + 1;
    while (tail < rend) {
        we2 = word_end(tail, rend);
        wl = we2 - tail;
        at = col;
        if (printed > 0) { at = col + 1; }
        if (at + wl - 1 > width) { break; }
        col = at + wl;
        tail = next_word(we2, rend);
        printed = printed + 1;
    }

    // An overflowing tail may be relocated into the left field, left
    // justified at the gap column, when the left field is otherwise empty.
    if (tail < rend && printed > 0 && cnt == 0) {
        rlim = 0;
        if (key_col > 2 * gap) { rlim = key_col - 2 * gap - 1; }
        we2 = word_end(tail, rend);
        wl = we2 - tail;
        if (gap + wl - 1 + gap <= rlim) { move_tail = 1; }
    }

    // Show dropped left words at the far right when the right context is
    // empty and they would not collide with the key.
    if (dropped > 0 && tail >= rend && move_tail == 0) {
        if (width + 3 >= dlen && width + 3 - dlen > key_col + keylen) { show_dropped = 1; }
    }

    // ---- print: relocated tail first ----
    if (move_tail == 1) {
        spaces(gap);
        tcol = gap;
        q = tail;
        while (q < rend) {
            we2 = word_end(q, rend);
            wl = we2 - q;
            at = tcol;
            if (at > gap) { at = tcol + 1; }
            if (at + wl - 1 > rlim) { print_char(47); tcol = tcol + 1; break; }
            if (at > tcol) { spaces(1); }
            pw(q, we2);
            tcol = at + wl;
            q = next_word(we2, rend);
        }
        spaces(avail - tcol);
    }

    // ---- left context ----
    if (move_tail == 1) {
        // The relocated tail already padded this field.
    } else if (cnt > 0) {
        if (nlen >= avail) {
            if (avail > 0) {
                print_char(47);
                if (avail > 1 && lend > avail - 1) { pw(lend - (avail - 1), lend); }
            }
        } else {
            start = avail - nlen;
            if (dropped > 0 && show_dropped == 0) {
                if (start > 0) { spaces(start - 1); }
                print_char(47);
            } else {
                spaces(start);
            }
            p = lstart;
            while (p < lend) {
                we2 = word_end(p, lend);
                pw(p, we2);
                p = next_word(we2, lend);
                if (p < lend) { print_char(32); }
            }
        }
    } else {
        spaces(avail);
    }

    // ---- gap + key ----
    spaces(gap);
    pw(ws, we);

    // ---- right context (already-fitted words) ----
    p = rst;
    while (p < tail) {
        we2 = word_end(p, rend);
        print_char(32);
        pw(p, we2);
        p = next_word(we2, rend);
    }
    if (tail < rend && move_tail == 0) { print_char(47); }

    // ---- dropped left context at the far right ----
    if (show_dropped == 1) {
        col = key_col + keylen + 1;
        p = rst;
        at = 0;
        while (p < tail) {
            we2 = word_end(p, rend);
            if (at == 0) { col = col + (we2 - p); } else { col = col + 1 + (we2 - p); }
            at = at + 1;
            p = next_word(we2, rend);
        }
        start = width + 3 - dlen;
        if (start > col) { spaces(start - col); }
        // Re-walk the dropped prefix of the left context.
        p = next_word(ls, lend);
        cnt = 0;
        while (p < lstart) {
            we2 = word_end(p, lend);
            if (cnt > 0) { print_char(32); }
            pw(p, we2);
            cnt = cnt + 1;
            p = next_word(we2, lend);
        }
    }
    print_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(8388608);
    u64 width = 72;
    u64 gap = 3;
    u64 i = 1;
    u64 first = argc;
    u64 fd = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-w") == 0 && i + 1 < argc) { width = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "-g") == 0 && i + 1 < argc) { gap = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { eprint("ptx: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (first < argc && strcmp(get_arg(argv, first), "-") != 0) {
        fd = sys_open(get_arg(argv, first), O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("ptx: cannot open\n"); return(1); }
    }
    if (width == 0 || gap >= width / 2) { eprint("ptx: invalid width or gap\n"); return(1); }
    if (load_data(fd) != 0) { return(1); }
    build_index();
    sort_entries();
    i = 0;
    while (i < ewil_ptx:nwords) { emit_entry(ewil_ptx:order[i], width, gap); i = i + 1; }
    out_flush();
    return(0);
}
