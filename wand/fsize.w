sc.true
// fsize - show sizes of entries in a directory (Wand port, mirrors the
// former Rust sfc fsize).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.fsize
    u8 dbuf[4096];
EOS

fn store_u64(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn load_u64(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn join_path(u8* dst, u64 cap, u8* dir, u8* name) -> u64 {
    u64 o = 0;
    u64 i = 0;
    u64 dlen = strlen(dir);
    while (dir[i] != 0 && o < cap - 1) {
        dst[o] = dir[i];
        o = o + 1;
        i = i + 1;
    }
    if (dlen > 0 && dir[dlen - 1] != 47) {
        if (o < cap - 1) {
            dst[o] = 47;
            o = o + 1;
        }
    }
    i = 0;
    while (name[i] != 0 && o < cap - 1) {
        dst[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    dst[o] = 0;
    return(o);
}

fn is_dot_or_dotdot(u8* s) -> u64 {
    if (s[0] == 46 && s[1] == 0) {
        return(1);
    }
    if (s[0] == 46 && s[1] == 46 && s[2] == 0) {
        return(1);
    }
    return(0);
}

fn dir_size(u8* path) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 total = 0;
    u8 sub[8192];
    u8 lbuf[4096];
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* name = null;
    Stat st;
    if (syscall_error(fd) == 1) {
        return(0);
    }
    while (1) {
        r = sys_getdents64(fd, lbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = lbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (is_dot_or_dotdot(name) == 0) {
                join_path(sub*adr, 8192, path, name);
                if (syscall_error(sys_stat(sub*adr, st*adr)) == 0 && (st.mode & S_IFMT) == S_IFDIR) {
                    total = total + dir_size(sub*adr);
                } else if (syscall_error(sys_lstat(sub*adr, st*adr)) == 0) {
                    total = total + (u64)st.size;
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(fd);
    return(total);
}

fn fmt_size(u64 bytes, u8* out) {
    u64 unit = 1024;
    u8* suffix = "KB";
    u64 q = 0;
    u64 whole = 0;
    u64 frac = 0;
    u8 nb[32];
    u64 o = 0;
    u64 k = 0;
    if (bytes >= 1073741824) {
        unit = 1073741824;
        suffix = "GB";
    } else if (bytes >= 1048576) {
        unit = 1048576;
        suffix = "MB";
    } else if (bytes >= 1024) {
        unit = 1024;
        suffix = "KB";
    } else {
        utoa(bytes, nb*adr);
        k = 0;
        while (nb[k] != 0) {
            out[o] = nb[k];
            o = o + 1;
            k = k + 1;
        }
        out[o] = 32;
        o = o + 1;
        out[o] = 66;
        o = o + 1;
        out[o] = 0;
        return;
    }
    q = (bytes * 100 + unit / 2) / unit;
    whole = q / 100;
    frac = q % 100;
    utoa(whole, nb*adr);
    k = 0;
    while (nb[k] != 0) {
        out[o] = nb[k];
        o = o + 1;
        k = k + 1;
    }
    out[o] = 46;
    o = o + 1;
    out[o] = (u8)(48 + frac / 10);
    o = o + 1;
    out[o] = (u8)(48 + frac % 10);
    o = o + 1;
    out[o] = 32;
    o = o + 1;
    k = 0;
    while (suffix[k] != 0) {
        out[o] = suffix[k];
        o = o + 1;
        k = k + 1;
    }
    out[o] = 0;
}

fn print_padded(u8* s, u64 width) {
    u64 n = 0;
    out_str(s);
    n = strlen(s);
    while (n < width) {
        out_char(32);
        n = n + 1;
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* target = ".";
    Stat st;
    u8* items = null;
    u64 cap = 64;
    u64 count = 0;
    u64 fd = 0;
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* name = null;
    u8 sub[8192];
    u64 sz = 0;
    u64 isdir = 0;
    u8* name_copy = null;
    u64 nlen = 0;
    u64 i = 0;
    u64 j = 0;
    u64 cur_size = 0;
    u64 prev_size = 0;
    u64 cur_name = 0;
    u64 cur_isdir = 0;
    u8 sizebuf[32];
    if (argc > 1) {
        target = get_arg(argv, 1);
    }
    if (syscall_error(sys_stat(target, st*adr)) == 1 || (st.mode & S_IFMT) != S_IFDIR) {
        eprint("fsize: '");
        eprint(target);
        eprint("' is not a directory\n");
        return(1);
    }
    mem_init(8388608);
    items = malloc(cap * 24);
    if (items == null) {
        return(1);
    }
    out_str("Analyzing elements in '");
    out_str(target);
    out_str("'...\n");
    fd = sys_open(target, 0, 0);
    if (syscall_error(fd) != 1) {
        while (1) {
            r = sys_getdents64(fd, fsize:dbuf*adr, 4096);
            if (r <= 0) {
                break;
            }
            pos = 0;
            while (pos < (u64)r) {
                ent = fsize:dbuf*adr + pos;
                reclen = (u64)ent[16] + (u64)ent[17] * 256;
                name = ent + 19;
                if (reclen == 0) {
                    break;
                }
                if (is_dot_or_dotdot(name) == 0) {
                    join_path(sub*adr, 8192, target, name);
                    isdir = 0;
                    sz = 0;
                    if (syscall_error(sys_stat(sub*adr, st*adr)) == 0 && (st.mode & S_IFMT) == S_IFDIR) {
                        isdir = 1;
                        sz = dir_size(sub*adr);
                    } else if (syscall_error(sys_stat(sub*adr, st*adr)) == 0) {
                        sz = (u64)st.size;
                    }
                    if (count >= cap) {
                        u8* nitems = malloc(cap * 2 * 24);
                        if (nitems == null) {
                            break;
                        }
                        memcpy(nitems, items, count * 24);
                        items = nitems;
                        cap = cap * 2;
                    }
                    nlen = strlen(name);
                    name_copy = malloc(nlen + 1);
                    if (name_copy != null) {
                        memcpy(name_copy, name, nlen + 1);
                    }
                    store_u64(items, count * 3, (u64)name_copy);
                    store_u64(items, count * 3 + 1, sz);
                    store_u64(items, count * 3 + 2, isdir);
                    count = count + 1;
                }
                pos = pos + reclen;
            }
        }
        sys_close(fd);
    }
    i = 1;
    while (i < count) {
        cur_name = load_u64(items, i * 3);
        cur_size = load_u64(items, i * 3 + 1);
        cur_isdir = load_u64(items, i * 3 + 2);
        j = i;
        while (j > 0 && load_u64(items, (j - 1) * 3 + 1) < cur_size) {
            store_u64(items, j * 3, load_u64(items, (j - 1) * 3));
            store_u64(items, j * 3 + 1, load_u64(items, (j - 1) * 3 + 1));
            store_u64(items, j * 3 + 2, load_u64(items, (j - 1) * 3 + 2));
            j = j - 1;
            prev_size = prev_size;
        }
        store_u64(items, j * 3, cur_name);
        store_u64(items, j * 3 + 1, cur_size);
        store_u64(items, j * 3 + 2, cur_isdir);
        i = i + 1;
    }
    out_str("\n[1;38;2;203;166;247m");
    print_padded("SIZE", 15);
    out_char(32);
    print_padded("TYPE", 10);
    out_char(32);
    out_str("NAME[0m\n");
    i = 0;
    while (i < count) {
        fmt_size(load_u64(items, i * 3 + 1), sizebuf*adr);
        print_padded(sizebuf*adr, 15);
        out_char(32);
        if (load_u64(items, i * 3 + 2) == 1) {
            print_padded("[38;2;137;180;250mDIR[0m", 10);
        } else {
            print_padded("[38;2;166;227;161mFILE[0m", 10);
        }
        out_char(32);
        out_str((u8*)load_u64(items, i * 3));
        out_char(10);
        i = i + 1;
    }
    out_flush();
    return(0);
}
