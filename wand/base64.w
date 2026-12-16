sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.b64dec
    u8 tab[256];
    u8 entab[72];
    u64 ready = 0;
    u64 wrap_bad = 0;
EOS

fn dec_tab_init() {
    u64 i = 0;
    if (b64dec:ready == 1) { return; }
    b64dec:ready = 1;
    while (i < 256) {
        b64dec:tab[i] = 255;
        i = i + 1;
    }
    i = 0;
    while (i < 26) {
        b64dec:tab[65 + i] = (u8)i;
        b64dec:tab[97 + i] = (u8)(i + 26);
        i = i + 1;
    }
    i = 0;
    while (i < 10) {
        b64dec:tab[48 + i] = (u8)(i + 52);
        i = i + 1;
    }
    b64dec:tab[43] = 62;
    b64dec:tab[47] = 63;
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

fn parse_wrap(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    b64dec:wrap_bad = 0;
    if (s == null || s[0] == 0) {
        b64dec:wrap_bad = 1;
        return(0);
    }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) {
            b64dec:wrap_bad = 1;
            return(0);
        }
        if (v < 1073741824) { v = v * 10 + (u64)(s[i] - 48); }
        i = i + 1;
    }
    return(v);
}

fn enc_fd(u64 fd, u64 wrap) -> u64 {
    u8 buf[49152];
    u8 ob[262144];
    u8* tab = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    u64 on = 0;
    u64 col = 0;
    u64 pendn = 0;
    u64 total = 0;
    u64 g = 0;
    u64 b0 = 0;
    u64 b1 = 0;
    u64 b2 = 0;
    u64 aligned = 0;
    u64 qpl = 0;
    u64 runq = 0;
    u64 avail = 0;
    u64 fit = 0;
    u64 qq = 0;
    u8* pbuf2 = null;
    u8* pob2 = null;
    u8* ptab2 = null;
    u64 ei = 0;
    i64 n = 0;
    if (wrap == 0 || (wrap % 4) == 0) { aligned = 1; }
    while (ei < 64) { b64dec:entab[ei] = tab[ei]; ei = ei + 1; }
    ptab2 = b64dec:entab*adr;
    while (1) {
        n = sys_read(fd, buf*adr + pendn, 49152 - pendn);
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            break;
        }
        if (n == 0) { break; }
        total = pendn + (u64)n;
        g = 0;
        if (aligned == 1) {
            if (wrap > 0) { qpl = wrap / 4; }
            while (g + 3 <= total) {
                avail = (total - g) / 3;
                runq = avail;
                if (qpl > 0) {
                    runq = qpl - col / 4;
                    if (runq > avail) { runq = avail; }
                }
                if (on > 262130) {
                    write_all_out(ob*adr, on);
                    on = 0;
                }
                if (on + runq * 4 + 1 > 262144) {
                    fit = (262144 - 8 - on) / 4;
                    if (runq > fit) { runq = fit; }
                }
                qq = 0;
                while (qq + 4 <= runq) {
                    pbuf2 = buf*adr + g;
                    pob2 = ob*adr + on;
                    ::nasm::{
                        mov r10, [pbuf2]
                        mov r11, [pob2]
                        mov r12, [ptab2]
                    mov rax, [r10+0]
                    mov ecx, eax
                    shr ecx, 2
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    mov r8d, edx
                    mov ecx, eax
                    and ecx, 3
                    shl ecx, 4
                    mov edx, eax
                    shr edx, 12
                    and edx, 15
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 8
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 8
                    and ecx, 15
                    shl ecx, 2
                    mov edx, eax
                    shr edx, 22
                    and edx, 3
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 16
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 16
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 24
                    or r8d, edx
                    mov [r11+0], r8d
                    add r10, 3
                    add r11, 4
                    mov rax, [r10+0]
                    mov ecx, eax
                    shr ecx, 2
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    mov r8d, edx
                    mov ecx, eax
                    and ecx, 3
                    shl ecx, 4
                    mov edx, eax
                    shr edx, 12
                    and edx, 15
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 8
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 8
                    and ecx, 15
                    shl ecx, 2
                    mov edx, eax
                    shr edx, 22
                    and edx, 3
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 16
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 16
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 24
                    or r8d, edx
                    mov [r11+0], r8d
                    add r10, 3
                    add r11, 4
                    mov rax, [r10+0]
                    mov ecx, eax
                    shr ecx, 2
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    mov r8d, edx
                    mov ecx, eax
                    and ecx, 3
                    shl ecx, 4
                    mov edx, eax
                    shr edx, 12
                    and edx, 15
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 8
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 8
                    and ecx, 15
                    shl ecx, 2
                    mov edx, eax
                    shr edx, 22
                    and edx, 3
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 16
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 16
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 24
                    or r8d, edx
                    mov [r11+0], r8d
                    add r10, 3
                    add r11, 4
                    mov rax, [r10+0]
                    mov ecx, eax
                    shr ecx, 2
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    mov r8d, edx
                    mov ecx, eax
                    and ecx, 3
                    shl ecx, 4
                    mov edx, eax
                    shr edx, 12
                    and edx, 15
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 8
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 8
                    and ecx, 15
                    shl ecx, 2
                    mov edx, eax
                    shr edx, 22
                    and edx, 3
                    or ecx, edx
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 16
                    or r8d, edx
                    mov ecx, eax
                    shr ecx, 16
                    and ecx, 63
                    mov edx, [r12+rcx]
                    and edx, 255
                    shl edx, 24
                    or r8d, edx
                    mov [r11+0], r8d
                    add r10, 3
                    add r11, 4
                    }
                    on = on + 16;
                    g = g + 12;
                    qq = qq + 4;
                }
                while (qq < runq) {
                    b0 = (u64)buf[g];
                    b1 = (u64)buf[g + 1];
                    b2 = (u64)buf[g + 2];
                    ob[on] = tab[b0 >> 2];
                    ob[on + 1] = tab[((b0 & 3) << 4) | (b1 >> 4)];
                    ob[on + 2] = tab[((b1 & 15) << 2) | (b2 >> 6)];
                    ob[on + 3] = tab[b2 & 63];
                    on = on + 4;
                    g = g + 3;
                    qq = qq + 1;
                }
                col = col + runq * 4;
                if (qpl > 0 && col == wrap) {
                    ob[on] = 10;
                    on = on + 1;
                    col = 0;
                }
            }
        } else {
            while (g + 3 <= total) {
                u8 q0 = 0;
                u8 q1 = 0;
                u8 q2 = 0;
                u8 q3 = 0;
                u64 qq = 0;
                b0 = (u64)buf[g];
                b1 = (u64)buf[g + 1];
                b2 = (u64)buf[g + 2];
                q0 = tab[b0 >> 2];
                q1 = tab[((b0 & 3) << 4) | (b1 >> 4)];
                q2 = tab[((b1 & 15) << 2) | (b2 >> 6)];
                q3 = tab[b2 & 63];
                g = g + 3;
                qq = 0;
                while (qq < 4) {
                    ob[on] = q0;
                    if (qq == 1) { ob[on] = q1; }
                    if (qq == 2) { ob[on] = q2; }
                    if (qq == 3) { ob[on] = q3; }
                    on = on + 1;
                    col = col + 1;
                    qq = qq + 1;
                    if (col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
                    if (on >= 262136) {
                        write_all_out(ob*adr, on);
                        on = 0;
                    }
                }
            }
        }
        pendn = total - g;
        if (pendn > 0) {
            memcpy(buf*adr, buf*adr + g, pendn);
        }
    }
    if (pendn == 1 || pendn == 2) {
        u8 q0 = 0;
        u8 q1 = 0;
        u8 q2 = 0;
        u8 q3 = 0;
        u64 qq = 0;
        u64 qn = 4;
        b0 = (u64)buf[0];
        if (pendn == 1) {
            q0 = tab[b0 >> 2];
            q1 = tab[(b0 & 3) << 4];
            q2 = 61;
            q3 = 61;
        } else {
            b1 = (u64)buf[1];
            q0 = tab[b0 >> 2];
            q1 = tab[((b0 & 3) << 4) | (b1 >> 4)];
            q2 = tab[(b1 & 15) << 2];
            q3 = 61;
        }
        while (qq < qn) {
            ob[on] = q0;
            if (qq == 1) { ob[on] = q1; }
            if (qq == 2) { ob[on] = q2; }
            if (qq == 3) { ob[on] = q3; }
            on = on + 1;
            col = col + 1;
            qq = qq + 1;
            if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
        }
    }
    if (wrap > 0 && col != 0) {
        if (on >= 262144) {
            write_all_out(ob*adr, on);
            on = 0;
        }
        ob[on] = 10;
        on = on + 1;
    }
    if (on > 0) { write_all_out(ob*adr, on); }
    return(0);
}

fn dec_fd(u64 fd, u64 ignore) -> u64 {
    u8 buf[65536];
    u8 ob[262144];
    u8 q[4];
    u64 on = 0;
    u64 qn = 0;
    u64 expect2 = 0;
    u64 v = 0;
    i64 n = 0;
    u64 k = 0;
    u64 qoff = 0;
    u64 allok = 0;
    u64 v0 = 0;
    u64 v1 = 0;
    u64 v2 = 0;
    u64 v3 = 0;
    dec_tab_init();
    while (1) {
        n = sys_read(fd, buf*adr, 65536);
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            break;
        }
        if (n == 0) { break; }
        k = 0;
        while (k < (u64)n) {
            if (qn == 0 && expect2 == 0 && k + 16 <= (u64)n) {
                qoff = 0;
                allok = 1;
                while (qoff < 16) {
                    v0 = (u64)b64dec:tab[buf[k + qoff]];
                    v1 = (u64)b64dec:tab[buf[k + qoff + 1]];
                    v2 = (u64)b64dec:tab[buf[k + qoff + 2]];
                    v3 = (u64)b64dec:tab[buf[k + qoff + 3]];
                    if (v0 == 255 || v1 == 255 || v2 == 255 || v3 == 255) {
                        allok = 0;
                        break;
                    }
                    ob[on] = (u8)((v0 << 2) | (v1 >> 4));
                    ob[on + 1] = (u8)((v1 << 4) | (v2 >> 2));
                    ob[on + 2] = (u8)((v2 << 6) | v3);
                    on = on + 3;
                    qoff = qoff + 4;
                    if (on >= 262140) {
                        write_all_out(ob*adr, on);
                        on = 0;
                    }
                }
                k = k + qoff;
                if (allok == 1) { continue; }
                if (k >= (u64)n) { break; }
            }
            u8 c = buf[k];
            k = k + 1;
            if (c == 10) { continue; }
            if (expect2 == 1) {
                if (c == 61) {
                    expect2 = 0;
                    continue;
                }
                if (ignore == 1 && b64dec:tab[c] == 255) { continue; }
                if (on > 0) { write_all_out(ob*adr, on); on = 0; }
                eprint("base64: invalid input\n");
                return(1);
            }
            if (c == 61) {
                if (qn == 2) {
                    ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
                    on = on + 1;
                    qn = 0;
                    if (((u64)q[1] & 15) != 0) {
                        write_all_out(ob*adr, on);
                        eprint("base64: invalid input\n");
                        return(1);
                    }
                    expect2 = 1;
                } else if (qn == 3) {
                    ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
                    ob[on + 1] = (u8)(((u64)q[1] << 4) | ((u64)q[2] >> 2));
                    on = on + 2;
                    qn = 0;
                    if (((u64)q[2] & 3) != 0) {
                        write_all_out(ob*adr, on);
                        eprint("base64: invalid input\n");
                        return(1);
                    }
                } else {
                    if (on > 0) { write_all_out(ob*adr, on); on = 0; }
                    eprint("base64: invalid input\n");
                    return(1);
                }
                if (on >= 262140) {
                    write_all_out(ob*adr, on);
                    on = 0;
                }
                continue;
            }
            v = (u64)b64dec:tab[c];
            if (v == 255) {
                if (ignore == 1) { continue; }
                if (qn == 2) {
                    ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
                    on = on + 1;
                } else if (qn == 3) {
                    ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
                    ob[on + 1] = (u8)(((u64)q[1] << 4) | ((u64)q[2] >> 2));
                    on = on + 2;
                }
                if (on > 0) { write_all_out(ob*adr, on); on = 0; }
                eprint("base64: invalid input\n");
                return(1);
            }
            q[qn] = (u8)v;
            qn = qn + 1;
            if (qn == 4) {
                ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
                ob[on + 1] = (u8)(((u64)q[1] << 4) | ((u64)q[2] >> 2));
                ob[on + 2] = (u8)(((u64)q[2] << 6) | (u64)q[3]);
                on = on + 3;
                qn = 0;
                if (on >= 262140) {
                    write_all_out(ob*adr, on);
                    on = 0;
                }
            }
        }
    }
    if (expect2 == 1) {
        if (on > 0) { write_all_out(ob*adr, on); on = 0; }
        eprint("base64: invalid input\n");
        return(1);
    }
    if (qn == 2) {
        ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
        on = on + 1;
        if (((u64)q[1] & 15) != 0) {
            write_all_out(ob*adr, on);
            eprint("base64: invalid input\n");
            return(1);
        }
    } else if (qn == 3) {
        ob[on] = (u8)(((u64)q[0] << 2) | ((u64)q[1] >> 4));
        ob[on + 1] = (u8)(((u64)q[1] << 4) | ((u64)q[2] >> 2));
        on = on + 2;
        if (((u64)q[2] & 3) != 0) {
            write_all_out(ob*adr, on);
            eprint("base64: invalid input\n");
            return(1);
        }
    } else if (qn == 1) {
        if (on > 0) { write_all_out(ob*adr, on); on = 0; }
        eprint("base64: invalid input\n");
        return(1);
    }
    if (on > 0) { write_all_out(ob*adr, on); }
    return(0);
}

fn opt_err_try() {
    eprint("Try 'base64 --help' for more information.\n");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 decode = 0;
    u64 ignore = 0;
    u64 wrap = 76;
    u64 i = 1;
    u64 opts_end = 0;
    u64 have_file = 0;
    u8* filep = null;
    u64 fd = 0;
    u64 rc = 0;
    u8 onech[2];
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (opts_end == 0 && strcmp(a, "--") == 0) {
            opts_end = 1;
            i = i + 1;
            continue;
        }
        if (opts_end == 0 && a[0] == 45 && a[1] == 45) {
            if (strcmp(a, "--decode") == 0) { decode = 1; i = i + 1; continue; }
            if (strcmp(a, "--ignore-garbage") == 0) { ignore = 1; i = i + 1; continue; }
            if (strcmp(a, "--help") == 0) {
                out_str("Usage: base64 [OPTION]... [FILE]\nBase64 encode or decode FILE, or standard input, to standard output.\n\n  -d, --decode          decode data\n  -i, --ignore-garbage  when decoding, ignore non-alphabet characters\n  -w, --wrap=COLS       wrap encoded lines after COLS character (default 76).\n                        Use 0 to disable line wrapping\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.\n");
                out_flush();
                return(0);
            }
            if (strcmp(a, "--version") == 0) {
                out_str("base64 (sfc coreutils) 1.6.0\n");
                out_flush();
                return(0);
            }
            if (strcmp(a, "--wrap") == 0) {
                u8* wv = null;
                if (i + 1 >= argc) {
                    eprint("base64: option '--wrap' requires an argument\n");
                    opt_err_try();
                    return(1);
                }
                wv = get_arg(argv, i + 1);
                wrap = parse_wrap(wv);
                if (b64dec:wrap_bad == 1) {
                    eprint("base64: invalid wrap size: '");
                    eprint(wv);
                    eprint("'\n");
                    return(1);
                }
                i = i + 2;
                continue;
            }
            if (a[2] == 119 && a[3] == 114 && a[4] == 97 && a[5] == 112 && a[6] == 61) {
                u8* wv = a + 7;
                wrap = parse_wrap(wv);
                if (b64dec:wrap_bad == 1) {
                    eprint("base64: invalid wrap size: '");
                    eprint(wv);
                    eprint("'\n");
                    return(1);
                }
                i = i + 1;
                continue;
            }
            eprint("base64: unrecognized option '");
            eprint(a);
            eprint("'\n");
            opt_err_try();
            return(1);
        }
        if (opts_end == 0 && a[0] == 45 && a[1] != 0) {
            u64 j = 1;
            u64 consumed_next = 0;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 100) { decode = 1; }
                else if (c == 105) { ignore = 1; }
                else if (c == 119) {
                    u8* wv = null;
                    if (a[j + 1] != 0) {
                        wv = a + j + 1;
                    } else if (i + 1 < argc) {
                        wv = get_arg(argv, i + 1);
                        consumed_next = 1;
                    } else {
                        eprint("base64: option requires an argument -- 'w'\n");
                        opt_err_try();
                        return(1);
                    }
                    wrap = parse_wrap(wv);
                    if (b64dec:wrap_bad == 1) {
                        eprint("base64: invalid wrap size: '");
                        eprint(wv);
                        eprint("'\n");
                        return(1);
                    }
                    j = strlen(a);
                    break;
                } else {
                    eprint("base64: invalid option -- '");
                    onech[0] = c;
                    onech[1] = 0;
                    eprint(onech*adr);
                    eprint("'\n");
                    opt_err_try();
                    return(1);
                }
                j = j + 1;
            }
            i = i + 1;
            if (consumed_next == 1) { i = i + 1; }
            continue;
        }
        if (have_file == 1) {
            eprint("base64: extra operand '");
            eprint(a);
            eprint("'\n");
            opt_err_try();
            return(1);
        }
        have_file = 1;
        filep = a;
        i = i + 1;
    }
    if (have_file == 0 || strcmp(filep, "-") == 0) {
        fd = 0;
    } else {
        fd = sys_open(filep, O_RDONLY, 0);
        if (syscall_error(fd) == 1) {
            eprint("base64: ");
            eprint(filep);
            eprint(": ");
            eprint(strerror(0 - fd));
            eprint("\n");
            return(1);
        }
    }
    if (decode == 1) {
        rc = dec_fd(fd, ignore);
    } else {
        rc = enc_fd(fd, wrap);
    }
    if (fd != 0) { sys_close(fd); }
    out_flush();
    return(rc);
}
