sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

sect.sortnum
    u64 na_ip = 0;
    u64 na_il = 0;
    u64 na_fp = 0;
    u64 na_fl = 0;
    u64 na_sign = 1;
    u64 na_zero = 1;
    u64 na_expv = 0;
    u64 na_fsig = 0;
    u64 na_count = 0;
    u64 nb_ip = 0;
    u64 nb_il = 0;
    u64 nb_fp = 0;
    u64 nb_fl = 0;
    u64 nb_sign = 1;
    u64 nb_zero = 1;
    u64 nb_expv = 0;
    u64 nb_fsig = 0;
    u64 nb_count = 0;
EOS

fn num_digit(u64 ip, u64 il, u64 fp, u64 fl, u64 idx) -> u64 {
    u8* ipp = (u8*)ip;
    u8* fpp = (u8*)fp;
    if (idx < il) { return((u64)ipp[idx]); }
    if (idx < il + fl) { return((u64)fpp[idx - il]); }
    return(48);
}

fn num_parse(u64 base, u64 len, u64 which) {
    u8* p = (u8*)base;
    u64 i = 0;
    u64 neg = 0;
    u64 istart = 0;
    u64 ilen = 0;
    u64 fstart = 0;
    u64 flen = 0;
    i64 expv = 0;
    u64 total_d = 0;
    u64 fsig = 0;
    u64 lsig = 0;
    u64 iszero = 1;
    u64 idx = 0;
    u64 ev = 0;
    u64 eneg = 0;
    u64 j = 0;
    while (i < len && (p[i] == 32 || p[i] == 9)) { i = i + 1; }
    if (i < len && p[i] == 45) { neg = 1; i = i + 1; }
    istart = i;
    while (i < len && p[i] >= 48 && p[i] <= 57) { i = i + 1; }
    ilen = i - istart;
    fstart = i;
    flen = 0;
    if (i < len && p[i] == 46) {
        i = i + 1;
        fstart = i;
        while (i < len && p[i] >= 48 && p[i] <= 57) { i = i + 1; }
        flen = i - fstart;
    }
    total_d = ilen + flen;
    fsig = total_d;
    idx = 0;
    while (idx < total_d) {
        if (num_digit(base + istart, ilen, base + fstart, flen, idx) != 48) {
            fsig = idx;
            break;
        }
        idx = idx + 1;
    }
    if (fsig < total_d) {
        iszero = 0;
        lsig = fsig;
        idx = total_d;
        while (idx > fsig) {
            idx = idx - 1;
            if (num_digit(base + istart, ilen, base + fstart, flen, idx) != 48) {
                lsig = idx;
                break;
            }
        }
    } else {
        lsig = 0;
    }
    if (which == 0) {
        sortnum:na_ip = base + istart;
        sortnum:na_il = ilen;
        sortnum:na_fp = base + fstart;
        sortnum:na_fl = flen;
        if (neg == 1) { sortnum:na_sign = 0; } else { sortnum:na_sign = 1; }
        sortnum:na_zero = iszero;
        sortnum:na_expv = (u64)(expv - (i64)flen + (i64)(total_d - 1 - lsig));
        sortnum:na_fsig = fsig;
        sortnum:na_count = lsig - fsig + 1;
    } else {
        sortnum:nb_ip = base + istart;
        sortnum:nb_il = ilen;
        sortnum:nb_fp = base + fstart;
        sortnum:nb_fl = flen;
        if (neg == 1) { sortnum:nb_sign = 0; } else { sortnum:nb_sign = 1; }
        sortnum:nb_zero = iszero;
        sortnum:nb_expv = (u64)(expv - (i64)flen + (i64)(total_d - 1 - lsig));
        sortnum:nb_fsig = fsig;
        sortnum:nb_count = lsig - fsig + 1;
    }
}

fn num_digit_at(u64 which, u64 k) -> u64 {
    u64 idx = 0;
    if (which == 0) {
        if (k >= sortnum:na_count) { return(48); }
        idx = sortnum:na_fsig + k;
        return(num_digit(sortnum:na_ip, sortnum:na_il, sortnum:na_fp, sortnum:na_fl, idx));
    }
    if (k >= sortnum:nb_count) { return(48); }
    idx = sortnum:nb_fsig + k;
    return(num_digit(sortnum:nb_ip, sortnum:nb_il, sortnum:nb_fp, sortnum:nb_fl, idx));
}

fn num_cmp(u64 ap, u64 al, u64 bp, u64 bl) -> i64 {
    i64 maga = 0;
    i64 magb = 0;
    i64 raw = 0;
    u64 k = 0;
    u64 maxc = 0;
    u64 da = 0;
    u64 db = 0;
    num_parse(ap, al, 0);
    num_parse(bp, bl, 1);
    if (sortnum:na_zero == 1 && sortnum:nb_zero == 1) { return(0); }
    if (sortnum:na_zero == 1) {
        if (sortnum:nb_sign == 0) { return(1); }
        return(-1);
    }
    if (sortnum:nb_zero == 1) {
        if (sortnum:na_sign == 0) { return(-1); }
        return(1);
    }
    if (sortnum:na_sign != sortnum:nb_sign) {
        if (sortnum:na_sign == 1) { return(1); }
        return(-1);
    }
    maga = (i64)sortnum:na_expv + (i64)sortnum:na_count;
    magb = (i64)sortnum:nb_expv + (i64)sortnum:nb_count;
    raw = 0;
    if (maga < magb) { raw = -1; }
    else if (maga > magb) { raw = 1; }
    else {
        maxc = sortnum:na_count;
        if (sortnum:nb_count > maxc) { maxc = sortnum:nb_count; }
        k = 0;
        while (k < maxc) {
            da = num_digit_at(0, k);
            db = num_digit_at(1, k);
            if (da != db) {
                if (da < db) { raw = -1; } else { raw = 1; }
                break;
            }
            k = k + 1;
        }
    }
    if (sortnum:na_sign == 0) { return(0 - raw); }
    return(raw);
}

// Entries are (ptr,len) pairs in u64 arrays: arr[i*2]=ptr, arr[i*2+1]=len.
// Lines point into one big input buffer with '\n' replaced by '\0'.

fn entry_cmp(u8* ap, u64 al, u8* bp, u64 bl, u64 numeric, u64 rev) -> i64 {
    i64 raw = 0;
    u64 n = 0;
    u64 i = 0;
    if (numeric == 1) {
        raw = num_cmp((u64)ap, al, (u64)bp, bl);
        if (raw != 0) {
            if (rev == 1) { return(0 - raw); }
            return(raw);
        }
    }
    n = al;
    if (bl < n) { n = bl; }
    while (i < n) {
        if (ap[i] != bp[i]) {
            if (ap[i] < bp[i]) { raw = -1; } else { raw = 1; }
            break;
        }
        i = i + 1;
    }
    if (raw == 0) {
        if (al < bl) { raw = -1; }
        else if (al > bl) { raw = 1; }
    }
    if (rev == 1) { return(0 - raw); }
    return(raw);
}

fn insertion_range(u64* a, u64 lo, u64 hi, u64 numeric, u64 rev) {
    u64 i = lo + 1;
    u64 j = 0;
    u64 tp = 0;
    u64 tl = 0;
    while (i < hi) {
        tp = a[i * 2];
        tl = a[i * 2 + 1];
        j = i;
        while (j > lo) {
            i64 c = entry_cmp((u8*)a[(j - 1) * 2], a[(j - 1) * 2 + 1], (u8*)tp, tl, numeric, rev);
            if (c <= 0) { break; }
            a[j * 2] = a[(j - 1) * 2];
            a[j * 2 + 1] = a[(j - 1) * 2 + 1];
            j = j - 1;
        }
        a[j * 2] = tp;
        a[j * 2 + 1] = tl;
        i = i + 1;
    }
}

fn merge_range(u64* a, u64* aux, u64 lo, u64 hi, u64 numeric, u64 rev) {
    u64* srcp = a;
    u64* dstp = aux;
    u64* tmpp = null;
    u64 width = 1;
    u64 n = hi - lo;
    u64 s = 0;
    u64 mid = 0;
    u64 end = 0;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    while (width < n) {
        s = lo;
        while (s < hi) {
            mid = s + width;
            if (mid > hi) { mid = hi; }
            end = s + width * 2;
            if (end > hi) { end = hi; }
            i = s;
            j = mid;
            k = s;
            while (i < mid && j < end) {
                i64 c = entry_cmp((u8*)srcp[i * 2], srcp[i * 2 + 1], (u8*)srcp[j * 2], srcp[j * 2 + 1], numeric, rev);
                if (c <= 0) {
                    dstp[k * 2] = srcp[i * 2];
                    dstp[k * 2 + 1] = srcp[i * 2 + 1];
                    i = i + 1;
                } else {
                    dstp[k * 2] = srcp[j * 2];
                    dstp[k * 2 + 1] = srcp[j * 2 + 1];
                    j = j + 1;
                }
                k = k + 1;
            }
            while (i < mid) {
                dstp[k * 2] = srcp[i * 2];
                dstp[k * 2 + 1] = srcp[i * 2 + 1];
                i = i + 1;
                k = k + 1;
            }
            while (j < end) {
                dstp[k * 2] = srcp[j * 2];
                dstp[k * 2 + 1] = srcp[j * 2 + 1];
                j = j + 1;
                k = k + 1;
            }
            s = s + width * 2;
        }
        tmpp = srcp;
        srcp = dstp;
        dstp = tmpp;
        width = width * 2;
    }
    if (srcp != a) {
        memcpy((u8*)a + lo * 16, (u8*)srcp + lo * 16, n * 16);
    }
}

fn partition_terminals(u64* a, u64* aux, u64 lo, u64 hi, u64 depth, u64 rev) -> u64 {
    u64 t = 0;
    u64 i = 0;
    u64 k = lo;
    u64 pass = 0;
    u64 want_term = 0;
    u64 is_term = 0;
    while (pass < 2) {
        if (pass == 0) {
            if (rev == 0) { want_term = 1; } else { want_term = 0; }
        } else {
            if (rev == 0) { want_term = 0; } else { want_term = 1; }
        }
        i = lo;
        while (i < hi) {
            is_term = 0;
            if (a[i * 2 + 1] == depth) { is_term = 1; }
            if (is_term == want_term) {
                aux[k * 2] = a[i * 2];
                aux[k * 2 + 1] = a[i * 2 + 1];
                k = k + 1;
                if (is_term == 1) { t = t + 1; }
            }
            i = i + 1;
        }
        pass = pass + 1;
    }
    memcpy((u8*)a + lo * 16, (u8*)aux + lo * 16, (hi - lo) * 16);
    return(t);
}

fn msd_range(u64* a, u64* aux, u64 lo, u64 hi, u64 depth, u64 rev) {
    u64 cnt[256];
    u64 cur[256];
    u64 n = hi - lo;
    u64 i = 0;
    u64 b = 0;
    u64 idx = 0;
    u64 off = 0;
    u64 distinct = 0;
    u64 single = 0;
    u64 term = 0;
    u64 p = 0;
    u64 ln = 0;
    u64 db = 0;
    u64 bs = 0;
    u64 be = 0;
    u64 sublo = 0;
    u64 subhi = 0;
    u8* pp = null;
    if (n < 2) { return; }
    if (n <= 24) {
        insertion_range(a, lo, hi, 0, rev);
        return;
    }
    if (depth >= 512) {
        merge_range(a, aux, lo, hi, 0, rev);
        return;
    }
    idx = 0;
    while (idx < 256) {
        cnt[idx] = 0;
        idx = idx + 1;
    }
    term = 0;
    i = lo;
    while (i < hi) {
        p = a[i * 2];
        ln = a[i * 2 + 1];
        db = 0;
        if (depth < ln) { pp = (u8*)p; db = (u64)pp[depth]; }
        if (ln == depth) { term = term + 1; }
        cnt[db] = cnt[db] + 1;
        i = i + 1;
    }
    distinct = 0;
    single = 0;
    idx = 0;
    while (idx < 256) {
        if (cnt[idx] > 0) {
            distinct = distinct + 1;
            single = idx;
        }
        idx = idx + 1;
    }
    if (distinct == 1) {
        if (single == 0 && term > 0) {
            if (term == n) { return; }
            partition_terminals(a, aux, lo, hi, depth, rev);
            if (rev == 0) {
                msd_range(a, aux, lo + term, hi, depth + 1, rev);
            } else {
                msd_range(a, aux, lo, hi - term, depth + 1, rev);
            }
            return;
        }
        msd_range(a, aux, lo, hi, depth + 1, rev);
        return;
    }
    off = lo;
    if (rev == 0) {
        idx = 0;
        while (idx < 256) {
            cur[idx] = off;
            off = off + cnt[idx];
            idx = idx + 1;
        }
    } else {
        idx = 0;
        while (idx < 256) {
            b = 255 - idx;
            cur[b] = off;
            off = off + cnt[b];
            idx = idx + 1;
        }
    }
    i = lo;
    while (i < hi) {
        p = a[i * 2];
        ln = a[i * 2 + 1];
        db = 0;
        if (depth < ln) { pp = (u8*)p; db = (u64)pp[depth]; }
        aux[cur[db] * 2] = p;
        aux[cur[db] * 2 + 1] = ln;
        cur[db] = cur[db] + 1;
        i = i + 1;
    }
    memcpy((u8*)a + lo * 16, (u8*)aux + lo * 16, n * 16);
    off = lo;
    if (rev == 0) {
        idx = 0;
        while (idx < 256) {
            bs = off;
            be = off + cnt[idx];
            off = be;
            if (be - bs >= 2) {
                if (idx == 0) {
                    if (term > 0 && term < be - bs) {
                        partition_terminals(a, aux, bs, be, depth, rev);
                        if (rev == 0) {
                            msd_range(a, aux, bs + term, be, depth + 1, rev);
                        } else {
                            msd_range(a, aux, bs, be - term, depth + 1, rev);
                        }
                    } else if (term < be - bs) {
                        msd_range(a, aux, bs, be, depth + 1, rev);
                    }
                } else {
                    msd_range(a, aux, bs, be, depth + 1, rev);
                }
            }
            idx = idx + 1;
        }
    } else {
        idx = 0;
        while (idx < 256) {
            b = 255 - idx;
            bs = off;
            be = off + cnt[b];
            off = be;
            if (be - bs >= 2) {
                if (b == 0) {
                    if (term > 0 && term < be - bs) {
                        partition_terminals(a, aux, bs, be, depth, rev);
                        msd_range(a, aux, bs, be - term, depth + 1, rev);
                    } else if (term < be - bs) {
                        msd_range(a, aux, bs, be, depth + 1, rev);
                    }
                } else {
                    msd_range(a, aux, bs, be, depth + 1, rev);
                }
            }
            idx = idx + 1;
        }
    }
}

fn write_all_out(u8* p, u64 len) -> u64 {
    u64 off = 0;
    while (off < len) {
        i64 wn = sys_write(1, p + off, len - off);
        if (wn < 0) {
            u64 err = 0 - wn;
            if (err == EINTR) { continue; }
            return(err);
        }
        off = off + (u64)wn;
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 numeric = 0;
    u64 rev = 0;
    u64 unique = 0;
    u64 i = 1;
    u64 first = argc;
    u64 capb = 1048576;
    u64 total = 0;
    u8* buf = malloc(capb);
    u64 cape = 65536;
    u64 n = 0;
    u64* arr = malloc(cape * 16);
    u64* aux = null;
    u64 fi = 0;
    u64 nf = 0;
    u64 fd = 0;
    u64 start = 0;
    u64 j = 0;
    u64 elen = 0;
    u8 outb[262144];
    u64 olen = 0;
    u8* prevp = null;
    u64 prevl = 0;
    u64 have_prev = 0;
    u64 ep = 0;
    u64 el = 0;
    u8* nb2 = null;
    u64 is_end = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-n") == 0 || strcmp(a, "--numeric-sort") == 0) { numeric = 1; i = i + 1; continue; }
        if (strcmp(a, "-r") == 0 || strcmp(a, "--reverse") == 0) { rev = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0 || strcmp(a, "--unique") == 0) { unique = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 bi = 1;
            u64 allflags = 1;
            while (a[bi] != 0) {
                if (a[bi] == 110) { numeric = 1; }
                else if (a[bi] == 114) { rev = 1; }
                else if (a[bi] == 117) { unique = 1; }
                else { allflags = 0; }
                bi = bi + 1;
            }
            if (allflags == 1) { i = i + 1; continue; }
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; continue; }
        first = i; break;
    }
    if (first >= argc) { nf = 1; } else { nf = argc - first; }
    while (fi < nf) {
        if (first >= argc) { fd = 0; }
        else {
            u8* path = get_arg(argv, first + fi);
            if (strcmp(path, "-") == 0) { fd = 0; }
            else {
                fd = sys_open(path, O_RDONLY, 0);
                if (syscall_error(fd) == 1) { eprint("sort: cannot open\n"); return(1); }
            }
        }
        while (1) {
            i64 nr = 0;
            while (capb - total < 1048576) {
                u64 ncapb = capb * 2;
                u8* nbuf = malloc(ncapb);
                memcpy(nbuf, buf, total);
                buf = nbuf;
                capb = ncapb;
            }
            nr = sys_read(fd, buf + total, 1048576);
            if (nr < 0) {
                u64 err = 0 - nr;
                if (err == EINTR) { continue; }
                break;
            }
            if (nr == 0) { break; }
            total = total + (u64)nr;
        }
        if (total > 0 && buf[total - 1] != 10) {
            if (total >= capb) {
                u64 ncapb = capb * 2;
                u8* nbuf = malloc(ncapb);
                memcpy(nbuf, buf, total);
                buf = nbuf;
                capb = ncapb;
            }
            buf[total] = 10;
            total = total + 1;
        }
        if (fd != 0) { sys_close(fd); }
        fi = fi + 1;
    }
    if (total >= capb) {
        u8* nbuf = malloc(capb * 2);
        memcpy(nbuf, buf, total);
        buf = nbuf;
        capb = capb * 2;
    }
    buf[total] = 0;
    start = 0;
    j = 0;
    while (j <= total) {
        is_end = 1;
        if (j < total && buf[j] != 10) { is_end = 0; }
        if (is_end == 1) {
            if (j < total || start < total) {
                elen = j - start;
                if (j < total) { buf[j] = 0; }
                if (n >= cape) {
                    u64 ncape = cape * 2;
                    u64* na = malloc(ncape * 16);
                    memcpy(na, arr, cape * 16);
                    arr = na;
                    cape = ncape;
                }
                arr[n * 2] = (u64)(buf + start);
                arr[n * 2 + 1] = elen;
                n = n + 1;
            }
            start = j + 1;
        }
        j = j + 1;
    }
    if (n > 0) {
        aux = malloc(n * 16 + 16);
        if (numeric == 1) {
            merge_range(arr, aux, 0, n, 1, rev);
        } else {
            msd_range(arr, aux, 0, n, 0, rev);
        }
    }
    j = 0;
    while (j < n) {
        ep = arr[j * 2];
        el = arr[j * 2 + 1];
        if (unique == 1 && have_prev == 1 && el == prevl && memcmp((u8*)ep, prevp, el) == 0) {
            j = j + 1;
            continue;
        }
        if (olen + el + 1 > 262144) {
            write_all_out(outb*adr, olen);
            olen = 0;
            if (el + 1 > 262144) {
                write_all_out((u8*)ep, el);
                nb2 = (u8*)"\n";
                write_all_out(nb2, 1);
                prevp = (u8*)ep;
                prevl = el;
                have_prev = 1;
                j = j + 1;
                continue;
            }
        }
        memcpy(outb*adr + olen, (u8*)ep, el);
        olen = olen + el;
        outb[olen] = 10;
        olen = olen + 1;
        prevp = (u8*)ep;
        prevl = el;
        have_prev = 1;
        j = j + 1;
    }
    if (olen > 0) { write_all_out(outb*adr, olen); }
    return(0);
}
