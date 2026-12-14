sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

sect.tsort
    u8* buf = null;
    u64 blen = 0;
    u64 bcap = 0;
    u64* toks = null;
    u64 ntoks = 0;
    u64 tcap = 0;
    u64* items = null;
    u64 nitems = 0;
    u64* pred = null;
    u64* succ_head = null;
    u64* succ_to = null;
    u64* succ_next = null;
    u64* q = null;
    u64 qhead = 0;
    u64 qtail = 0;
    u8* emitted = null;
    u64 nout = 0;
    u64* path = null;
    u64* pos = null;
    u64* it_pos = null;
    u8* done = null;
    u64 loops = 0;
EOS

fn grow_buf(u64 need) {
    u64 ncap = tsort:bcap;
    u8* nb = null;
    if (ncap == 0) { ncap = 65536; }
    while (ncap < need) { ncap = ncap * 2; }
    if (ncap == tsort:bcap) { return; }
    nb = malloc(ncap);
    if (tsort:blen > 0) { memcpy(nb, tsort:buf, tsort:blen); }
    tsort:buf = nb;
    tsort:bcap = ncap;
}

fn read_all(i64 fd) {
    u8* chunk = malloc(65536);
    i64 r = 0;
    while (1) {
        r = file_read(fd, chunk, 65536);
        if (r <= 0) { break; }
        grow_buf(tsort:blen + (u64)r + 1);
        memcpy(tsort:buf + tsort:blen, chunk, (u64)r);
        tsort:blen = tsort:blen + (u64)r;
    }
    grow_buf(tsort:blen + 1);
    tsort:buf[tsort:blen] = 0;
}

fn push_tok(u8* p) {
    u64 ncap = 0;
    u64* na = null;
    if (tsort:ntoks >= tsort:tcap) {
        ncap = tsort:tcap * 2;
        if (ncap == 0) { ncap = 1024; }
        na = malloc(ncap * 8);
        if (tsort:ntoks > 0) { memcpy((u8*)na, (u8*)tsort:toks, tsort:ntoks * 8); }
        tsort:toks = na;
        tsort:tcap = ncap;
    }
    tsort:toks[tsort:ntoks] = (u64)p;
    tsort:ntoks = tsort:ntoks + 1;
}

fn is_space(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10) { return(1); }
    return(0);
}

fn tokenize() {
    u64 i = 0;
    u64 in_tok = 0;
    u8 c = 0;
    while (i < tsort:blen) {
        c = tsort:buf[i];
        if (is_space(c) == 1) {
            if (in_tok == 1) { tsort:buf[i] = 0; in_tok = 0; }
        } else {
            if (in_tok == 0) { push_tok(tsort:buf + i); in_tok = 1; }
        }
        i = i + 1;
    }
}

fn sort_items(u64* arr, u64 n) {
    u64 gap = n / 2;
    u64 i = 0;
    u64 tmp = 0;
    i64 j = 0;
    while (gap > 0) {
        i = gap;
        while (i < n) {
            tmp = arr[i];
            j = (i64)i - (i64)gap;
            while (j >= 0 && strcmp((u8*)arr[j], (u8*)tmp) > 0) {
                arr[j + (i64)gap] = arr[j];
                j = j - (i64)gap;
            }
            arr[j + (i64)gap] = tmp;
            i = i + 1;
        }
        gap = gap / 2;
    }
}

fn find_item(u8* s) -> u64 {
    u64 lo = 0;
    u64 hi = tsort:nitems;
    u64 mid = 0;
    i64 c = 0;
    while (lo < hi) {
        mid = (lo + hi) / 2;
        c = strcmp(s, (u8*)tsort:items[mid]);
        if (c == 0) { return(mid); }
        if (c < 0) { hi = mid; } else { lo = mid + 1; }
    }
    return(tsort:nitems);
}

fn emit_node(u64 x) {
    u64 e = 0;
    u64 t = 0;
    tsort:emitted[x] = 1;
    tsort:nout = tsort:nout + 1;
    out_str((u8*)tsort:items[x]);
    out_char(10);
    e = tsort:succ_head[x];
    while (e < tsort:ntoks) {
        t = tsort:succ_to[e];
        if (tsort:pred[t] > 0) {
            tsort:pred[t] = tsort:pred[t] - 1;
            if (tsort:pred[t] == 0) {
                tsort:q[tsort:qtail] = t;
                tsort:qtail = tsort:qtail + 1;
            }
        }
        e = tsort:succ_next[e];
    }
}

fn drain() {
    u64 x = 0;
    while (tsort:qhead < tsort:qtail) {
        x = tsort:q[tsort:qhead];
        tsort:qhead = tsort:qhead + 1;
        if (tsort:emitted[x] == 0) { emit_node(x); }
    }
}

fn first_unemitted() -> u64 {
    u64 i = 0;
    while (i < tsort:nitems) {
        if (tsort:emitted[i] == 0) { return(i); }
        i = i + 1;
    }
    return(tsort:nitems);
}

fn unlink_edge(u64 from, u64 e) {
    u64 p = 0;
    if (tsort:succ_head[from] == e) {
        tsort:succ_head[from] = tsort:succ_next[e];
        return;
    }
    p = tsort:succ_head[from];
    while (p < tsort:ntoks && tsort:succ_next[p] != e) { p = tsort:succ_next[p]; }
    if (p < tsort:ntoks) { tsort:succ_next[p] = tsort:succ_next[e]; }
}

fn find_cycle(u8* fname) -> u64 {
    u64 start = first_unemitted();
    u64 top = 0;
    u64 u = 0;
    u64 v = 0;
    u64 e = 0;
    u64 t = 0;
    u64 cyc = 0;
    u64 i = 0;
    if (start >= tsort:nitems) { return(0); }
    memset((u8*)tsort:done, 0, tsort:nitems);
    tsort:path[0] = start;
    tsort:pos[start] = 1;
    tsort:it_pos[start] = tsort:succ_head[start];
    top = 1;
    while (top > 0) {
        u = tsort:path[top - 1];
        e = tsort:it_pos[u];
        t = tsort:nitems;
        while (e < tsort:ntoks) {
            v = tsort:succ_to[e];
            if (tsort:emitted[v] == 0 && tsort:done[v] == 0) { t = v; break; }
            e = tsort:succ_next[e];
        }
        if (t != tsort:nitems) {
            tsort:it_pos[u] = tsort:succ_next[e];
            if (tsort:pos[t] != 0) {
                cyc = tsort:pos[t] - 1;
                eprint("tsort: ");
                eprint(fname);
                eprint(": input contains a loop:\n");
                i = cyc;
                while (i < top) {
                    eprint("tsort: ");
                    eprint((u8*)tsort:items[tsort:path[i]]);
                    eprint("\n");
                    i = i + 1;
                }
                unlink_edge(u, e);
                if (tsort:pred[t] > 0) {
                    tsort:pred[t] = tsort:pred[t] - 1;
                    if (tsort:pred[t] == 0) {
                        tsort:q[tsort:qtail] = t;
                        tsort:qtail = tsort:qtail + 1;
                    }
                }
                i = 0;
                while (i < top) { tsort:pos[tsort:path[i]] = 0; i = i + 1; }
                return(1);
            }
            tsort:pos[t] = top + 1;
            tsort:path[top] = t;
            tsort:it_pos[t] = tsort:succ_head[t];
            top = top + 1;
        } else {
            tsort:pos[u] = 0;
            tsort:done[u] = 1;
            top = top - 1;
        }
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 first = argc;
    u8* a = null;
    u8* fname = "-";
    i64 fd = 0;
    u64 ai = 0;
    u64 bi = 0;
    u64 e = 0;
    u64 k = 0;
    mem_init(67108864);
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--help") == 0) {
            print_string("Usage: tsort [OPTION] [FILE]\nWrite totally ordered list consistent with the partial ordering in FILE.\n\nWith no FILE, or when FILE is -, read standard input.\n");
            return(0);
        }
        if (strcmp(a, "--version") == 0) { print_string("tsort (sfc wand coreutils) 1.0\n"); return(0); }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; first = i; break; }
        first = i;
        break;
    }
    if (first < argc) {
        fname = get_arg(argv, first);
        if (first + 1 < argc) {
            eprint("tsort: extra operand '");
            eprint(get_arg(argv, first + 1));
            eprint("'\nTry 'tsort --help' for more information.\n");
            return(1);
        }
    }
    if (strcmp(fname, "-") == 0) {
        fd = 0;
    } else {
        fd = (i64)sys_open(fname, O_RDONLY, 0);
        if (syscall_error((u64)fd) == 1) {
            eprint("tsort: ");
            eprint(fname);
            eprint(": ");
            eprint(strerror(0 - (u64)fd));
            eprint("\n");
            return(1);
        }
    }
    read_all(fd);
    if (fd != 0) { sys_close((u64)fd); }
    tokenize();
    if (tsort:ntoks / 2 * 2 != tsort:ntoks) {
        eprint("tsort: ");
        eprint(fname);
        eprint(": input contains an odd number of tokens\n");
        return(1);
    }

    tsort:items = malloc((tsort:ntoks + 1) * 8);
    k = 0;
    while (k < tsort:ntoks) { tsort:items[k] = tsort:toks[k]; k = k + 1; }
    sort_items(tsort:items, tsort:ntoks);
    tsort:nitems = 0;
    k = 0;
    while (k < tsort:ntoks) {
        if (tsort:nitems == 0 || strcmp((u8*)tsort:items[k], (u8*)tsort:items[tsort:nitems - 1]) != 0) {
            tsort:items[tsort:nitems] = tsort:items[k];
            tsort:nitems = tsort:nitems + 1;
        }
        k = k + 1;
    }

    tsort:pred = malloc((tsort:nitems + 1) * 8);
    tsort:succ_head = malloc((tsort:nitems + 1) * 8);
    tsort:q = malloc((tsort:nitems + 1) * 8);
    tsort:emitted = malloc(tsort:nitems + 1);
    tsort:path = malloc((tsort:nitems + 1) * 8);
    tsort:pos = malloc((tsort:nitems + 1) * 8);
    tsort:it_pos = malloc((tsort:nitems + 1) * 8);
    tsort:done = malloc(tsort:nitems + 1);
    tsort:succ_to = malloc((tsort:ntoks / 2 + 1) * 8);
    tsort:succ_next = malloc((tsort:ntoks / 2 + 1) * 8);
    memset((u8*)tsort:pred, 0, tsort:nitems * 8);
    memset((u8*)tsort:emitted, 0, tsort:nitems);
    memset((u8*)tsort:pos, 0, tsort:nitems * 8);
    k = 0;
    while (k < tsort:nitems) {
        tsort:succ_head[k] = tsort:ntoks;
        k = k + 1;
    }
    k = 0;
    e = 0;
    while (k < tsort:ntoks) {
        ai = find_item((u8*)tsort:toks[k]);
        bi = find_item((u8*)tsort:toks[k + 1]);
        if (ai != bi) {
            tsort:pred[bi] = tsort:pred[bi] + 1;
            tsort:succ_to[e] = bi;
            tsort:succ_next[e] = tsort:succ_head[ai];
            tsort:succ_head[ai] = e;
            e = e + 1;
        }
        k = k + 2;
    }

    tsort:qhead = 0;
    tsort:qtail = 0;
    k = 0;
    while (k < tsort:nitems) {
        if (tsort:pred[k] == 0) {
            tsort:q[tsort:qtail] = k;
            tsort:qtail = tsort:qtail + 1;
        }
        k = k + 1;
    }
    drain();
    while (tsort:nout < tsort:nitems) {
        if (find_cycle(fname) == 1) { tsort:loops = 1; }
        else { emit_node(first_unemitted()); }
        drain();
    }
    out_flush();
    if (tsort:loops == 1) { return(1); }
    return(0);
}
