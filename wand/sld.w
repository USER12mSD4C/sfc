sc.true
// sld - simple static linker for x86-64 ELF objects and archives
// (Wand port, mirrors the former Rust sfc sld).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.sld
    u8 errmsg[1024];
    u64 inputs_ptr = 0;
    u64 inputs_len = 0;
    u64 inputs_cap = 0;
    u64 archives_ptr = 0;
    u64 archives_len = 0;
    u64 archives_cap = 0;
    u64 globals_ptr = 0;
    u64 globals_len = 0;
    u64 globals_cap = 0;
    u64 undefs_ptr = 0;
    u64 undefs_len = 0;
    u64 undefs_cap = 0;
    u64 marked_ptr = 0;
    u64 marked_len = 0;
    u64 marked_cap = 0;
    u64 outsecs_ptr = 0;
    u64 outsecs_len = 0;
    u64 outsecs_cap = 0;
    u64 segments_ptr = 0;
    u64 segments_len = 0;
    u64 segments_cap = 0;
    u64 gotmap_ptr = 0;
    u64 gotmap_len = 0;
    u64 gotmap_cap = 0;
    u64 tlsgot_ptr = 0;
    u64 tlsgot_len = 0;
    u64 tlsgot_cap = 0;
    u64 cies_ptr = 0;
    u64 cies_len = 0;
    u64 cies_cap = 0;
    u64 fdes_ptr = 0;
    u64 fdes_len = 0;
    u64 fdes_cap = 0;
    u64 img = 0;
    u64 img_len = 0;
EOS

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn grow_arr(u8* base, u64 cap, u64 need, u64 stride) -> u64 {
    u8* nb = null;
    u64 ncap = cap;
    if (need <= cap) {
        return((u64)base);
    }
    while (ncap < need) {
        ncap = ncap * 2;
    }
    nb = malloc(ncap * stride);
    if (nb == null) {
        return((u64)base);
    }
    if (base != null) {
        memcpy(nb, base, cap * stride);
        mfree(base);
    }
    return((u64)nb);
}

fn set_err(u8* msg) {
    u64 i = 0;
    while (msg[i] != 0 && i < 1000) {
        sld:errmsg[i] = msg[i];
        i = i + 1;
    }
    sld:errmsg[i] = 0;
}

fn set_err_num(u8* prefix, u64 v) {
    u64 o = 0;
    u64 i = 0;
    u8 nb[32];
    while (prefix[i] != 0 && o < 900) {
        sld:errmsg[o] = prefix[i];
        o = o + 1;
        i = i + 1;
    }
    utoa(v, nb*adr);
    i = 0;
    while (nb[i] != 0) {
        sld:errmsg[o] = nb[i];
        o = o + 1;
        i = i + 1;
    }
    sld:errmsg[o] = 0;
}

fn append_err(u8* s) {
    u64 o = strlen(sld:errmsg*adr);
    u64 i = 0;
    while (s[i] != 0 && o < 1000) {
        sld:errmsg[o] = s[i];
        o = o + 1;
        i = i + 1;
    }
    sld:errmsg[o] = 0;
}

fn write_all_fd2(u64 fd, u8* data, u64 len) -> u64 {
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(fd, data + off, len - off);
        if (syscall_error(w) == 1) {
            return(0);
        }
        off = off + w;
    }
    return(1);
}

fn oprint(u8* s) {
    u64 fd = 1;
    u64 len = strlen(s);
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(fd, s + off, len - off);
        if (syscall_error(w) == 1) {
            return;
        }
        off = off + w;
    }
}

fn oprint_num(u64 v) {
    u8 nb[32];
    utoa(v, nb*adr);
    oprint(nb*adr);
}

fn oprint_hex8(u64 v) {
    u8* hexd = "0123456789abcdef";
    u8 buf[16];
    u64 i = 0;
    while (i < 8) {
        buf[7 - i] = hexd[v & 15];
        v = v >> 4;
        i = i + 1;
    }
    buf[8] = 0;
    oprint(buf*adr);
}

fn io_err_str(u64 e, u8* buf) {
    u8* mid = null;
    u8* es = strerror(e);
    u64 o = 0;
    u64 i = 0;
    u8 nb[32];
    while (es[i] != 0) {
        buf[o] = es[i];
        o = o + 1;
        i = i + 1;
    }
    mid = " (os error ";
    i = 0;
    while (mid[i] != 0) {
        buf[o] = mid[i];
        o = o + 1;
        i = i + 1;
    }
    utoa(e, nb*adr);
    i = 0;
    while (nb[i] != 0) {
        buf[o] = nb[i];
        o = o + 1;
        i = i + 1;
    }
    buf[o] = 41;
    o = o + 1;
    buf[o] = 0;
}

fn rd32(u8* p, u64 off) -> u64 {
    return(((u64)p[off]) | (((u64)p[off + 1]) << 8) | (((u64)p[off + 2]) << 16) | (((u64)p[off + 3]) << 24));
}

fn rd16(u8* p, u64 off) -> u64 {
    return(((u64)p[off]) | (((u64)p[off + 1]) << 8));
}

fn rd64(u8* p, u64 off) -> u64 {
    return(rd32(p, off) | (rd32(p, off + 4) << 32));
}

fn wr32(u8* p, u64 off, u64 v) {
    p[off] = (u8)(v & 255);
    p[off + 1] = (u8)((v >> 8) & 255);
    p[off + 2] = (u8)((v >> 16) & 255);
    p[off + 3] = (u8)((v >> 24) & 255);
}

fn wr16(u8* p, u64 off, u64 v) {
    p[off] = (u8)(v & 255);
    p[off + 1] = (u8)((v >> 8) & 255);
}

fn wr64(u8* p, u64 off, u64 v) {
    wr32(p, off, v & 4294967295);
    wr32(p, off + 4, v >> 32);
}

fn align_up2(u64 val, u64 al) -> u64 {
    if (al == 0) {
        return(val);
    }
    return((val + al - 1) & (0 - al));
}

fn str_dup8(u8* s, u64 len) -> u8* {
    u8* c = malloc(len + 1);
    if (c == null) {
        return(null);
    }
    memcpy(c, s, len);
    c[len] = 0;
    return(c);
}

fn read_whole_file(u8* path, u64* len_out*o, u64* err_out*o) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 cap = 65536;
    u64 len = 0;
    u8* buf = null;
    u64 got = 0;
    if (syscall_error(fd) == 1) {
        err_out = 0 - fd;
        return(0);
    }
    buf = malloc(cap);
    if (buf == null) {
        sys_close(fd);
        err_out = 12;
        return(0);
    }
    while (1) {
        if (len + 8192 > cap) {
            u64 nb = grow_arr(buf, cap, len + 8192, 1);
            buf = (u8*)nb;
            cap = cap * 2;
            if (cap < len + 8192) {
                cap = len + 8192;
            }
        }
        got = sys_read(fd, buf + len, cap - len);
        if (syscall_error(got) == 1) {
            err_out = 0 - got;
            sys_close(fd);
            return(0);
        }
        if (got == 0) {
            break;
        }
        len = len + got;
    }
    sys_close(fd);
    len_out = len;
    err_out = 0;
    return((u64)buf);
}

// InputObject stride 6: [path, data, len, shoff, nsec, shstrndx]
fn inputs_push(u64 path, u64 data, u64 len, u64 shoff, u64 nsec, u64 shstrndx) {
    u64 idx = sld:inputs_len;
    if (idx >= sld:inputs_cap) {
        u64 nb = grow_arr((u8*)sld:inputs_ptr, sld:inputs_cap, idx + 1, 48);
        sld:inputs_ptr = nb;
        sld:inputs_cap = sld:inputs_cap * 2;
        if (sld:inputs_cap < idx + 1) {
            sld:inputs_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:inputs_ptr, idx * 6, path);
    store_u64_at((u8*)sld:inputs_ptr, idx * 6 + 1, data);
    store_u64_at((u8*)sld:inputs_ptr, idx * 6 + 2, len);
    store_u64_at((u8*)sld:inputs_ptr, idx * 6 + 3, shoff);
    store_u64_at((u8*)sld:inputs_ptr, idx * 6 + 4, nsec);
    store_u64_at((u8*)sld:inputs_ptr, idx * 6 + 5, shstrndx);
    sld:inputs_len = idx + 1;
}

fn obj_data(u64 obj) -> u8* {
    return((u8*)load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 1));
}

fn obj_len(u64 obj) -> u64 {
    return(load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 2));
}

fn obj_path(u64 obj) -> u8* {
    return((u8*)load_u64_at((u8*)sld:inputs_ptr, obj * 6));
}

fn sec_off(u64 obj, u64 sec) -> u64 {
    u64 shoff = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 3);
    return(shoff + sec * 64);
}

fn sec_field(u64 obj, u64 sec, u64 off, u64 size) -> u64 {
    u8* d = obj_data(obj);
    u64 o = sec_off(obj, sec) + off;
    if (size == 4) {
        return(rd32(d, o));
    }
    if (size == 2) {
        return(rd16(d, o));
    }
    return(rd64(d, o));
}

fn get_string_from_sec2(u64 obj, u64 sec_idx, u64 name_off, u64* out_len*o) -> u8* {
    u8* d = obj_data(obj);
    u64 start = 0;
    u64 end = 0;
    if (sec_field(obj, sec_idx, 4, 4) != 3) {
        return(null);
    }
    start = sec_field(obj, sec_idx, 24, 8) + name_off;
    if (start >= obj_len(obj)) {
        return(null);
    }
    end = start;
    while (end < obj_len(obj) && d[end] != 0) {
        end = end + 1;
    }
    out_len = end - start;
    return(d + start);
}

fn get_section_name2(u64 obj, u64 sec_idx) -> u8* {
    u64 shstrndx = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 5);
    u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
    u64 name_off = sec_field(obj, sec_idx, 0, 4);
    u64 slen = 0;
    u8* nm = null;
    if (shstrndx >= nsec) {
        return(null);
    }
    nm = get_string_from_sec2(obj, shstrndx, name_off, slen*adr);
    if (nm == null) {
        return(null);
    }
    return(nm);
}

fn strtab_string(u64 obj, u64 strtab_sec, u64 name_off) -> u8* {
    u64 slen = 0;
    u8* nm = get_string_from_sec2(obj, strtab_sec, name_off, slen*adr);
    if (nm == null) {
        return("");
    }
    return(nm);
}

fn make_input_object(u8* path, u8* data, u64 len, u64 base_off) -> u64 {
    u64 avail = 0;
    u64 shnum = 0;
    u64 shoff = 0;
    u8* d = data + base_off;
    if (base_off > len) {
        set_err("File is too small to be a valid ELF");
        return(0);
    }
    avail = len - base_off;
    if (avail < 64) {
        set_err("File is too small to be a valid ELF");
        return(0);
    }
    if (d[0] != 127 || d[1] != 69 || d[2] != 76 || d[3] != 70) {
        set_err("Invalid ELF magic number");
        return(0);
    }
    shoff = rd64(d, 40);
    shnum = rd16(d, 60);
    if (shoff + shnum * 64 > avail) {
        set_err("Failed to read section headers");
        return(0);
    }
    inputs_push((u64)path, (u64)d, avail, shoff, shnum, rd16(d, 62));
    return(1);
}

// Archive stride 8: [path, data, len, offsets_ptr, symbols_ptr, nsyms, loaded_ptr, loaded_len]
fn archives_push(u64 path, u64 data, u64 len, u64 offsets, u64 symbols, u64 nsyms) {
    u64 idx = sld:archives_len;
    if (idx >= sld:archives_cap) {
        u64 nb = grow_arr((u8*)sld:archives_ptr, sld:archives_cap, idx + 1, 64);
        sld:archives_ptr = nb;
        sld:archives_cap = sld:archives_cap * 2;
        if (sld:archives_cap < idx + 1) {
            sld:archives_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:archives_ptr, idx * 8, path);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 1, data);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 2, len);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 3, offsets);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 4, symbols);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 5, nsyms);
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 6, (u64)malloc((nsyms + 64) * 8));
    store_u64_at((u8*)sld:archives_ptr, idx * 8 + 7, 0);
    sld:archives_len = idx + 1;
}

fn parse_ar_size(u8* hdr, u64* outv*o) -> u64 {
    u64 a = 48;
    u64 b = 58;
    u64 v = 0;
    u64 any = 0;
    while (a < b && (hdr[a] == 32 || hdr[a] == 9)) {
        a = a + 1;
    }
    while (b > a && (hdr[b - 1] == 32 || hdr[b - 1] == 9 || hdr[b - 1] == 10 || hdr[b - 1] == 13)) {
        b = b - 1;
    }
    if (a >= b) {
        return(0);
    }
    while (a < b) {
        if (hdr[a] < 48 || hdr[a] > 57) {
            return(0);
        }
        any = 1;
        v = v * 10 + (u64)(hdr[a] - 48);
        a = a + 1;
    }
    if (any == 0) {
        return(0);
    }
    outv = v;
    return(1);
}

fn add_file2(u8* path) -> u64 {
    u64 kk = 0;
    u64 badname = 0;
    u64 sz = 0;
    u64 num_syms = 0;
    u64 offs_bytes = 0;
    u64 i = 0;
    u8* offsets = null;
    u8* symbols = null;
    u64 curr = 0;
    u64 voff = 0;
    u64 end = 0;
    u64 len = 0;
    u64 errv = 0;
    u64 data = read_whole_file(path, len*adr, errv*adr);
    u8 eb[160];
    if (data == 0) {
        io_err_str(errv, eb*adr);
        set_err("Failed to open file: ");
        append_err(eb*adr);
        return(0);
    }
    if (len == 0) {
        set_err("Mmap failed: memory map must have a non-zero length");
        return(0);
    }
    if (len >= 8) {
        u8* d = (u8*)data;
        if (d[0] == 33 && d[1] == 60 && d[2] == 97 && d[3] == 114 && d[4] == 99 && d[5] == 104 && d[6] == 62 && d[7] == 10) {
            oprint("Loading archive \042");
            oprint(path);
            oprint("\042\n");
            if (len < 68) {
                set_err("Archive is too small");
                return(0);
            }
            kk = 0;
            badname = 0;
            if (d[8] != 47) {
                badname = 1;
            }
            while (kk < 15) {
                if (d[9 + kk] != 32) {
                    badname = 1;
                }
                kk = kk + 1;
            }
            if (badname == 1) {
                set_err("First archive member is not a SVR4 symbol table (/)");
                return(0);
            }
            if (parse_ar_size(d + 8, sz*adr) == 0) {
                    set_err("Failed to parse ar_size: invalid digit found in string");
                    return(0);
                }
                if (68 + sz > len) {
                    set_err("Failed to parse archive symbol table");
                    return(0);
                }
                if (sz < 4) {
                    set_err("Failed to parse archive symbol table");
                    return(0);
                }
                num_syms = ((u64)d[68] << 24) | (((u64)d[69]) << 16) | (((u64)d[70]) << 8) | (u64)d[71];
                offs_bytes = num_syms * 4;
                if (sz < 4 + offs_bytes) {
                    set_err("Failed to parse archive symbol table");
                    return(0);
                }
                offsets = malloc(num_syms * 8 + 8);
                symbols = malloc(num_syms * 8 + 8);
                if (offsets == null || symbols == null) {
                    set_err("Failed to parse archive symbol table");
                    return(0);
                }
                i = 0;
                while (i < num_syms) {
                    voff = (u64)d[72 + i * 4];
                    voff = (voff << 8) | (u64)d[73 + i * 4];
                    voff = (voff << 8) | (u64)d[74 + i * 4];
                    voff = (voff << 8) | (u64)d[75 + i * 4];
                    store_u64_at(offsets, i, voff);
                    i = i + 1;
                }
                curr = 68 + 4 + offs_bytes;
                i = 0;
                while (i < num_syms) {
                    end = curr;
                    while (end < 68 + sz && d[end] != 0) {
                        end = end + 1;
                    }
                    store_u64_at(symbols, i, (u64)str_dup8(d + curr, end - curr));
                    curr = end + 1;
                    i = i + 1;
                }
                archives_push((u64)path, data, len, (u64)offsets, (u64)symbols, num_syms);
                return(1);
        }
    }
    if (make_input_object(path, (u8*)data, len, 0) == 0) {
        return(0);
    }
    return(1);
}

fn load_archive_member2(u64 arc_idx, u64 offset) -> u64 {
    u64 j = 0;
    u8* adata = (u8*)load_u64_at((u8*)sld:archives_ptr, arc_idx * 8 + 1);
    u64 alen = load_u64_at((u8*)sld:archives_ptr, arc_idx * 8 + 2);
    u8* apath = (u8*)load_u64_at((u8*)sld:archives_ptr, arc_idx * 8);
    u64 sz = 0;
    u64 name_end = 0;
    u8* mname = null;
    u8* fullpath = null;
    u64 fl = 0;
    u64 i = 0;
    if (offset + 60 > alen) {
        set_err_num("Archive member offset ", offset);
        append_err(" out of bounds");
        return(0);
    }
    if (parse_ar_size(adata + offset, sz*adr) == 0) {
        set_err("Failed to parse ar_size: invalid digit found in string");
        return(0);
    }
    if (offset + 60 + sz > alen) {
        set_err_num("Archive member size out of bounds at offset ", offset);
        return(0);
    }
    name_end = 0;
    while (name_end < 16 && adata[offset + name_end] != 47) {
        name_end = name_end + 1;
    }
    while (name_end > 0 && (adata[offset + name_end - 1] == 32 || adata[offset + name_end - 1] == 9)) {
        name_end = name_end - 1;
    }
    mname = str_dup8(adata + offset, name_end);
    fl = strlen(apath) + 1 + strlen(mname) + 1;
    fullpath = malloc(fl);
    if (fullpath == null) {
        return(0);
    }
    i = 0;
    while (apath[i] != 0) {
        fullpath[i] = apath[i];
        i = i + 1;
    }
    fullpath[i] = 47;
    i = i + 1;
    j = 0;
    while (mname[j] != 0) {
            fullpath[i] = mname[j];
            i = i + 1;
            j = j + 1;
        }
    fullpath[i] = 0;
    if (make_input_object(fullpath, adata, alen, offset + 60) == 0) {
        return(0);
    }
    return(1);
}

// GlobalSymbol stride 7, Undefined stride 3
fn globals_find(u8* name) -> u64 {
    u64 i = 0;
    while (i < sld:globals_len) {
        u8* n = (u8*)load_u64_at((u8*)sld:globals_ptr, i * 7);
        if (strcmp(n, name) == 0) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn globals_insert(u8* name, u64 value, u64 size, u64 shndx, u64 obj_idx, u64 is_weak, u64 is_synth) {
    u64 idx = globals_find(name);
    u64 base = 0;
    if (idx == 18446744073709551615) {
        idx = sld:globals_len;
        if (idx >= sld:globals_cap) {
            u64 nb = grow_arr((u8*)sld:globals_ptr, sld:globals_cap, idx + 1, 56);
            sld:globals_ptr = nb;
            sld:globals_cap = sld:globals_cap * 2;
            if (sld:globals_cap < idx + 1) {
                sld:globals_cap = idx + 1;
            }
        }
        sld:globals_len = idx + 1;
    }
    base = sld:globals_ptr;
    store_u64_at((u8*)base, idx * 7, (u64)name);
    store_u64_at((u8*)base, idx * 7 + 1, value);
    store_u64_at((u8*)base, idx * 7 + 2, size);
    store_u64_at((u8*)base, idx * 7 + 3, shndx);
    store_u64_at((u8*)base, idx * 7 + 4, obj_idx);
    store_u64_at((u8*)base, idx * 7 + 5, is_weak);
    store_u64_at((u8*)base, idx * 7 + 6, is_synth);
}

fn undefs_push(u8* name, u64 obj_idx, u64 is_weak) {
    u64 idx = sld:undefs_len;
    if (idx >= sld:undefs_cap) {
        u64 nb = grow_arr((u8*)sld:undefs_ptr, sld:undefs_cap, idx + 1, 24);
        sld:undefs_ptr = nb;
        sld:undefs_cap = sld:undefs_cap * 2;
        if (sld:undefs_cap < idx + 1) {
            sld:undefs_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:undefs_ptr, idx * 3, (u64)name);
    store_u64_at((u8*)sld:undefs_ptr, idx * 3 + 1, obj_idx);
    store_u64_at((u8*)sld:undefs_ptr, idx * 3 + 2, is_weak);
    sld:undefs_len = idx + 1;
}

fn resolve_symbols_internal2() -> u64 {
    u64 obj_idx = 0;
    sld:globals_len = 0;
    sld:undefs_len = 0;
    while (obj_idx < sld:inputs_len) {
        u8* d = obj_data(obj_idx);
        u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj_idx * 6 + 4);
        u64 sec = 0;
        while (sec < nsec) {
            if (sec_field(obj_idx, sec, 4, 4) == 2) {
                u64 entsize = sec_field(obj_idx, sec, 56, 8);
                u64 count = 0;
                u64 soff = sec_field(obj_idx, sec, 24, 8);
                u64 ssize = sec_field(obj_idx, sec, 32, 8);
                u64 slink = sec_field(obj_idx, sec, 40, 4);
                u64 sidx = 0;
                if (entsize == 0) {
                    count = 0;
                } else {
                    count = ssize / entsize;
                }
                if (soff + count * 24 > obj_len(obj_idx)) {
                    set_err("Failed to read symbol slice");
                    return(0);
                }
                if (slink >= nsec) {
                    set_err("Invalid symtab sh_link index");
                    return(0);
                }
                while (sidx < count) {
                    u64 so2 = soff + sidx * 24;
                    u64 st_name = rd32(d, so2);
                    u64 bind = (u64)d[so2 + 4] >> 4;
                    u64 shndx = rd16(d, so2 + 6);
                    if (bind == 1 || bind == 2) {
                        u8* nm = strtab_string(obj_idx, slink, st_name);
                        if (nm[0] != 0) {
                            if (shndx == 0) {
                                undefs_push(str_dup8(nm, strlen(nm)), obj_idx, bind == 2);
                            } else {
                                u64 is_weak = 0;
                                u64 ex = 0;
                                if (bind == 2) {
                                    is_weak = 1;
                                }
                                ex = globals_find(nm);
                                if (ex == 18446744073709551615 || (load_u64_at((u8*)sld:globals_ptr, ex * 7 + 5) == 1 && is_weak == 0)) {
                                    globals_insert(str_dup8(nm, strlen(nm)), rd64(d, so2 + 8), rd64(d, so2 + 16), shndx, obj_idx, is_weak, 0);
                                }
                            }
                        }
                    }
                    sidx = sidx + 1;
                }
            }
            sec = sec + 1;
        }
        obj_idx = obj_idx + 1;
    }
    return(1);
}

fn is_active_undef(u8* name, u64 is_weak) -> u64 {
    if (is_weak == 1) {
        return(0);
    }
    if (globals_find(name) != 18446744073709551615) {
        return(0);
    }
    return(1);
}

fn resolve_symbols2() -> u64 {
    u64 cnt = 0;
    u64 newly = 0;
    u64 arc = 0;
    u64 i = 0;
    u64 k = 0;
    u64 u2 = 0;
    if (resolve_symbols_internal2() == 0) {
        return(0);
    }
    while (1) {
        u64 any_active = 0;
        cnt = 0;
        newly = 0;
        u2 = 0;
        while (u2 < sld:undefs_len) {
            u8* nm = (u8*)load_u64_at((u8*)sld:undefs_ptr, u2 * 3);
            u64 wk = load_u64_at((u8*)sld:undefs_ptr, u2 * 3 + 2);
            if (is_active_undef(nm, wk) == 1) {
                any_active = 1;
                break;
            }
            u2 = u2 + 1;
        }
        if (any_active == 0) {
            break;
        }
        arc = 0;
        while (arc < sld:archives_len) {
            u8* offsets = (u8*)load_u64_at((u8*)sld:archives_ptr, arc * 8 + 3);
            u8* symbols = (u8*)load_u64_at((u8*)sld:archives_ptr, arc * 8 + 4);
            u64 nsyms = load_u64_at((u8*)sld:archives_ptr, arc * 8 + 5);
            u8* loaded = (u8*)load_u64_at((u8*)sld:archives_ptr, arc * 8 + 6);
            u64 loaded_len = load_u64_at((u8*)sld:archives_ptr, arc * 8 + 7);
            u64* to_load = malloc(8192);
            u64 ntoload = 0;
            i = 0;
            while (i < nsyms) {
                u8* sn = (u8*)load_u64_at(symbols, i);
                u64 active = 0;
                u2 = 0;
                while (u2 < sld:undefs_len) {
                    u8* un = (u8*)load_u64_at((u8*)sld:undefs_ptr, u2 * 3);
                    u64 wk = load_u64_at((u8*)sld:undefs_ptr, u2 * 3 + 2);
                    if (strcmp(un, sn) == 0 && is_active_undef(un, wk) == 1) {
                        active = 1;
                        break;
                    }
                    u2 = u2 + 1;
                }
                if (active == 1) {
                    u64 off = load_u64_at(offsets, i);
                    u64 already = 0;
                    k = 0;
                    while (k < loaded_len) {
                        if (load_u64_at(loaded, k) == off) {
                            already = 1;
                        }
                        k = k + 1;
                    }
                    if (already == 0 && ntoload < 1024) {
                        store_u64_at(to_load, ntoload, off);
                        ntoload = ntoload + 1;
                    }
                }
                i = i + 1;
            }
            k = 0;
            while (k < ntoload) {
                u64 off = load_u64_at(to_load, k);
                oprint("  Extracting member from archive \042");
                oprint((u8*)load_u64_at((u8*)sld:archives_ptr, arc * 8));
                oprint("\042 at offset ");
                oprint_num(off);
                oprint(" to satisfy dependency\n");
                if (load_archive_member2(arc, off) == 0) {
                    return(0);
                }
                loaded = (u8*)load_u64_at((u8*)sld:archives_ptr, arc * 8 + 6);
                loaded_len = load_u64_at((u8*)sld:archives_ptr, arc * 8 + 7);
                store_u64_at(loaded, loaded_len, off);
                store_u64_at((u8*)sld:archives_ptr, arc * 8 + 7, loaded_len + 1);
                newly = 1;
                k = k + 1;
            }
            mfree(to_load);
            arc = arc + 1;
            cnt = cnt;
        }
        if (newly == 0) {
            break;
        }
        if (resolve_symbols_internal2() == 0) {
            return(0);
        }
    }
    cnt = 0;
    i = 0;
    sld:errmsg[0] = 0;
    while (i < sld:undefs_len) {
        u8* nm = (u8*)load_u64_at((u8*)sld:undefs_ptr, i * 3);
        u64 wk = load_u64_at((u8*)sld:undefs_ptr, i * 3 + 2);
        u64 oi = load_u64_at((u8*)sld:undefs_ptr, i * 3 + 1);
        if (is_active_undef(nm, wk) == 1) {
            if (cnt > 0) {
                append_err("\n");
            }
            append_err("Undefined reference to `");
            append_err(nm);
            append_err("` in file \042");
            append_err((u8*)load_u64_at((u8*)sld:inputs_ptr, oi * 6));
            append_err("\042");
            cnt = cnt + 1;
        }
        i = i + 1;
    }
    if (cnt > 0) {
        return(0);
    }
    oprint("  All global symbols successfully resolved.\n");
    return(1);
}

// ---------- byte buffer [ptr,len,cap] ----------
fn db_new2() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(8192);
    if (b == null || p == null) {
        return(0);
    }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 8192);
    return((u64)b);
}

fn db_append2(u64 base, u8* data, u64 len) {
    u64 cur = load_u64_at((u8*)base, 1);
    u64 cap = load_u64_at((u8*)base, 2);
    u8* p = null;
    if (cur + len > cap) {
        u64 nb = grow_arr((u8*)load_u64_at((u8*)base, 0), cap, cur + len, 1);
        p = (u8*)nb;
        store_u64_at((u8*)base, 0, nb);
        store_u64_at((u8*)base, 2, cap * 2);
        if (load_u64_at((u8*)base, 2) < cur + len) {
            store_u64_at((u8*)base, 2, cur + len);
        }
    }
    memcpy((u8*)load_u64_at((u8*)base, 0) + cur, data, len);
    store_u64_at((u8*)base, 1, cur + len);
}

fn marked_contains(u64 obj, u64 sec) -> u64 {
    u64 i = 0;
    while (i < sld:marked_len) {
        if (load_u64_at((u8*)sld:marked_ptr, i * 2) == obj && load_u64_at((u8*)sld:marked_ptr, i * 2 + 1) == sec) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn marked_insert(u64 obj, u64 sec) -> u64 {
    u64 idx = 0;
    if (marked_contains(obj, sec) == 1) {
        return(0);
    }
    idx = sld:marked_len;
    if (idx >= sld:marked_cap) {
        u64 nb = grow_arr((u8*)sld:marked_ptr, sld:marked_cap, idx + 1, 16);
        sld:marked_ptr = nb;
        sld:marked_cap = sld:marked_cap * 2;
        if (sld:marked_cap < idx + 1) {
            sld:marked_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:marked_ptr, idx * 2, obj);
    store_u64_at((u8*)sld:marked_ptr, idx * 2 + 1, sec);
    sld:marked_len = idx + 1;
    return(1);
}

fn find_symtab_sec(u64 obj) -> u64 {
    u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
    u64 i = 0;
    while (i < nsec) {
        if (sec_field(obj, i, 4, 4) == 2) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn get_symbol_name2(u64 obj, u64 sym_idx) -> u8* {
    u64 stab = find_symtab_sec(obj);
    u64 entsize = 0;
    u64 count = 0;
    u64 soff = 0;
    u64 slink = 0;
    u64 nsec = 0;
    u8* d = null;
    if (stab == 18446744073709551615) {
        return(null);
    }
    entsize = sec_field(obj, stab, 56, 8);
    if (entsize == 0) {
        return(null);
    }
    count = sec_field(obj, stab, 32, 8) / entsize;
    if (sym_idx >= count) {
        return(null);
    }
    soff = sec_field(obj, stab, 24, 8);
    slink = sec_field(obj, stab, 40, 4);
    nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
    if (slink >= nsec) {
        return(null);
    }
    d = obj_data(obj);
    return(strtab_string(obj, slink, rd32(d, soff + sym_idx * 24)));
}

fn resolve_definition_section(u64 obj, u64 sym_idx, u64* o_obj*o, u64* o_sec*o) -> u64 {
    u64 stab = find_symtab_sec(obj);
    u64 entsize = 0;
    u64 count = 0;
    u64 soff = 0;
    u64 slink = 0;
    u64 nsec = 0;
    u8* d = null;
    u64 symoff = 0;
    u64 bind = 0;
    u64 shndx = 0;
    if (stab == 18446744073709551615) {
        return(0);
    }
    entsize = sec_field(obj, stab, 56, 8);
    if (entsize == 0) {
        return(0);
    }
    count = sec_field(obj, stab, 32, 8) / entsize;
    if (sym_idx >= count) {
        return(0);
    }
    soff = sec_field(obj, stab, 24, 8);
    slink = sec_field(obj, stab, 40, 4);
    nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
    if (slink >= nsec) {
        return(0);
    }
    d = obj_data(obj);
    symoff = soff + sym_idx * 24;
    bind = (u64)d[symoff + 4] >> 4;
    shndx = rd16(d, symoff + 6);
    if (bind == 1 || bind == 2) {
        u8* nm = strtab_string(obj, slink, rd32(d, symoff));
        u64 g = globals_find(nm);
        if (g != 18446744073709551615) {
            u64 gsh = load_u64_at((u8*)sld:globals_ptr, g * 7 + 3);
            if (gsh != 0 && gsh != 65522) {
                o_obj = load_u64_at((u8*)sld:globals_ptr, g * 7 + 4);
                o_sec = gsh;
                return(1);
            }
        }
    }
    if (shndx != 0 && shndx != 65522) {
        o_obj = obj;
        o_sec = shndx;
        return(1);
    }
    return(0);
}

fn gc_sections2() {
    u64 queue = malloc(1024 * 8);
    u64 qcap = 1024;
    u64 qlen = 0;
    u64 g = 0;
    u64 obj = 0;
    u64 sec = 0;
    oprint("Performing section garbage collection (--gc-sections)...\n");
    sld:marked_len = 0;
    g = globals_find("_start");
    if (g != 18446744073709551615) {
        u64 go = load_u64_at((u8*)sld:globals_ptr, g * 7 + 4);
        u64 gs = load_u64_at((u8*)sld:globals_ptr, g * 7 + 3);
        if (marked_insert(go, gs) == 1) {
            store_u64_at((u8*)queue, qlen, go * 4294967296 + gs);
            qlen = qlen + 1;
        }
    }
    obj = 0;
    while (obj < sld:inputs_len) {
        u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
        sec = 0;
        while (sec < nsec) {
            u8* nm = get_section_name2(obj, sec);
            if (nm != null && (strcmp(nm, ".init_array") == 0 || strcmp(nm, ".fini_array") == 0 || strcmp(nm, ".preinit_array") == 0)) {
                if (marked_insert(obj, sec) == 1) {
                    if (qlen >= qcap) {
                        u64 nb = grow_arr((u8*)queue, qcap, qlen + 1, 8);
                        queue = (u64)nb;
                        qcap = qcap * 2;
                    }
                    store_u64_at((u8*)queue, qlen, obj * 4294967296 + sec);
                    qlen = qlen + 1;
                }
            }
            sec = sec + 1;
        }
        obj = obj + 1;
    }
    while (qlen > 0) {
        u64 pkd = 0;
        u64 o2 = 0;
        u64 s2 = 0;
        u64 nsec = 0;
        u8* d = null;
        u64 rs = 0;
        qlen = qlen - 1;
        pkd = load_u64_at((u8*)queue, qlen);
        o2 = pkd >> 32;
        s2 = pkd & 4294967295;
        d = obj_data(o2);
        nsec = load_u64_at((u8*)sld:inputs_ptr, o2 * 6 + 4);
        rs = 0;
        while (rs < nsec) {
            if (sec_field(o2, rs, 4, 4) == 4 && sec_field(o2, rs, 44, 4) == s2) {
                u64 entsize = sec_field(o2, rs, 56, 8);
                u64 count = 0;
                u64 soff = sec_field(o2, rs, 24, 8);
                u64 ssize = sec_field(o2, rs, 32, 8);
                u64 ri = 0;
                if (entsize != 0) {
                    count = ssize / entsize;
                }
                if (soff + count * 24 <= obj_len(o2)) {
                    while (ri < count) {
                        u64 sym_idx = rd64(d, soff + ri * 24 + 8) >> 32;
                        u64 do2 = 0;
                        u64 ds2 = 0;
                        if (resolve_definition_section(o2, sym_idx, do2*adr, ds2*adr) == 1) {
                            if (marked_insert(do2, ds2) == 1) {
                                if (qlen >= qcap) {
                                    u64 nb = grow_arr((u8*)queue, qcap, qlen + 1, 8);
                                    queue = (u64)nb;
                                    qcap = qcap * 2;
                                }
                                store_u64_at((u8*)queue, qlen, do2 * 4294967296 + ds2);
                                qlen = qlen + 1;
                            }
                        }
                        ri = ri + 1;
                    }
                }
            }
            rs = rs + 1;
        }
    }
    oprint("  GC complete. Kept ");
    oprint_num(sld:marked_len);
    oprint(" sections.\n");
}

fn skip_uleb128_2(u8* b, u64 p, u64 end) -> u64 {
    while (p < end) {
        u8 c = b[p];
        p = p + 1;
        if ((c & 128) == 0) {
            break;
        }
    }
    return(p);
}

fn read_uleb128_2(u8* b, u64 p, u64 end, u64* next_out*o) -> u64 {
    u64 result = 0;
    u64 shift = 0;
    while (p < end) {
        u8 c = b[p];
        p = p + 1;
        result = result | (((u64)(c & 127)) << shift);
        if ((c & 128) == 0) {
            break;
        }
        shift = shift + 7;
    }
    next_out = p;
    return(result);
}

fn enc_size2(u64 enc) -> u64 {
    u64 low = enc & 15;
    if (low == 0 || low == 1 || low == 4 || low == 11) {
        return(8);
    }
    if (low == 2 || low == 9) {
        return(2);
    }
    if (low == 3 || low == 10) {
        return(4);
    }
    return(4);
}

fn cie_push(u64 obj, u64 input_off, u8* bytes, u64 blen, u64 enc) {
    u64 idx = sld:cies_len;
    if (idx >= sld:cies_cap) {
        u64 nb = grow_arr((u8*)sld:cies_ptr, sld:cies_cap, idx + 1, 40);
        sld:cies_ptr = nb;
        sld:cies_cap = sld:cies_cap * 2;
        if (sld:cies_cap < idx + 1) {
            sld:cies_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:cies_ptr, idx * 5, obj);
    store_u64_at((u8*)sld:cies_ptr, idx * 5 + 1, input_off);
    store_u64_at((u8*)sld:cies_ptr, idx * 5 + 2, (u64)bytes);
    store_u64_at((u8*)sld:cies_ptr, idx * 5 + 3, blen);
    store_u64_at((u8*)sld:cies_ptr, idx * 5 + 4, enc);
    sld:cies_len = idx + 1;
}

fn fde_push(u64 input_off, u64 cie_off, u8* bytes, u64 blen, u64 pc_off, u64 obj, u64 sec) {
    u64 idx = sld:fdes_len;
    if (idx >= sld:fdes_cap) {
        u64 nb = grow_arr((u8*)sld:fdes_ptr, sld:fdes_cap, idx + 1, 56);
        sld:fdes_ptr = nb;
        sld:fdes_cap = sld:fdes_cap * 2;
        if (sld:fdes_cap < idx + 1) {
            sld:fdes_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:fdes_ptr, idx * 7, input_off);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 1, cie_off);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 2, (u64)bytes);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 3, blen);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 4, pc_off);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 5, obj);
    store_u64_at((u8*)sld:fdes_ptr, idx * 7 + 6, sec);
    sld:fdes_len = idx + 1;
}

fn parse_eh_frame2(u64 obj, u64 sec_idx) {
    u8* bytes = obj_data(obj);
    u64 sec_offset = sec_field(obj, sec_idx, 24, 8);
    u64 sec_size = sec_field(obj, sec_idx, 32, 8);
    u64 offset = sec_offset;
    u64 sec_end = sec_offset + sec_size;
    while (offset < sec_end) {
        u64 length = 0;
        u64 record_end = 0;
        u64 id = 0;
        if (offset + 4 > sec_end) {
            break;
        }
        length = rd32(bytes, offset);
        if (length == 0) {
            offset = offset + 4;
            continue;
        }
        record_end = offset + 4 + length;
        if (record_end > sec_end) {
            break;
        }
        id = rd32(bytes, offset + 4);
        if (id == 0) {
            u64 aug_off = offset + 8;
            u64 end = aug_off;
            u64 fde_enc = 27;
            u64 valid_utf8 = 1;
            u64 p = 0;
            while (end < record_end && bytes[end] != 0) {
                if (bytes[end] >= 128) {
                    valid_utf8 = 0;
                }
                end = end + 1;
            }
            if (valid_utf8 == 1) {
                p = end + 1;
                p = skip_uleb128_2(bytes, p, record_end);
                p = skip_uleb128_2(bytes, p, record_end);
                p = skip_uleb128_2(bytes, p, record_end);
                if (aug_off < end && bytes[aug_off] == 122) {
                    u64 aug_len = read_uleb128_2(bytes, p, record_end, p*adr);
                    p = load_u64_at(p*adr, 0);
                    u64 aug_ptr = p;
                    u64 aug_end = aug_ptr + aug_len;
                    u64 ci = aug_off + 1;
                    while (ci < end) {
                        u8 c = bytes[ci];
                        if (c == 82) {
                            if (aug_ptr < aug_end && aug_ptr < record_end) {
                                fde_enc = (u64)bytes[aug_ptr];
                            }
                            break;
                        }
                        if (c == 76) {
                            aug_ptr = aug_ptr + 1;
                        } else if (c == 80) {
                            if (aug_ptr < aug_end && aug_ptr < record_end) {
                                u64 penc = (u64)bytes[aug_ptr];
                                aug_ptr = aug_ptr + 1;
                                aug_ptr = aug_ptr + enc_size2(penc);
                            }
                        }
                        ci = ci + 1;
                    }
                }
            }
            cie_push(obj, offset - sec_offset, str_dup8(bytes + offset, record_end - offset), record_end - offset, fde_enc);
        } else {
            u64 cie_rel = (offset + 4) - id - sec_offset;
            fde_push(offset - sec_offset, cie_rel, str_dup8(bytes + offset, record_end - offset), record_end - offset, 8, obj, sec_idx);
        }
        offset = record_end;
    }
}

fn get_input_section_vaddr2(u64 obj, u64 sec, u64 offset, u64* addr_out*o) -> u64 {
    u64 oi = 0;
    while (oi < sld:outsecs_len) {
        u8* os = (u8*)sld:outsecs_ptr + oi * 144;
        if (load_u64_at(os, 10) == 1) {
            u8* ranges = (u8*)load_u64_at(os, 13);
            u64 nranges = load_u64_at(os, 14);
            u64 ri = 0;
            while (ri < nranges) {
                if (load_u64_at(ranges, ri * 5) == obj && load_u64_at(ranges, ri * 5 + 1) == sec) {
                    u64 istart = load_u64_at(ranges, ri * 5 + 2);
                    u64 iend = load_u64_at(ranges, ri * 5 + 3);
                    if (offset >= istart && offset < iend) {
                        addr_out = load_u64_at(os, 3) + load_u64_at(ranges, ri * 5 + 4) + (offset - istart);
                        return(1);
                    }
                }
                ri = ri + 1;
            }
        } else {
            u8* contribs = (u8*)load_u64_at(os, 7);
            u64 nc = load_u64_at(os, 8);
            u64 ci = 0;
            while (ci < nc) {
                if (load_u64_at(contribs, ci * 4) == obj && load_u64_at(contribs, ci * 4 + 1) == sec) {
                    addr_out = load_u64_at(os, 3) + load_u64_at(contribs, ci * 4 + 2) + offset;
                    return(1);
                }
                ci = ci + 1;
            }
        }
        oi = oi + 1;
    }
    return(0);
}

fn resolve_symbol_address2(u64 obj, u64 sym_idx, u64 addend_bits, u64* addr_out*o) -> u64 {
    u64 stab = find_symtab_sec(obj);
    u64 entsize = 0;
    u64 count = 0;
    u64 soff = 0;
    u64 slink = 0;
    u64 nsec = 0;
    u8* d = null;
    u64 symoff = 0;
    u64 bind = 0;
    u64 shndx = 0;
    u64 aval = 0;
    if (stab == 18446744073709551615) {
        return(0);
    }
    entsize = sec_field(obj, stab, 56, 8);
    if (entsize == 0) {
        return(0);
    }
    count = sec_field(obj, stab, 32, 8) / entsize;
    if (sym_idx >= count) {
        return(0);
    }
    soff = sec_field(obj, stab, 24, 8);
    slink = sec_field(obj, stab, 40, 4);
    nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
    if (slink >= nsec) {
        return(0);
    }
    d = obj_data(obj);
    symoff = soff + sym_idx * 24;
    bind = (u64)d[symoff + 4] >> 4;
    shndx = rd16(d, symoff + 6);
    if (bind == 1 || bind == 2) {
        u8* nm = strtab_string(obj, slink, rd32(d, symoff));
        u64 g = globals_find(nm);
        if (g != 18446744073709551615) {
            if (load_u64_at((u8*)sld:globals_ptr, g * 7 + 6) == 1) {
                addr_out = load_u64_at((u8*)sld:globals_ptr, g * 7 + 1);
                return(1);
            }
            aval = load_u64_at((u8*)sld:globals_ptr, g * 7 + 1) + addend_bits;
            return(get_input_section_vaddr2(load_u64_at((u8*)sld:globals_ptr, g * 7 + 4), load_u64_at((u8*)sld:globals_ptr, g * 7 + 3), aval, addr_out));
        }
        if (bind == 2) {
            addr_out = 0;
            return(1);
        }
    }
    if (shndx == 0) {
        return(0);
    }
    aval = rd64(d, symoff + 8) + addend_bits;
    return(get_input_section_vaddr2(obj, shndx, aval, addr_out));
}

fn get_global_vaddr2(u64 g, u64* addr_out*o) -> u64 {
    if (load_u64_at((u8*)sld:globals_ptr, g * 7 + 6) == 1) {
        addr_out = load_u64_at((u8*)sld:globals_ptr, g * 7 + 1);
        return(1);
    }
    return(get_input_section_vaddr2(load_u64_at((u8*)sld:globals_ptr, g * 7 + 4), load_u64_at((u8*)sld:globals_ptr, g * 7 + 3), load_u64_at((u8*)sld:globals_ptr, g * 7 + 1), addr_out));
}

fn resolve_fde_func(u64 fde_idx, u64* addr_out*o, u64* o_obj*o, u64* o_sec*o) -> u64 {
    u8* fde = (u8*)sld:fdes_ptr + fde_idx * 56;
    u64 fde_obj = load_u64_at(fde, 5);
    u64 fde_sec = load_u64_at(fde, 6);
    u64 nsec = load_u64_at((u8*)sld:inputs_ptr, fde_obj * 6 + 4);
    u64 rs = 0;
    u8* d = obj_data(fde_obj);
    while (rs < nsec) {
        if (sec_field(fde_obj, rs, 4, 4) == 4 && sec_field(fde_obj, rs, 44, 4) == fde_sec) {
            u64 entsize = sec_field(fde_obj, rs, 56, 8);
            u64 count = 0;
            u64 soff = sec_field(fde_obj, rs, 24, 8);
            u64 target = load_u64_at(fde, 0) + load_u64_at(fde, 4);
            u64 ri = 0;
            if (entsize != 0) {
                count = sec_field(fde_obj, rs, 32, 8) / entsize;
            }
            while (ri < count) {
                u64 roff = soff + ri * 24;
                if (rd64(d, roff) == target) {
                    u64 sym_idx = rd64(d, roff + 8) >> 32;
                    u64 addend = (u64)rd64(d, roff + 16);
                    u64 s = 0;
                    if (resolve_symbol_address2(fde_obj, sym_idx, addend, s*adr) == 0) {
                        return(0);
                    }
                    if (resolve_definition_section(fde_obj, sym_idx, o_obj*adr, o_sec*adr) == 0) {
                        return(0);
                    }
                    addr_out = s;
                    return(1);
                }
                ri = ri + 1;
            }
            return(0);
        }
        rs = rs + 1;
    }
    return(0);
}
// OutputSection stride 18: [name,type,flags,addr,offset,size,align,
//   contribs_ptr,contribs_len,contribs_cap,is_merge,pool_ptr,pool_len,
//   ranges_ptr,ranges_len,pool_cap,ranges_cap,0]
fn outsec_new(u8* name, u64 typ, u64 flags, u64 al) -> u64 {
    u64 idx = sld:outsecs_len;
    u8* os = null;
    u64 k = 0;
    if (idx >= sld:outsecs_cap) {
        u64 nb = grow_arr((u8*)sld:outsecs_ptr, sld:outsecs_cap, idx + 1, 144);
        sld:outsecs_ptr = nb;
        sld:outsecs_cap = sld:outsecs_cap * 2;
        if (sld:outsecs_cap < idx + 1) {
            sld:outsecs_cap = idx + 1;
        }
    }
    os = (u8*)sld:outsecs_ptr + idx * 144;
    while (k < 18) {
        store_u64_at(os, k, 0);
        k = k + 1;
    }
    store_u64_at(os, 0, (u64)name);
    store_u64_at(os, 1, typ);
    store_u64_at(os, 2, flags);
    store_u64_at(os, 6, al);
    store_u64_at(os, 7, (u64)malloc(4096));
    store_u64_at(os, 9, 512);
    store_u64_at(os, 11, (u64)malloc(8192));
    store_u64_at(os, 12, 0);
    store_u64_at(os, 13, (u64)malloc(8192));
    store_u64_at(os, 14, 0);
    store_u64_at(os, 15, 8192);
    store_u64_at(os, 16, 1024);
    sld:outsecs_len = idx + 1;
    return(idx);
}

fn outsec_at(u64 idx) -> u8* {
    return((u8*)sld:outsecs_ptr + idx * 144);
}

fn contrib_push(u64 os_idx, u64 obj, u64 sec, u64 off, u64 size) {
    u8* os = outsec_at(os_idx);
    u64 len = load_u64_at(os, 8);
    u64 cap = load_u64_at(os, 9);
    u8* contribs = (u8*)load_u64_at(os, 7);
    if (len >= cap) {
        u64 nb = grow_arr(contribs, cap, len + 1, 32);
        contribs = (u8*)nb;
        store_u64_at(os, 7, nb);
        store_u64_at(os, 9, cap * 2);
    }
    store_u64_at(contribs, len * 4, obj);
    store_u64_at(contribs, len * 4 + 1, sec);
    store_u64_at(contribs, len * 4 + 2, off);
    store_u64_at(contribs, len * 4 + 3, size);
    store_u64_at(os, 8, len + 1);
}

fn ranges_push2(u64 os_idx, u64 obj, u64 sec, u64 istart, u64 iend, u64 ostart) {
    u8* os = outsec_at(os_idx);
    u64 len = load_u64_at(os, 14);
    u64 cap = load_u64_at(os, 17);
    u8* ranges = (u8*)load_u64_at(os, 13);
    if (len >= cap) {
        u64 nb = grow_arr(ranges, cap, len + 1, 40);
        ranges = (u8*)nb;
        store_u64_at(os, 13, nb);
        store_u64_at(os, 17, cap * 2);
    }
    store_u64_at(ranges, len * 5, obj);
    store_u64_at(ranges, len * 5 + 1, sec);
    store_u64_at(ranges, len * 5 + 2, istart);
    store_u64_at(ranges, len * 5 + 3, iend);
    store_u64_at(ranges, len * 5 + 4, ostart);
    store_u64_at(os, 14, len + 1);
}

fn pool_append(u64 os_idx, u8* data, u64 len) {
    u8* os = outsec_at(os_idx);
    u64 cur = load_u64_at(os, 12);
    u64 cap = load_u64_at(os, 15);
    u8* pool = (u8*)load_u64_at(os, 11);
    if (cur + len > cap) {
        u64 nb = grow_arr(pool, cap, cur + len, 1);
        pool = (u8*)nb;
        store_u64_at(os, 11, nb);
        store_u64_at(os, 15, cap * 2);
        if (load_u64_at(os, 15) < cur + len) {
            store_u64_at(os, 15, cur + len);
        }
    }
    memcpy(pool + cur, data, len);
    store_u64_at(os, 12, cur + len);
}

fn find_outsec_by_name(u8* name) -> u64 {
    u64 i = 0;
    while (i < sld:outsecs_len) {
        u8* n = (u8*)load_u64_at(outsec_at(i), 0);
        if (strcmp(n, name) == 0) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn segments_push(u64 typ, u64 flags, u64 off, u64 vaddr, u64 filesz, u64 memsz, u64 al) {
    u64 idx = sld:segments_len;
    if (idx >= sld:segments_cap) {
        u64 nb = grow_arr((u8*)sld:segments_ptr, sld:segments_cap, idx + 1, 64);
        sld:segments_ptr = nb;
        sld:segments_cap = sld:segments_cap * 2;
        if (sld:segments_cap < idx + 1) {
            sld:segments_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:segments_ptr, idx * 8, typ);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 1, flags);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 2, off);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 3, vaddr);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 4, vaddr);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 5, filesz);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 6, memsz);
    store_u64_at((u8*)sld:segments_ptr, idx * 8 + 7, al);
    sld:segments_len = idx + 1;
}

fn got_contains(u8* name) -> u64 {
    u64 i = 0;
    while (i < sld:gotmap_len) {
        if (strcmp((u8*)load_u64_at((u8*)sld:gotmap_ptr, i * 2), name) == 0) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn got_push(u8* name) {
    u64 idx = sld:gotmap_len;
    if (idx >= sld:gotmap_cap) {
        u64 nb = grow_arr((u8*)sld:gotmap_ptr, sld:gotmap_cap, idx + 1, 16);
        sld:gotmap_ptr = nb;
        sld:gotmap_cap = sld:gotmap_cap * 2;
        if (sld:gotmap_cap < idx + 1) {
            sld:gotmap_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:gotmap_ptr, idx * 2, (u64)name);
    store_u64_at((u8*)sld:gotmap_ptr, idx * 2 + 1, idx * 8);
    sld:gotmap_len = idx + 1;
}

fn got_find(u8* name) -> u64 {
    u64 i = 0;
    while (i < sld:gotmap_len) {
        if (strcmp((u8*)load_u64_at((u8*)sld:gotmap_ptr, i * 2), name) == 0) {
            return(load_u64_at((u8*)sld:gotmap_ptr, i * 2 + 1));
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn tls_contains(u8* name) -> u64 {
    u64 i = 0;
    while (i < sld:tlsgot_len) {
        if (strcmp((u8*)load_u64_at((u8*)sld:tlsgot_ptr, i), name) == 0) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn tls_push(u8* name) {
    u64 idx = sld:tlsgot_len;
    if (idx >= sld:tlsgot_cap) {
        u64 nb = grow_arr((u8*)sld:tlsgot_ptr, sld:tlsgot_cap, idx + 1, 8);
        sld:tlsgot_ptr = nb;
        sld:tlsgot_cap = sld:tlsgot_cap * 2;
        if (sld:tlsgot_cap < idx + 1) {
            sld:tlsgot_cap = idx + 1;
        }
    }
    store_u64_at((u8*)sld:tlsgot_ptr, idx, (u64)name);
    sld:tlsgot_len = idx + 1;
}

fn define_linker_symbols2() {
    u64 ia = find_outsec_by_name(".init_array");
    u64 fa = find_outsec_by_name(".fini_array");
    u64 seg = 0;
    u64 rw = 18446744073709551615;
    if (ia != 18446744073709551615) {
        u8* os = outsec_at(ia);
        globals_insert(str_dup8("__init_array_start", 18), load_u64_at(os, 3), 0, 0, 0, 0, 1);
        globals_insert(str_dup8("__init_array_end", 16), load_u64_at(os, 3) + load_u64_at(os, 5), 0, 0, 0, 0, 1);
    } else {
        globals_insert(str_dup8("__init_array_start", 18), 0, 0, 0, 0, 0, 1);
        globals_insert(str_dup8("__init_array_end", 16), 0, 0, 0, 0, 0, 1);
    }
    if (fa != 18446744073709551615) {
        u8* os = outsec_at(fa);
        globals_insert(str_dup8("__fini_array_start", 18), load_u64_at(os, 3), 0, 0, 0, 0, 1);
        globals_insert(str_dup8("__fini_array_end", 16), load_u64_at(os, 3) + load_u64_at(os, 5), 0, 0, 0, 0, 1);
    } else {
        globals_insert(str_dup8("__fini_array_start", 18), 0, 0, 0, 0, 0, 1);
        globals_insert(str_dup8("__fini_array_end", 16), 0, 0, 0, 0, 0, 1);
    }
    while (seg < sld:segments_len) {
        if ((load_u64_at((u8*)sld:segments_ptr, seg * 8 + 1) & 2) != 0) {
            rw = seg;
            break;
        }
        seg = seg + 1;
    }
    if (rw != 18446744073709551615) {
        globals_insert(str_dup8("_edata", 6), load_u64_at((u8*)sld:segments_ptr, rw * 8 + 3) + load_u64_at((u8*)sld:segments_ptr, rw * 8 + 5), 0, 0, 0, 0, 1);
        globals_insert(str_dup8("_end", 4), load_u64_at((u8*)sld:segments_ptr, rw * 8 + 3) + load_u64_at((u8*)sld:segments_ptr, rw * 8 + 6), 0, 0, 0, 0, 1);
    } else {
        globals_insert(str_dup8("_edata", 6), 0, 0, 0, 0, 0, 1);
        globals_insert(str_dup8("_end", 4), 0, 0, 0, 0, 0, 1);
    }
}

fn compute_layout2() -> u64 {
    u64 kept_fdes_ptr = 0;
    u64 kept_fdes_len = 0;
    u64 kept_fdes_cap = 0;
    u64 kept_cies_ptr = 0;
    u64 kept_cies_len = 0;
    u64 kept_cies_cap = 0;
    u64 fde_idx = 0;
    u64 ci = 0;
    u64 faddr = 0;
    u64 fdo = 0;
    u64 fds = 0;
    u64 used = 0;
    u64 fi2 = 0;
    u64 cobj = 0;
    u64 coffv = 0;
    u64 gi = 0;
    u64 oi = 0;
    u8* os = null;
    u64 seen_ptr = 0;
    u64 seen_len = 0;
    u64 seen_cap = 0;
    u64 tdata = 0;
    u64 tbss = 0;
    u64 tls_off = 0;
    u64 tls_vaddr = 0;
    u64 tls_filesz = 0;
    u64 tls_memsz = 0;
    u64 tls_align = 0;
    u64 ehdr_idx = 0;
    u64 sort_a = 0;
    u64 a = 0;
    u64 b = 0;
    u8* cursec = null;
    u64 curkey = 0;
    u64 o = 0;
    u64 t = 0;
    u64 w = 0;
    u8* prev = null;
    u64 pkey = 0;
    u8* dstsec = null;
    u64 n = 0;
    u64 sort_b = 0;
    u8* cursec = null;
    u64 curkey = 0;
    u64 sort_o = 0;
    u64 sort_t = 0;
    u64 sort_w = 0;
    u64 sw[18];
    u8* nm3 = null;
    u64 nl3 = 0;
    u64 kk3 = 0;
    u8 nb3[32];
    u64 ol3 = 0;
    u64 obj = 0;
    u64 sec = 0;
    u64 i = 0;
    u64 eh_size = 0;
    u64 common_size = 0;
    u64 common_align = 1;
    u8* coff = malloc(8192);
    u64 ncoff = 0;
    u64* grouped = malloc(4096 * 32);
    u64 ngrouped = 0;
    u64 grouped_cap = 4096;
    u64 cur_off = 4096;
    u64 cur_vaddr = 4198400;
    u64 rx_end_off = 0;
    u64 rx_end_vaddr = 0;
    u64 rw_start_off = 0;
    u64 rw_start_vaddr = 0;
    u64 rw_end_off = 0;
    u64 rw_end_vaddr = 0;
    u64 transitioned = 0;
    u64 common_start_in_bss = 0;
    gc_sections2();
    oprint("Computing output sections layout...\n");
    obj = 0;
    while (obj < sld:inputs_len) {
        u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
        sec = 0;
        while (sec < nsec) {
            u8* nm = get_section_name2(obj, sec);
            if (nm != null && strcmp(nm, ".eh_frame") == 0) {
                parse_eh_frame2(obj, sec);
            }
            sec = sec + 1;
        }
        obj = obj + 1;
    }
    kept_fdes_ptr = malloc(4096 * 56);
    kept_fdes_len = 0;
    kept_fdes_cap = 4096;
    kept_cies_ptr = malloc(4096 * 40);
    kept_cies_len = 0;
    kept_cies_cap = 4096;
    fde_idx = 0;
    ci = 0;
        while (fde_idx < sld:fdes_len) {
            faddr = 0;
            fdo = 0;
            fds = 0;
            if (resolve_fde_func(fde_idx, faddr*adr, fdo*adr, fds*adr) == 1 && marked_contains(fdo, fds) == 1) {
                u8* src = (u8*)sld:fdes_ptr + fde_idx * 56;
                u8* dst = (u8*)kept_fdes_ptr + kept_fdes_len * 56;
                memcpy(dst, src, 56);
                kept_fdes_len = kept_fdes_len + 1;
                if (kept_fdes_len >= kept_fdes_cap) {
                    u64 nb = grow_arr((u8*)kept_fdes_ptr, kept_fdes_cap, kept_fdes_len + 1, 56);
                    kept_fdes_ptr = nb;
                    kept_fdes_cap = kept_fdes_cap * 2;
                }
            }
            fde_idx = fde_idx + 1;
        }
        ci = 0;
        while (ci < sld:cies_len) {
            cobj = load_u64_at((u8*)sld:cies_ptr, ci * 5);
            coffv = load_u64_at((u8*)sld:cies_ptr, ci * 5 + 1);
            used = 0;
            fi2 = 0;
            while (fi2 < kept_fdes_len) {
                u8* fde = (u8*)kept_fdes_ptr + fi2 * 56;
                if (load_u64_at(fde, 5) == cobj && load_u64_at(fde, 1) == coffv) {
                    used = 1;
                    break;
                }
                fi2 = fi2 + 1;
            }
            if (used == 1) {
                memcpy((u8*)kept_cies_ptr + kept_cies_len * 40, (u8*)sld:cies_ptr + ci * 40, 40);
                kept_cies_len = kept_cies_len + 1;
                if (kept_cies_len >= kept_cies_cap) {
                    u64 nb = grow_arr((u8*)kept_cies_ptr, kept_cies_cap, kept_cies_len + 1, 40);
                    kept_cies_ptr = nb;
                    kept_cies_cap = kept_cies_cap * 2;
                }
            }
            ci = ci + 1;
        }
        sld:cies_ptr = kept_cies_ptr;
        sld:cies_len = kept_cies_len;
        sld:cies_cap = kept_cies_cap;
        sld:fdes_ptr = kept_fdes_ptr;
        sld:fdes_len = kept_fdes_len;
        sld:fdes_cap = kept_fdes_cap;
    i = 0;
    while (i < sld:cies_len) {
        eh_size = eh_size + load_u64_at((u8*)sld:cies_ptr, i * 5 + 3);
        i = i + 1;
    }
    i = 0;
    while (i < sld:fdes_len) {
        eh_size = eh_size + load_u64_at((u8*)sld:fdes_ptr, i * 7 + 3);
        i = i + 1;
    }
    eh_size = eh_size + 4;
    i = 0;
    while (i < sld:globals_len) {
        if (load_u64_at((u8*)sld:globals_ptr, i * 7 + 3) == 65522) {
            u64 al = load_u64_at((u8*)sld:globals_ptr, i * 7 + 1);
            u64 sz = load_u64_at((u8*)sld:globals_ptr, i * 7 + 2);
            u64 nm = load_u64_at((u8*)sld:globals_ptr, i * 7);
            if (al > common_align) {
                common_align = al;
            }
            common_size = align_up2(common_size, al);
            if (ncoff >= 1024) {
                u64 nb = grow_arr((u8*)coff, 1024, ncoff + 1, 16);
                coff = (u8*)nb;
            }
            store_u64_at(coff, ncoff * 2, nm);
            store_u64_at(coff, ncoff * 2 + 1, common_size);
            ncoff = ncoff + 1;
            common_size = common_size + sz;
        }
        i = i + 1;
    }
    sld:gotmap_len = 0;
    sld:tlsgot_len = 0;
    obj = 0;
    while (obj < sld:inputs_len) {
        u8* d = obj_data(obj);
        u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
        sec = 0;
        while (sec < nsec) {
            if (sec_field(obj, sec, 4, 4) == 4) {
                u64 target = sec_field(obj, sec, 44, 4);
                if (marked_contains(obj, target) == 1) {
                    u64 entsize = sec_field(obj, sec, 56, 8);
                    u64 count = 0;
                    u64 soff = sec_field(obj, sec, 24, 8);
                    u64 ssize = sec_field(obj, sec, 32, 8);
                    u64 ri = 0;
                    if (entsize != 0) {
                        count = ssize / entsize;
                    }
                    if (soff + count * 24 <= obj_len(obj)) {
                        while (ri < count) {
                            u64 rinfo = rd64(d, soff + ri * 24 + 8);
                            u64 rtype = rinfo & 4294967295;
                            if (rtype == 9 || rtype == 41 || rtype == 42 || rtype == 22) {
                                u8* nm = get_symbol_name2(obj, rinfo >> 32);
                                if (nm != null) {
                                    if (got_contains(nm) == 0) {
                                        got_push(str_dup8(nm, strlen(nm)));
                                    }
                                    if (rtype == 22 && tls_contains(nm) == 0) {
                                        tls_push(str_dup8(nm, strlen(nm)));
                                    }
                                }
                            }
                            ri = ri + 1;
                        }
                    }
                }
            }
            sec = sec + 1;
        }
        obj = obj + 1;
    }
    obj = 0;
    while (obj < sld:inputs_len) {
        u64 nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
        sec = 0;
        while (sec < nsec) {
            if (marked_contains(obj, sec) == 1) {
                u8* nm = get_section_name2(obj, sec);

                if (nm != null && strcmp(nm, ".eh_frame") != 0) {
                    if ((sec_field(obj, sec, 8, 8) & 2) != 0) {
                        u64 gi = 0;
                        u64 found = 18446744073709551615;
                        while (gi < ngrouped) {
                            if (strcmp((u8*)load_u64_at((u8*)grouped, gi * 4), nm) == 0) {
                                found = gi;
                                break;
                            }
                            gi = gi + 1;
                        }
                        if (found == 18446744073709551615) {
                            found = ngrouped;
                            if (ngrouped >= grouped_cap) {
                                u64 nb = grow_arr((u8*)grouped, grouped_cap, ngrouped + 1, 32);
                                grouped = (u8*)nb;
                                grouped_cap = grouped_cap * 2;
                            }
                            store_u64_at((u8*)grouped, ngrouped * 4, (u64)str_dup8(nm, strlen(nm)));
                            store_u64_at((u8*)grouped, ngrouped * 4 + 1, sec_field(obj, sec, 4, 4));
                            store_u64_at((u8*)grouped, ngrouped * 4 + 2, sec_field(obj, sec, 8, 8));
                            store_u64_at((u8*)grouped, ngrouped * 4 + 3, 1);
                            ngrouped = ngrouped + 1;
                        }
                        if (sec_field(obj, sec, 48, 8) > load_u64_at((u8*)grouped, found * 4 + 3)) {
                            store_u64_at((u8*)grouped, found * 4 + 3, sec_field(obj, sec, 48, 8));
                        }
                    }
                }
            }
            sec = sec + 1;
        }
        obj = obj + 1;
    }
    if (common_size > 0) {
        u64 gi = 0;
        u64 found = 18446744073709551615;
        while (gi < ngrouped) {
            if (strcmp((u8*)load_u64_at((u8*)grouped, gi * 4), ".bss") == 0) {
                found = gi;
                break;
            }
            gi = gi + 1;
        }
        if (found == 18446744073709551615) {
            found = ngrouped;
            if (ngrouped >= grouped_cap) {
                u64 nb = grow_arr((u8*)grouped, grouped_cap, ngrouped + 1, 32);
                grouped = (u8*)nb;
                grouped_cap = grouped_cap * 2;
            }
            store_u64_at((u8*)grouped, ngrouped * 4, (u64)str_dup8(".bss", 4));
            store_u64_at((u8*)grouped, ngrouped * 4 + 1, 8);
            store_u64_at((u8*)grouped, ngrouped * 4 + 2, 3);
            store_u64_at((u8*)grouped, ngrouped * 4 + 3, 1);
            ngrouped = ngrouped + 1;
        }
        if (common_align > load_u64_at((u8*)grouped, found * 4 + 3)) {
            store_u64_at((u8*)grouped, found * 4 + 3, common_align);
        }
    }
    sld:outsecs_len = 0;
    gi = 0;
    while (gi < ngrouped) {
        u8* gname = (u8*)load_u64_at((u8*)grouped, gi * 4);
            u64 gtype = load_u64_at((u8*)grouped, gi * 4 + 1);
            u64 gflags = load_u64_at((u8*)grouped, gi * 4 + 2);
            u64 galign = load_u64_at((u8*)grouped, gi * 4 + 3);
            u64 oi = outsec_new(gname, gtype, gflags, galign);
            u8* os = outsec_at(oi);
            if ((gflags & 16) != 0 && (gflags & 32) != 0) {
                store_u64_at(os, 10, 1);
            } else {
                u64 sec_size = 0;
                u64 o2 = 0;
                while (o2 < sld:inputs_len) {
                    u64 nsec2 = load_u64_at((u8*)sld:inputs_ptr, o2 * 6 + 4);
                    u64 s2 = 0;
                    while (s2 < nsec2) {
                        if (marked_contains(o2, s2) == 1 && (sec_field(o2, s2, 8, 8) & 2) != 0) {
                            u8* nm2 = get_section_name2(o2, s2);
                            if (nm2 != null && strcmp(nm2, gname) == 0) {
                                u64 al = sec_field(o2, s2, 48, 8);
                                if (al > 1) {
                                    sec_size = align_up2(sec_size, al);
                                }
                                contrib_push(oi, o2, s2, sec_size, sec_field(o2, s2, 32, 8));
                                sec_size = sec_size + sec_field(o2, s2, 32, 8);
                            }
                        }
                        s2 = s2 + 1;
                    }
                    o2 = o2 + 1;
                }
                if (strcmp(gname, ".bss") == 0 && common_size > 0) {
                    common_start_in_bss = align_up2(sec_size, common_align);
                    sec_size = common_start_in_bss + common_size;
                }
                store_u64_at(os, 5, sec_size);
            }
        gi = gi + 1;
    }
    oi = 0;
        while (oi < sld:outsecs_len) {
            u8* os = outsec_at(oi);
            if (load_u64_at(os, 10) == 1) {
                u8* oname = (u8*)load_u64_at(os, 0);
                u8* seen_ptr = malloc(65536);
                u64 seen_len = 0;
                u64 seen_cap = 8192;
                u64 o2 = 0;
                while (o2 < sld:inputs_len) {
                    u8* d = obj_data(o2);
                    u64 nsec2 = load_u64_at((u8*)sld:inputs_ptr, o2 * 6 + 4);
                    u64 s2 = 0;
                    while (s2 < nsec2) {
                        if (marked_contains(o2, s2) == 1) {
                            u64 fl2 = sec_field(o2, s2, 8, 8);
                            if ((fl2 & 16) != 0 && (fl2 & 32) != 0) {
                                u8* nm2 = get_section_name2(o2, s2);
                                if (nm2 != null && strcmp(nm2, oname) == 0) {
                                    u64 soff = sec_field(o2, s2, 24, 8);
                                    u64 ssize = sec_field(o2, s2, 32, 8);
                                    u64 start = soff;
                                    u64 end_limit = soff + ssize;
                                    while (start < end_limit) {
                                        u64 end = start;
                                        while (end < end_limit && d[end] != 0) {
                                            end = end + 1;
                                        }
                                        if (end < end_limit) {
                                            u64 slenb = end - start + 1;
                                            u64 found_off = 18446744073709551615;
                                            u64 si2 = 0;
                                            while (si2 < seen_len) {
                                                u8* sb = (u8*)load_u64_at(seen_ptr, si2 * 3);
                                                u64 sl = load_u64_at(seen_ptr, si2 * 3 + 1);
                                                if (sl == slenb && memcmp(sb, d + start, slenb) == 0) {
                                                    found_off = load_u64_at(seen_ptr, si2 * 3 + 2);
                                                    break;
                                                }
                                                si2 = si2 + 1;
                                            }
                                            if (found_off == 18446744073709551615) {
                                                found_off = load_u64_at(os, 12);
                                                pool_append(oi, d + start, slenb);
                                                if (seen_len >= seen_cap) {
                                                    u64 nb = grow_arr(seen_ptr, seen_cap, seen_len + 1, 24);
                                                    seen_ptr = (u8*)nb;
                                                    seen_cap = seen_cap * 2;
                                                }
                                                store_u64_at(seen_ptr, seen_len * 3, (u64)str_dup8(d + start, slenb));
                                                store_u64_at(seen_ptr, seen_len * 3 + 1, slenb);
                                                store_u64_at(seen_ptr, seen_len * 3 + 2, found_off);
                                                seen_len = seen_len + 1;
                                            }
                                            ranges_push2(oi, o2, s2, start - soff, end - soff + 1, found_off);
                                        }
                                        start = end + 1;
                                    }
                                }
                            }
                        }
                        s2 = s2 + 1;
                    }
                    o2 = o2 + 1;
                }
                store_u64_at(os, 5, load_u64_at(os, 12));
            }
            oi = oi + 1;
        }
    if (eh_size > 4) {
        outsec_new(str_dup8(".eh_frame", 9), 1, 2, 8);
        outsec_new(str_dup8(".eh_frame_hdr", 13), 1, 2, 4);
        store_u64_at(outsec_at(sld:outsecs_len - 2), 5, eh_size);
        store_u64_at(outsec_at(sld:outsecs_len - 1), 5, 12 + sld:fdes_len * 8);
    }
    if (sld:gotmap_len > 0) {
        u64 gi2 = outsec_new(str_dup8(".got", 4), 1, 3, 8);
        store_u64_at(outsec_at(gi2), 5, sld:gotmap_len * 8);
    }
    a = 1;
    b = 0;
    while (a < sld:outsecs_len) {
        cursec = outsec_at(a);
        curkey = 0;
        o = 0;
        n = 0;
        t = 0;
        w = 0;
            if ((load_u64_at(cursec, 2) & 1) != 0) {
                curkey = 1;
            }
            o = a;
            b = 0;
            while (b < 18) {
                sw[b] = load_u64_at(cursec, b);
                b = b + 1;
            }
            while (o > 0) {
                prev = outsec_at(o - 1);
                pkey = 0;
                if ((load_u64_at(prev, 2) & 1) != 0) {
                    pkey = 1;
                }
                if (pkey <= curkey) {
                    break;
                }
                t = 0;
                while (t < 18) {
                    store_u64_at(outsec_at(o), t, load_u64_at(prev, t));
                    t = t + 1;
                }
                o = o - 1;
            }
            if (o != a) {
                dstsec = outsec_at(o);
                w = 0;
                while (w < 18) {
                    store_u64_at(dstsec, w, sw[w]);
                    w = w + 1;
                }
            }
            n = n;
            a = a + 1;
        }
    rx_end_off = cur_off;
    rx_end_vaddr = cur_vaddr;
    i = 0;
    while (i < sld:outsecs_len) {
        u8* os = outsec_at(i);
        u64 sz = load_u64_at(os, 5);
        if (sz != 0) {
            u64 is_rw = 0;
            u64 al = 0;
            if ((load_u64_at(os, 2) & 1) != 0) {
                is_rw = 1;
            }
            if (is_rw == 1 && transitioned == 0) {
                rx_end_off = cur_off;
                rx_end_vaddr = cur_vaddr;
                cur_off = align_up2(cur_off, 4096);
                cur_vaddr = align_up2(cur_vaddr, 4096);
                rw_start_off = cur_off;
                rw_start_vaddr = cur_vaddr;
                transitioned = 1;
            }
            al = load_u64_at(os, 6);
            if (al > 1) {
                cur_off = align_up2(cur_off, al);
                cur_vaddr = align_up2(cur_vaddr, al);
            }
            store_u64_at(os, 4, cur_off);
            store_u64_at(os, 3, cur_vaddr);
            if (load_u64_at(os, 1) == 8) {
                cur_vaddr = cur_vaddr + sz;
            } else {
                cur_off = cur_off + sz;
                cur_vaddr = cur_vaddr + sz;
            }
            oprint("  Section ");
            nm3 = (u8*)load_u64_at(os, 0);
            nl3 = strlen(nm3);
            kk3 = 0;
            oprint(nm3);
            while (kk3 + nl3 < 15) {
                oprint(" ");
                kk3 = kk3 + 1;
            }
            oprint(": offset=0x");
            oprint_hex8(load_u64_at(os, 4));
            oprint(", vaddr=0x");
            oprint_hex8(load_u64_at(os, 3));
            oprint(", size=");
            utoa(sz, nb3*adr);
            ol3 = strlen(nb3*adr);
            kk3 = 0;
            while (kk3 + ol3 < 6) {
                oprint(" ");
                kk3 = kk3 + 1;
            }
            oprint(nb3*adr);
            oprint(" bytes\n");
        }
        i = i + 1;
    }
    if (transitioned == 0) {
        rx_end_off = cur_off;
        rx_end_vaddr = cur_vaddr;
    } else {
        rw_end_off = cur_off;
        rw_end_vaddr = cur_vaddr;
    }
    sld:segments_len = 0;
    segments_push(1, 5, 0, 4194304, rx_end_off, rx_end_vaddr - 4194304, 4096);
    if (transitioned == 1) {
        segments_push(1, 6, rw_start_off, rw_start_vaddr, rw_end_off - rw_start_off, rw_end_vaddr - rw_start_vaddr, 4096);
    }
    tdata = find_outsec_by_name(".tdata");
    tbss = find_outsec_by_name(".tbss");
        if (tdata != 18446744073709551615 || tbss != 18446744073709551615) {
            tls_off = 0;
            tls_vaddr = 0;
            tls_filesz = 0;
            tls_memsz = 0;
            tls_align = 1;
            if (tdata != 18446744073709551615) {
                u8* os = outsec_at(tdata);
                tls_off = load_u64_at(os, 4);
                tls_vaddr = load_u64_at(os, 3);
                tls_filesz = load_u64_at(os, 5);
                tls_memsz = load_u64_at(os, 5);
                tls_align = load_u64_at(os, 6);
            }
            if (tbss != 18446744073709551615) {
                u8* os = outsec_at(tbss);
                if (tls_vaddr == 0) {
                    tls_off = load_u64_at(os, 4);
                    tls_vaddr = load_u64_at(os, 3);
                }
                tls_memsz = tls_memsz + load_u64_at(os, 5);
                if (load_u64_at(os, 6) > tls_align) {
                    tls_align = load_u64_at(os, 6);
                }
            }
            segments_push(7, 4, tls_off, tls_vaddr, tls_filesz, tls_memsz, tls_align);
        }
    ehdr_idx = find_outsec_by_name(".eh_frame_hdr");
        if (ehdr_idx != 18446744073709551615) {
            u8* os = outsec_at(ehdr_idx);
            segments_push(1685382480, 4, load_u64_at(os, 4), load_u64_at(os, 3), load_u64_at(os, 5), load_u64_at(os, 5), load_u64_at(os, 6));
        }
    segments_push(1685382481, 6, 0, 0, 0, 0, 8);
    if (common_size > 0) {
        u64 bss = find_outsec_by_name(".bss");
        if (bss != 18446744073709551615) {
            u64 base_addr = load_u64_at(outsec_at(bss), 3) + common_start_in_bss;
            u64 ci2 = 0;
            while (ci2 < ncoff) {
                u8* cnm = (u8*)load_u64_at(coff, ci2 * 2);
                u64 coffv = load_u64_at(coff, ci2 * 2 + 1);
                u64 g = globals_find(cnm);
                if (g != 18446744073709551615) {
                    store_u64_at((u8*)sld:globals_ptr, g * 7 + 1, base_addr + coffv);
                    store_u64_at((u8*)sld:globals_ptr, g * 7 + 6, 1);
                }
                ci2 = ci2 + 1;
            }
        }
    }
    define_linker_symbols2();
    return(1);
}

fn write_output2() -> u64 {
    u64 total = 4096;
    u64 i = 0;
    u8* img = null;
    u64 entry = 0;
    u64 g = 0;
    u64 fd = 0;
    u64 wr = 0;
    u64 z = 0;
    u64 eh_sec = 0;
    u64 eh_hdr_sec = 0;
    u8* ehb = null;
    u64 ehlen = 0;
    u8* cmap_obj = null;
    u8* cmap_off = null;
    u8* cmap_out = null;
    u64 ncmap = 0;
    u8* fde_table_ptr = null;
    u64 nfde_table = 0;
    u8* eh_os = null;
    u8* hdr_os = null;
    u64 ci = 0;
    u64 fi = 0;
    u8* fde = null;
    u64 fde_out = 0;
    u8* fbytes = null;
    u64 func_addr = 0;
    u64 cio = 0;
    u64 cie_out = 0;
    u64 enc = 27;
    u64 kk = 0;
    u64 do2 = 0;
    u64 ds2 = 0;
    u64 pc_begin_vaddr = 0;
    u64 rel_val = 0;
    u64 low = 0;
    u64 poff = 0;
    u8* hdr = null;
    u64 hlen = 0;
    u64 a2 = 0;
    u64 b2 = 0;
    u64 curf = 0;
    u64 curd = 0;
    u64 gotsec_idx = 0;
    u8* gos = null;
    u64 gi = 0;
    u8* gnm = null;
    u64 goff = 0;
    u64 resolved = 0;
    u64 gg = 0;
    u64 av = 0;
    u64 si2 = 0;
    u64 obj = 0;
    u8* os = null;
    u8* dd = null;
    u64 nsec = 0;
    u64 sec = 0;
    u64 entsize = 0;
    u64 count = 0;
    u64 soff = 0;
    u64 ssize = 0;
    u64 target = 0;
    u64 tvaddr = 0;
    u64 oi = 0;
    u64 coff2 = 0;
    u64 k2 = 0;
    u64 ri = 0;
    u64 contribs = 0;
    u64 nc = 0;
    u64 ci2 = 0;
    u64 cobj = 0;
    u64 csec = 0;
    u64 doff = 0;
    u64 csize = 0;
    u64 roff = 0;
    u64 r_offset = 0;
    u64 r_info = 0;
    u64 r_addend = 0;
    u64 rtype = 0;
    u64 sym_idx = 0;
    u64 pp = 0;
    u64 dest = 0;
    u64 sval = 0;
    u64 sok = 0;
    u8* nm = null;
    u64 tls_end = 0;
    oprint("Writing output file and applying relocations...\n");
    i = 0;
    while (i < sld:segments_len) {
        u64 end = load_u64_at((u8*)sld:segments_ptr, i * 8 + 2) + load_u64_at((u8*)sld:segments_ptr, i * 8 + 5);
        if (end > total) {
            total = end;
        }
        i = i + 1;
    }
    fd = sys_open("a.out", 578, 438);
    if (syscall_error(fd) == 1) {
        u8 eb[160];
        io_err_str(0 - fd, eb*adr);
        set_err("Failed to create output file: ");
        append_err(eb*adr);
        return(0);
    }
    wr = sys_ftruncate(fd, total);
    if (syscall_error(wr) == 1) {
        u8 eb[160];
        io_err_str(0 - wr, eb*adr);
        set_err("Failed to set output file size: ");
        append_err(eb*adr);
        sys_close(fd);
        return(0);
    }
    img = malloc(total + 16);
    if (img == null) {
        set_err("Failed to create output file: Cannot allocate memory (os error 12)");
        return(0);
    }
    z = 0;
    while (z < total) {
        img[z] = 0;
        z = z + 1;
    }
    sld:img = (u64)img;
    sld:img_len = total;
    img[0] = 127;
    img[1] = 69;
    img[2] = 76;
    img[3] = 70;
    img[4] = 2;
    img[5] = 1;
    img[6] = 1;
    img[7] = 0;
    wr16(img, 16, 2);
    wr16(img, 18, 62);
    wr32(img, 20, 1);
    wr64(img, 32, 64);
    wr64(img, 40, 0);
    wr32(img, 44, 0);
    wr16(img, 52, 64);
    wr16(img, 54, 56);
    wr16(img, 56, sld:segments_len);
    wr16(img, 58, 64);
    wr16(img, 60, 0);
    wr16(img, 62, 0);
    entry = 0;
    g = globals_find("_start");
    if (g != 18446744073709551615) {
        u64 av = 0;
        if (get_global_vaddr2(g, av*adr) == 1) {
            entry = av;
        }
    }
    if (entry == 0) {
        u64 tsec = find_outsec_by_name(".text");
        if (tsec != 18446744073709551615) {
            entry = load_u64_at(outsec_at(tsec), 3);
        } else {
            set_err("Could not find `_start` or `.text` to set entry point");
            return(0);
        }
    }
    wr64(img, 24, entry);
    i = 0;
    while (i < sld:segments_len) {
        u64 po = 64 + i * 56;
        u8* seg = (u8*)sld:segments_ptr + i * 64;
        wr32(img, po, load_u64_at(seg, 0));
        wr32(img, po + 4, load_u64_at(seg, 1));
        wr64(img, po + 8, load_u64_at(seg, 2));
        wr64(img, po + 16, load_u64_at(seg, 3));
        wr64(img, po + 24, load_u64_at(seg, 4));
        wr64(img, po + 32, load_u64_at(seg, 5));
        wr64(img, po + 40, load_u64_at(seg, 6));
        wr64(img, po + 48, load_u64_at(seg, 7));
        i = i + 1;
    }
    i = 0;
    while (i < sld:outsecs_len) {
        u8* os = outsec_at(i);
        u64 sz = load_u64_at(os, 5);
        if (sz != 0 && load_u64_at(os, 1) != 8) {
            u8* oname = (u8*)load_u64_at(os, 0);
            if (strcmp(oname, ".eh_frame") != 0 && strcmp(oname, ".eh_frame_hdr") != 0) {
                if (load_u64_at(os, 10) == 1) {
                    u64 doff = load_u64_at(os, 4);
                    u64 plen = load_u64_at(os, 12);
                    if (doff + plen <= total) {
                        memcpy(img + doff, (u8*)load_u64_at(os, 11), plen);
                    }
                } else {
                    u8* contribs = (u8*)load_u64_at(os, 7);
                    u64 nc = load_u64_at(os, 8);
                    u64 ci = 0;
                    while (ci < nc) {
                        u64 cobj = load_u64_at(contribs, ci * 4);
                        u64 csec = load_u64_at(contribs, ci * 4 + 1);
                        u64 coff2 = load_u64_at(contribs, ci * 4 + 2);
                        u64 csize = load_u64_at(contribs, ci * 4 + 3);
                        u64 soff = sec_field(cobj, csec, 24, 8);
                        u64 doff = load_u64_at(os, 4) + coff2;
                        if (doff + csize <= total && soff + csize <= obj_len(cobj)) {
                            memcpy(img + doff, obj_data(cobj) + soff, csize);
                        }
                        ci = ci + 1;
                    }
                }
            }
        }
        i = i + 1;
    }
    eh_sec = find_outsec_by_name(".eh_frame");
    eh_hdr_sec = find_outsec_by_name(".eh_frame_hdr");
        if (eh_sec != 18446744073709551615 && eh_hdr_sec != 18446744073709551615) {
            u8* ehb = malloc(1048576);
            u64 ehlen = 0;
            u64 cmap_obj = malloc(65536);
            u64 cmap_off = malloc(65536);
            u64 cmap_out = malloc(65536);
            u64 ncmap = 0;
            u64 fde_table_ptr = malloc(65536);
            u64 nfde_table = 0;
            u8* eh_os = outsec_at(eh_sec);
            u8* hdr_os = outsec_at(eh_hdr_sec);
            u64 ci = 0;
            while (ci < sld:cies_len) {
                store_u64_at(cmap_obj, ncmap, load_u64_at((u8*)sld:cies_ptr, ci * 5));
                store_u64_at(cmap_off, ncmap, load_u64_at((u8*)sld:cies_ptr, ci * 5 + 1));
                store_u64_at(cmap_out, ncmap, ehlen);
                ncmap = ncmap + 1;
                memcpy(ehb + ehlen, (u8*)load_u64_at((u8*)sld:cies_ptr, ci * 5 + 2), load_u64_at((u8*)sld:cies_ptr, ci * 5 + 3));
                ehlen = ehlen + load_u64_at((u8*)sld:cies_ptr, ci * 5 + 3);
                ci = ci + 1;
            }
            fi = 0;
            while (fi < sld:fdes_len) {
                    u8* fde = (u8*)sld:fdes_ptr + fi * 56;
                    u64 fde_out = ehlen;
                    u8* fbytes = malloc(load_u64_at(fde, 3) + 16);
                    u64 func_addr = 0;
                    u64 cio = 0;
                    u64 cie_out = 0;
                    u64 enc = 27;
                    u64 kk = 0;
                    u64 do2 = 0;
                    u64 ds2 = 0;
                    memcpy(fbytes, (u8*)load_u64_at(fde, 2), load_u64_at(fde, 3));
                    if (resolve_fde_func(fi, func_addr*adr, do2*adr, ds2*adr) == 0) {
                        func_addr = 0;
                    }
                    cio = load_u64_at(fde, 1);
                    kk = 0;
                    while (kk < ncmap) {
                        if (load_u64_at(cmap_obj, kk) == load_u64_at(fde, 5) && load_u64_at(cmap_off, kk) == cio) {
                            cie_out = load_u64_at(cmap_out, kk);
                            break;
                        }
                        kk = kk + 1;
                    }
                    wr32(fbytes, 4, (fde_out + 4) - cie_out);
                    kk = 0;
                    while (kk < sld:cies_len) {
                        if (load_u64_at((u8*)sld:cies_ptr, kk * 5) == load_u64_at(fde, 5) && load_u64_at((u8*)sld:cies_ptr, kk * 5 + 1) == cio) {
                            enc = load_u64_at((u8*)sld:cies_ptr, kk * 5 + 4);
                            break;
                        }
                        kk = kk + 1;
                    }
                    pc_begin_vaddr = load_u64_at(eh_os, 3) + fde_out + load_u64_at(fde, 4);
                    rel_val = func_addr - pc_begin_vaddr;
                    low = enc & 15;
                    poff = load_u64_at(fde, 4);
                        if (low == 2) {
                            wr16(fbytes, poff, rel_val & 65535);
                        } else if (low == 4 || low == 11) {
                            wr64(fbytes, poff, rel_val);
                        } else {
                            wr32(fbytes, poff, rel_val & 4294967295);
                        }
                    store_u64_at(fde_table_ptr, nfde_table * 2, func_addr);
                    store_u64_at(fde_table_ptr, nfde_table * 2 + 1, load_u64_at(eh_os, 3) + fde_out);
                    nfde_table = nfde_table + 1;
                    memcpy(ehb + ehlen, fbytes, load_u64_at(fde, 3));
                    ehlen = ehlen + load_u64_at(fde, 3);
                fi = fi + 1;
            }
            ehb[ehlen] = 0;
            ehb[ehlen + 1] = 0;
            ehb[ehlen + 2] = 0;
            ehb[ehlen + 3] = 0;
            ehlen = ehlen + 4;
            memcpy(img + load_u64_at(eh_os, 4), ehb, ehlen);
            hdr = malloc(8192 + nfde_table * 8);
            hlen = 12;
            a2 = 1;
            b2 = 0;
                hdr[0] = 1;
                hdr[1] = 27;
                hdr[2] = 3;
                hdr[3] = 59;
                wr32(hdr, 4, load_u64_at(eh_os, 3) - load_u64_at(hdr_os, 3));
                wr32(hdr, 8, nfde_table);
                a2 = 1;
                while (a2 < nfde_table) {
                    u64 curf = load_u64_at(fde_table_ptr, a2 * 2);
                    u64 curd = load_u64_at(fde_table_ptr, a2 * 2 + 1);
                    b2 = a2;
                    while (b2 > 0 && load_u64_at(fde_table_ptr, (b2 - 1) * 2) > curf) {
                        store_u64_at(fde_table_ptr, b2 * 2, load_u64_at(fde_table_ptr, (b2 - 1) * 2));
                        store_u64_at(fde_table_ptr, b2 * 2 + 1, load_u64_at(fde_table_ptr, (b2 - 1) * 2 + 1));
                        b2 = b2 - 1;
                    }
                    store_u64_at(fde_table_ptr, b2 * 2, curf);
                    store_u64_at(fde_table_ptr, b2 * 2 + 1, curd);
                    a2 = a2 + 1;
                }
                a2 = 0;
                while (a2 < nfde_table) {
                    wr32(hdr, hlen, load_u64_at(fde_table_ptr, a2 * 2) - load_u64_at(hdr_os, 3));
                    wr32(hdr, hlen + 4, load_u64_at(fde_table_ptr, a2 * 2 + 1) - load_u64_at(hdr_os, 3));
                    hlen = hlen + 8;
                    a2 = a2 + 1;
                }
                memcpy(img + load_u64_at(hdr_os, 4), hdr, hlen);
            }
    gotsec_idx = find_outsec_by_name(".got");
    if (gotsec_idx != 18446744073709551615) {
        gos = outsec_at(gotsec_idx);
        gi = 0;
        while (gi < sld:gotmap_len) {
            nm = (u8*)load_u64_at((u8*)sld:gotmap_ptr, gi * 2);
            goff = load_u64_at((u8*)sld:gotmap_ptr, gi * 2 + 1);
            resolved = 0;
            gg = globals_find(nm);
            if (gg != 18446744073709551615) {
                av = 0;
                    if (get_global_vaddr2(gg, av*adr) == 1) {
                        resolved = av;
                    }
                }
                if (tls_contains(nm) == 1) {
                    si2 = 0;
                    while (si2 < sld:segments_len) {
                        if (load_u64_at((u8*)sld:segments_ptr, si2 * 8) == 7) {
                            resolved = resolved - (load_u64_at((u8*)sld:segments_ptr, si2 * 8 + 3) + load_u64_at((u8*)sld:segments_ptr, si2 * 8 + 6));
                            break;
                        }
                        si2 = si2 + 1;
                    }
                }
                wr64(img, load_u64_at(gos, 4) + goff, resolved);
            gi = gi + 1;
        }
    }
    obj = 0;
        while (obj < sld:inputs_len) {
            dd = obj_data(obj);
            nsec = load_u64_at((u8*)sld:inputs_ptr, obj * 6 + 4);
            u64 sec = 0;
            while (sec < nsec) {
                if (sec_field(obj, sec, 4, 4) == 4) {
                    u64 entsize = sec_field(obj, sec, 56, 8);
                    u64 count = 0;
                    u64 soff = sec_field(obj, sec, 24, 8);
                    u64 ssize = sec_field(obj, sec, 32, 8);
                    u64 target = sec_field(obj, sec, 44, 4);
                    u64 tvaddr = 0;
                    if (entsize != 0) {
                        count = ssize / entsize;
                    }
                    if (soff + count * 24 > obj_len(obj)) {
                        set_err("Failed to read relocations");
                        return(0);
                    }
                    if (get_input_section_vaddr2(obj, target, 0, tvaddr*adr) == 1) {
                        u64 oi = 18446744073709551615;
                        u64 coff2 = 0;
                        u64 k2 = 0;
                        u64 ri = 0;
                        while (k2 < sld:outsecs_len) {
                            u8* contribs = (u8*)load_u64_at(outsec_at(k2), 7);
                            u64 nc = load_u64_at(outsec_at(k2), 8);
                            u64 ci = 0;
                            while (ci < nc) {
                                if (load_u64_at(contribs, ci * 4) == obj && load_u64_at(contribs, ci * 4 + 1) == target) {
                                    oi = k2;
                                    coff2 = load_u64_at(contribs, ci * 4 + 2);
                                    break;
                                }
                                ci = ci + 1;
                            }
                            if (oi != 18446744073709551615) {
                                break;
                            }
                            k2 = k2 + 1;
                        }
                        if (oi == 18446744073709551615) {
                            set_err("Failed to find output section for contribution");
                            return(0);
                        }
                        os = outsec_at(oi);
                            while (ri < count) {
                                u64 roff = soff + ri * 24;
                                r_offset = rd64(dd, roff);
                                r_info = rd64(dd, roff + 8);
                                r_addend = rd64(dd, roff + 16);
                                u64 rtype = r_info & 4294967295;
                                u64 sym_idx = r_info >> 32;
                                u64 p = tvaddr + r_offset;
                                u64 dest = load_u64_at(os, 4) + coff2 + r_offset;
                                u64 sval = 0;
                                u64 sok = 0;
                                if (rtype == 1 || rtype == 2 || rtype == 4 || rtype == 10 || rtype == 11 || rtype == 18 || rtype == 24) {
                                    sok = resolve_symbol_address2(obj, sym_idx, r_addend, sval*adr);
                                }
                                if (rtype == 1) {
                                    if (sok == 1 && dest + 8 <= total) {
                                        wr64(img, dest, sval);
                                    }
                                } else if (rtype == 2 || rtype == 4) {
                                    if (sok == 1 && dest + 4 <= total) {
                                        wr32(img, dest, (sval - p) & 4294967295);
                                    }
                                } else if (rtype == 10) {
                                    if (sok == 1 && dest + 4 <= total) {
                                        wr32(img, dest, sval & 4294967295);
                                    }
                                } else if (rtype == 11) {
                                    if (sok == 1 && dest + 4 <= total) {
                                        wr32(img, dest, sval & 4294967295);
                                    }
                                } else if (rtype == 24) {
                                    if (sok == 1 && dest + 8 <= total) {
                                        wr64(img, dest, sval - p);
                                    }
                                } else if (rtype == 18) {
                                    if (sok == 1) {
                                        u64 si2 = 0;
                                        while (si2 < sld:segments_len) {
                                            if (load_u64_at((u8*)sld:segments_ptr, si2 * 8) == 7) {
                                                u64 tls_end = load_u64_at((u8*)sld:segments_ptr, si2 * 8 + 3) + load_u64_at((u8*)sld:segments_ptr, si2 * 8 + 6);
                                                if (dest + 4 <= total) {
                                                    wr32(img, dest, (sval - tls_end) & 4294967295);
                                                }
                                                break;
                                            }
                                            si2 = si2 + 1;
                                        }
                                    }
                                } else if (rtype == 9 || rtype == 41 || rtype == 42 || rtype == 22) {
                                    u8* nm = get_symbol_name2(obj, sym_idx);
                                    if (nm != null) {
                                        u64 goff = got_find(nm);
                                        u64 gotsec = find_outsec_by_name(".got");
                                        if (goff != 18446744073709551615 && gotsec != 18446744073709551615) {
                                            u64 gv = load_u64_at(outsec_at(gotsec), 3) + goff;
                                            if (dest + 4 <= total) {
                                                wr32(img, dest, (gv + r_addend - p) & 4294967295);
                                            }
                                        }
                                    }
                                }
                                ri = ri + 1;
                            }
                    }
                }
                sec = sec + 1;
            }
            obj = obj + 1;
    }
    if (write_all_fd2(fd, img, total) == 0) {
        u8 eb[160];
        io_err_str(5, eb*adr);
        set_err("Failed to write output: ");
        append_err(eb*adr);
        sys_close(fd);
        return(0);
    }
    sys_close(fd);
    wr = sys_chmod("a.out", 493);
    if (syscall_error(wr) == 1) {
        u8 eb[160];
        io_err_str(0 - wr, eb*adr);
        set_err("Failed to set permissions: ");
        append_err(eb*adr);
        return(0);
    }
    oprint("Successfully wrote fully functional, optimized minimal binary!\n");
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 0;
    u8* arg = null;
    mem_init(1073741824);
    sld:inputs_ptr = (u64)malloc(4096);
    sld:inputs_cap = 85;
    sld:archives_ptr = (u64)malloc(4096);
    sld:archives_cap = 64;
    sld:globals_ptr = (u64)malloc(8192);
    sld:globals_cap = 146;
    sld:undefs_ptr = (u64)malloc(4096);
    sld:undefs_cap = 170;
    sld:marked_ptr = (u64)malloc(4096);
    sld:marked_cap = 256;
    sld:outsecs_ptr = (u64)malloc(4096);
    sld:outsecs_cap = 28;
    sld:segments_ptr = (u64)malloc(4096);
    sld:segments_cap = 64;
    sld:gotmap_ptr = (u64)malloc(4096);
    sld:gotmap_cap = 256;
    sld:tlsgot_ptr = (u64)malloc(4096);
    sld:tlsgot_cap = 512;
    sld:cies_ptr = (u64)malloc(4096);
    sld:cies_cap = 102;
    sld:fdes_ptr = (u64)malloc(4096);
    sld:fdes_cap = 73;
    if (argc < 2) {
        oprint("Usage: ");
        oprint(get_arg(argv, 0));
        oprint(" <object_or_archive_files...>\n");
        return(0);
    }
    i = 1;
    while (i < argc) {
        arg = get_arg(argv, i);
        if (ends_with(arg, ".o") == 1 || ends_with(arg, ".a") == 1) {
            if (add_file2(arg) == 0) {
                eprint("Error loading ");
                eprint(arg);
                eprint(": ");
                eprint(sld:errmsg*adr);
                eprint("\n");
                return(1);
            }
        }
        i = i + 1;
    }
    if (resolve_symbols2() == 0) {
        eprint("Link error: ");
        eprint(sld:errmsg*adr);
        eprint("\n");
        return(1);
    }
    if (compute_layout2() == 0) {
        eprint("Link error: ");
        eprint(sld:errmsg*adr);
        eprint("\n");
        return(1);
    }
    if (write_output2() == 0) {
        eprint("Link error: ");
        eprint(sld:errmsg*adr);
        eprint("\n");
        return(1);
    }
    oprint("Linking completed successfully!\n");
    return(0);
}

fn ends_with(u8* s, u8* suf) -> u64 {
    u64 sl = strlen(s);
    u64 fl = strlen(suf);
    u64 i = 0;
    if (fl > sl) {
        return(0);
    }
    while (i < fl) {
        if (s[sl - fl + i] != suf[i]) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}
