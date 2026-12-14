sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

sect.envw
    u64* e_arr = null;
    u64 e_cap = 0;
    u64 e_n = 0;
    u64* u_arr = null;
    u64 u_cap = 0;
    u64 u_n = 0;
    u64* w_arr = null;
    u64 w_cap = 0;
    u64 w_n = 0;
EOS

fn env_push(u64 p, u64 l) {
    u64* narr = null;
    if (envw:e_n >= envw:e_cap) {
        u64 ncap = 16;
        if (envw:e_cap > 0) { ncap = envw:e_cap * 2; }
        narr = malloc(ncap * 16);
        if (narr == null) { return; }
        if (envw:e_arr != null) {
            memcpy((u8*)narr, (u8*)envw:e_arr, envw:e_cap * 16);
            mfree((u8*)envw:e_arr);
        }
        envw:e_arr = narr;
        envw:e_cap = ncap;
    }
    store_u64_at((u8*)envw:e_arr, envw:e_n * 2, p);
    store_u64_at((u8*)envw:e_arr, envw:e_n * 2 + 1, l);
    envw:e_n = envw:e_n + 1;
}

fn unset_push(u64 p, u64 l) {
    u64* narr = null;
    if (envw:u_n >= envw:u_cap) {
        u64 ncap = 8;
        if (envw:u_cap > 0) { ncap = envw:u_cap * 2; }
        narr = malloc(ncap * 16);
        if (narr == null) { return; }
        if (envw:u_arr != null) {
            memcpy((u8*)narr, (u8*)envw:u_arr, envw:u_cap * 16);
            mfree((u8*)envw:u_arr);
        }
        envw:u_arr = narr;
        envw:u_cap = ncap;
    }
    store_u64_at((u8*)envw:u_arr, envw:u_n * 2, p);
    store_u64_at((u8*)envw:u_arr, envw:u_n * 2 + 1, l);
    envw:u_n = envw:u_n + 1;
}

fn wargs_push(u64 p, u64 l) {
    u64* narr = null;
    if (envw:w_n >= envw:w_cap) {
        u64 ncap = 16;
        if (envw:w_cap > 0) { ncap = envw:w_cap * 2; }
        narr = malloc(ncap * 16);
        if (narr == null) { return; }
        if (envw:w_arr != null) {
            memcpy((u8*)narr, (u8*)envw:w_arr, envw:w_cap * 16);
            mfree((u8*)envw:w_arr);
        }
        envw:w_arr = narr;
        envw:w_cap = ncap;
    }
    store_u64_at((u8*)envw:w_arr, envw:w_n * 2, p);
    store_u64_at((u8*)envw:w_arr, envw:w_n * 2 + 1, l);
    envw:w_n = envw:w_n + 1;
}

fn key_of(u64 p, u64 l) -> u64 {
    u64 i = 0;
    u8* s = (u8*)p;
    while (i < l && s[i] != 61) { i = i + 1; }
    return(i);
}

fn env_remove_key(u64 namep, u64 namelen) {
    u64 i = 0;
    u64 ep = 0;
    u64 el = 0;
    u64 kl = 0;
    while (i < envw:e_n) {
        ep = load_u64_at((u8*)envw:e_arr, i * 2);
        el = load_u64_at((u8*)envw:e_arr, i * 2 + 1);
        kl = key_of(ep, el);
        if (kl == namelen && (namelen == 0 || memcmp((u8*)ep, (u8*)namep, namelen) == 0)) {
            u64 j = i;
            while (j + 1 < envw:e_n) {
                store_u64_at((u8*)envw:e_arr, j * 2, load_u64_at((u8*)envw:e_arr, (j + 1) * 2));
                store_u64_at((u8*)envw:e_arr, j * 2 + 1, load_u64_at((u8*)envw:e_arr, (j + 1) * 2 + 1));
                j = j + 1;
            }
            envw:e_n = envw:e_n - 1;
        } else {
            i = i + 1;
        }
    }
}

fn env_set_assign(u64 p, u64 l) {
    u64 kl = key_of(p, l);
    u64 i = 0;
    while (i < envw:e_n) {
        u64 ep = load_u64_at((u8*)envw:e_arr, i * 2);
        u64 el = load_u64_at((u8*)envw:e_arr, i * 2 + 1);
        if (key_of(ep, el) == kl && (kl == 0 || memcmp((u8*)ep, (u8*)p, kl) == 0)) {
            store_u64_at((u8*)envw:e_arr, i * 2, p);
            store_u64_at((u8*)envw:e_arr, i * 2 + 1, l);
            return;
        }
        i = i + 1;
    }
    env_push(p, l);
}

fn usage_try() {
    eprint("Try 'env --help' for more information.\n");
}

fn escaped_byte(u8 nc) -> u64 {
    if (nc == 10) { return(256); }
    if (nc == 36 || nc == 96 || nc == 39 || nc == 34 || nc == 92) { return((u64)nc); }
    if (nc == 110) { return(10); }
    if (nc == 116) { return(9); }
    if (nc == 114) { return(13); }
    if (nc == 102) { return(12); }
    if (nc == 118) { return(11); }
    return(257);
}

// Splits s like GNU env -S and splices tokens into wargs at position wi
// (replacing the -S option and its argument: caller passes wi of -S and
// skip = number of wargs entries to remove starting at wi).
// Returns 0 ok, 1 usage error already printed.
fn split_splice(u8* s, u64 slen, u64 wi, u64 skip) -> u64 {
    u8* cur = malloc(slen + 1);
    u64* toks = malloc((slen + 2) * 16);
    u64 ntoks = 0;
    u64 curlen = 0;
    u64 have_token = 0;
    u64 quote = 0;
    u64 i = 0;
    u64 ev = 0;
    u8* tokbuf = null;
    u64* narr = null;
    u64 newcap = 0;
    u64 oldn = 0;
    u64 k = 0;
    u64 outi = 0;
    u8 onech[2];
    if (cur == null || toks == null) { return(1); }
    while (i < slen) {
        u8 b = s[i];
        if (quote == 1) {
            if (b == 39) { quote = 0; } else { cur[curlen] = b; curlen = curlen + 1; }
            i = i + 1;
            continue;
        }
        if (quote == 2) {
            if (b == 34) {
                quote = 0;
                i = i + 1;
                continue;
            }
            if (b == 92) {
                if (i + 1 >= slen) {
                    eprint("env: invalid sequence '\\' in -S\n");
                    mfree(cur);
                    mfree(toks);
                    return(1);
                }
                ev = escaped_byte(s[i + 1]);
                if (ev == 257) {
                    eprint("env: invalid sequence '\\");
                    onech[0] = s[i + 1];
                    onech[1] = 0;
                    eprint(onech*adr);
                    eprint("' in -S\n");
                    mfree(cur);
                    mfree(toks);
                    return(1);
                }
                if (ev != 256) {
                    cur[curlen] = (u8)ev;
                    curlen = curlen + 1;
                }
                i = i + 2;
                continue;
            }
            cur[curlen] = b;
            curlen = curlen + 1;
            i = i + 1;
            continue;
        }
        if (b == 32 || b == 9 || b == 10 || b == 13) {
            if (have_token == 1) {
                tokbuf = malloc(curlen + 1);
                if (tokbuf != null) {
                    memcpy(tokbuf, cur, curlen);
                    tokbuf[curlen] = 0;
                    store_u64_at((u8*)toks, ntoks * 2, (u64)tokbuf);
                    store_u64_at((u8*)toks, ntoks * 2 + 1, curlen);
                    ntoks = ntoks + 1;
                }
                curlen = 0;
                have_token = 0;
            }
            i = i + 1;
            continue;
        }
        if (b == 39) {
            quote = 1;
            have_token = 1;
            i = i + 1;
            continue;
        }
        if (b == 34) {
            quote = 2;
            have_token = 1;
            i = i + 1;
            continue;
        }
        if (b == 92) {
            have_token = 1;
            if (i + 1 >= slen) {
                eprint("env: invalid sequence '\\' in -S\n");
                mfree(cur);
                mfree(toks);
                return(1);
            }
            ev = escaped_byte(s[i + 1]);
            if (ev == 257) {
                eprint("env: invalid sequence '\\");
                onech[0] = s[i + 1];
                onech[1] = 0;
                eprint(onech*adr);
                eprint("' in -S\n");
                mfree(cur);
                mfree(toks);
                return(1);
            }
            if (ev != 256) {
                cur[curlen] = (u8)ev;
                curlen = curlen + 1;
            }
            i = i + 2;
            continue;
        }
        cur[curlen] = b;
        curlen = curlen + 1;
        have_token = 1;
        i = i + 1;
    }
    if (quote != 0) {
        eprint("env: no terminating quote in -S string\n");
        mfree(cur);
        mfree(toks);
        return(1);
    }
    if (have_token == 1) {
        tokbuf = malloc(curlen + 1);
        if (tokbuf != null) {
            memcpy(tokbuf, cur, curlen);
            tokbuf[curlen] = 0;
            store_u64_at((u8*)toks, ntoks * 2, (u64)tokbuf);
            store_u64_at((u8*)toks, ntoks * 2 + 1, curlen);
            ntoks = ntoks + 1;
        }
    }
    mfree(cur);
    oldn = envw:w_n;
    newcap = oldn - skip + ntoks + 1;
    narr = malloc(newcap * 16);
    if (narr == null) {
        mfree(toks);
        return(1);
    }
    outi = 0;
    k = 0;
    while (k < wi) {
        store_u64_at((u8*)narr, outi * 2, load_u64_at((u8*)envw:w_arr, k * 2));
        store_u64_at((u8*)narr, outi * 2 + 1, load_u64_at((u8*)envw:w_arr, k * 2 + 1));
        outi = outi + 1;
        k = k + 1;
    }
    k = 0;
    while (k < ntoks) {
        store_u64_at((u8*)narr, outi * 2, load_u64_at((u8*)toks, k * 2));
        store_u64_at((u8*)narr, outi * 2 + 1, load_u64_at((u8*)toks, k * 2 + 1));
        outi = outi + 1;
        k = k + 1;
    }
    k = wi + skip;
    while (k < oldn) {
        store_u64_at((u8*)narr, outi * 2, load_u64_at((u8*)envw:w_arr, k * 2));
        store_u64_at((u8*)narr, outi * 2 + 1, load_u64_at((u8*)envw:w_arr, k * 2 + 1));
        outi = outi + 1;
        k = k + 1;
    }
    mfree((u8*)envw:w_arr);
    mfree(toks);
    envw:w_arr = narr;
    envw:w_cap = newcap;
    envw:w_n = outi;
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 clear = 0;
    u64 nullflag = 0;
    u64 debugf = 0;
    u64 chdirp = 0;
    u64 chdirl = 0;
    u64 have_chdir = 0;
    u64 wi = 0;
    u64 opts_done = 0;
    u64 first_operand = 1;
    u64 i = 0;
    u8* a = null;
    u64 alen = 0;
    u64 j = 0;
    u64* table = envp;
    u64 eidx = 0;
    u64 save_wi = 0;
    u64 bundle_done = 0;
    u8 onech[2];
    u64 skipn = 0;
    u64 cmdstart = 0;
    u64 assign_start = 0;
    u64 k = 0;
    u64* envp2 = null;
    u64* argv2 = null;
    u64 ncmd = 0;
    u8* cmd = null;
    u64 cmdlen = 0;
    u64 has_slash = 0;
    u64 r = 0;
    u64 err = 0;
    u64 saw_eacces = 0;
    u64 other_err = 0;
    u64 pathp = 0;
    u64 pathl = 0;
    u64 have_path = 0;
    u64 dstart = 0;
    u64 dend = 0;
    u8* cand = null;
    u8* pathb = null;
    u64 candlen = 0;
    envw:e_arr = null;
    envw:e_cap = 0;
    envw:e_n = 0;
    envw:u_arr = null;
    envw:u_cap = 0;
    envw:u_n = 0;
    envw:w_arr = null;
    envw:w_cap = 0;
    envw:w_n = 0;
    i = 1;
    while (i < argc) {
        a = get_arg(argv, i);
        wargs_push((u64)a, strlen(a));
        i = i + 1;
    }
    while (wi < envw:w_n) {
        a = (u8*)load_u64_at((u8*)envw:w_arr, wi * 2);
        alen = load_u64_at((u8*)envw:w_arr, wi * 2 + 1);
        if (opts_done == 1) { break; }
        if (alen == 2 && a[0] == 45 && a[1] == 45) {
            wi = wi + 1;
            opts_done = 1;
            break;
        }
        if (alen >= 2 && a[0] == 45 && a[1] == 45) {
            if (strcmp(a, "--ignore-environment") == 0) { clear = 1; wi = wi + 1; continue; }
            if (strcmp(a, "--null") == 0) { nullflag = 1; wi = wi + 1; continue; }
            if (strcmp(a, "--debug") == 0) { debugf = 1; wi = wi + 1; continue; }
            if (strcmp(a, "--help") == 0) {
                out_str("Usage: env [OPTION]... [-] [NAME=VALUE]... [COMMAND [ARG]...]\nRun a program in a modified environment.\n\n  -i, --ignore-environment  start with an empty environment\n  -0, --null              end each output line with NUL, not newline\n  -u, --unset=NAME        remove variable from the environment\n  -C, --chdir=DIR         change working directory to DIR\n  -S, --split-string=S    process and split S into arguments\n      --debug               print environment variables and arguments\n      --help     display this help and exit\n      --version  output version information and exit\n");
                out_flush();
                return(0);
            }
            if (strcmp(a, "--version") == 0) {
                out_str("env (sfc coreutils) 1.6.0\n");
                out_flush();
                return(0);
            }
            if (strcmp(a, "--unset") == 0 || strcmp(a, "--chdir") == 0 || strcmp(a, "--split-string") == 0) {
                u8* val = null;
                u64 vlen = 0;
                u64 is_unset = 0;
                if (strcmp(a, "--unset") == 0) { is_unset = 2; }
                if (strcmp(a, "--chdir") == 0) { is_unset = 3; }
                if (wi + 1 >= envw:w_n) {
                    eprint("env: option '");
                    eprint(a);
                    eprint("' requires an argument\n");
                    usage_try();
                    return(125);
                }
                val = (u8*)load_u64_at((u8*)envw:w_arr, (wi + 1) * 2);
                vlen = load_u64_at((u8*)envw:w_arr, (wi + 1) * 2 + 1);
                if (is_unset == 2) { unset_push((u64)val, vlen); wi = wi + 2; continue; }
                if (is_unset == 3) { chdirp = (u64)val; chdirl = vlen; have_chdir = 1; wi = wi + 2; continue; }
                if (split_splice(val, vlen, wi, 2) == 1) { return(125); }
                continue;
            }
            if (a[2] == 117 && a[3] == 110 && a[4] == 115 && a[5] == 101 && a[6] == 116 && a[7] == 61) {
                unset_push((u64)(a + 8), alen - 8);
                wi = wi + 1;
                continue;
            }
            if (a[2] == 99 && a[3] == 104 && a[4] == 100 && a[5] == 105 && a[6] == 114 && a[7] == 61) {
                chdirp = (u64)(a + 8);
                chdirl = alen - 8;
                have_chdir = 1;
                wi = wi + 1;
                continue;
            }
            if (a[2] == 115 && a[3] == 112 && a[4] == 108 && a[5] == 105 && a[6] == 116 && a[7] == 45 && a[8] == 115 && a[9] == 116 && a[10] == 114 && a[11] == 105 && a[12] == 110 && a[13] == 103 && a[14] == 61) {
                if (split_splice(a + 15, alen - 15, wi, 1) == 1) { return(125); }
                continue;
            }
            eprint("env: unrecognized option '");
            eprint(a);
            eprint("'\n");
            usage_try();
            return(125);
        }
        if (alen >= 2 && a[0] == 45) {
            j = 1;
            save_wi = wi;
            skipn = 1;
            bundle_done = 0;
            while (j < alen) {
                u8 c = a[j];
                if (c == 105) { clear = 1; j = j + 1; continue; }
                if (c == 48) { nullflag = 1; j = j + 1; continue; }
                if (c == 117 || c == 67 || c == 83) {
                    u8* val = null;
                    u64 vlen = 0;
                    if (j + 1 < alen) {
                        val = a + j + 1;
                        vlen = alen - j - 1;
                    } else if (wi + 1 < envw:w_n) {
                        val = (u8*)load_u64_at((u8*)envw:w_arr, (wi + 1) * 2);
                        vlen = load_u64_at((u8*)envw:w_arr, (wi + 1) * 2 + 1);
                        skipn = 2;
                    } else {
                        eprint("env: option requires an argument -- '");
                        onech[0] = c;
                        onech[1] = 0;
                        eprint(onech*adr);
                        eprint("'\n");
                        usage_try();
                        return(125);
                    }
                    if (c == 117) { unset_push((u64)val, vlen); }
                    if (c == 67) { chdirp = (u64)val; chdirl = vlen; have_chdir = 1; }
                    if (c == 83) {
                        if (split_splice(val, vlen, save_wi, skipn) == 1) { return(125); }
                        wi = save_wi;
                        bundle_done = 2;
                        break;
                    }
                    bundle_done = 1;
                    break;
                }
                eprint("env: invalid option -- '");
                onech[0] = c;
                onech[1] = 0;
                eprint(onech*adr);
                eprint("'\n");
                usage_try();
                return(125);
            }
            if (bundle_done == 1) {
                wi = save_wi + skipn;
            } else if (bundle_done == 0) {
                wi = save_wi + 1;
            }
            continue;
        }
        break;
    }
    if (first_operand == 1 && wi < envw:w_n) {
        a = (u8*)load_u64_at((u8*)envw:w_arr, wi * 2);
        alen = load_u64_at((u8*)envw:w_arr, wi * 2 + 1);
        if (alen == 1 && a[0] == 45) {
            clear = 1;
            wi = wi + 1;
        }
    }
    first_operand = 0;
    first_operand = first_operand;
    assign_start = wi;
    while (wi < envw:w_n) {
        a = (u8*)load_u64_at((u8*)envw:w_arr, wi * 2);
        alen = load_u64_at((u8*)envw:w_arr, wi * 2 + 1);
        if (key_of((u64)a, alen) >= alen) { break; }
        wi = wi + 1;
    }
    cmdstart = wi;
    if (clear == 0) {
        while (table[eidx] != 0) {
            u8* e = (u8*)table[eidx];
            env_push((u64)e, strlen(e));
            eidx = eidx + 1;
        }
    }
    k = 0;
    while (k < envw:u_n) {
        env_remove_key(load_u64_at((u8*)envw:u_arr, k * 2), load_u64_at((u8*)envw:u_arr, k * 2 + 1));
        k = k + 1;
    }
    k = assign_start;
    while (k < envw:w_n) {
        a = (u8*)load_u64_at((u8*)envw:w_arr, k * 2);
        alen = load_u64_at((u8*)envw:w_arr, k * 2 + 1);
        if (key_of((u64)a, alen) >= alen) { break; }
        env_set_assign((u64)a, alen);
        if (debugf == 1) {
            eprint("setenv:   ");
            eprint(a);
            eprint("\n");
        }
        k = k + 1;
    }
    if (have_chdir == 1) {
        u8* dz = malloc(chdirl + 1);
        if (dz != null) {
            memcpy(dz, (u8*)chdirp, chdirl);
            dz[chdirl] = 0;
            r = sys_chdir((u8*)dz);
            if (syscall_error(r) == 1) {
                eprint("env: cannot change directory to '");
                eprint(dz);
                eprint("': ");
                eprint(strerror(0 - r));
                eprint("\n");
                return(125);
            }
        }
    }
    if (cmdstart >= envw:w_n) {
        u64 sep = 10;
        if (nullflag == 1) { sep = 0; }
        k = 0;
        while (k < envw:e_n) {
            out_write((u8*)load_u64_at((u8*)envw:e_arr, k * 2), load_u64_at((u8*)envw:e_arr, k * 2 + 1));
            out_char((u8)sep);
            k = k + 1;
        }
        out_flush();
        return(0);
    }
    if (nullflag == 1) {
        eprint("env: cannot specify --null (-0) with command\n");
        usage_try();
        return(125);
    }
    cmd = (u8*)load_u64_at((u8*)envw:w_arr, cmdstart * 2);
    cmdlen = load_u64_at((u8*)envw:w_arr, cmdstart * 2 + 1);
    ncmd = envw:w_n - cmdstart;
    envp2 = malloc((envw:e_n + 1) * 8);
    argv2 = malloc((ncmd + 1) * 8);
    if (envp2 == null || argv2 == null) { return(127); }
    k = 0;
    while (k < envw:e_n) {
        u64 ep = load_u64_at((u8*)envw:e_arr, k * 2);
        u64 el = load_u64_at((u8*)envw:e_arr, k * 2 + 1);
        u8* zp = malloc(el + 1);
        if (zp != null) {
            memcpy(zp, (u8*)ep, el);
            zp[el] = 0;
        }
        store_u64_at((u8*)envp2, k, (u64)zp);
        k = k + 1;
    }
    store_u64_at((u8*)envp2, envw:e_n, 0);
    k = 0;
    while (k < ncmd) {
        u64 ap2 = load_u64_at((u8*)envw:w_arr, (cmdstart + k) * 2);
        u64 al2 = load_u64_at((u8*)envw:w_arr, (cmdstart + k) * 2 + 1);
        u8* zp2 = malloc(al2 + 1);
        if (zp2 != null) {
            memcpy(zp2, (u8*)ap2, al2);
            zp2[al2] = 0;
        }
        store_u64_at((u8*)argv2, k, (u64)zp2);
        k = k + 1;
    }
    store_u64_at((u8*)argv2, ncmd, 0);
    if (debugf == 1) {
        u8 nb[24];
        eprint("executing: ");
        eprint(cmd);
        eprint("\n");
        k = 0;
        while (k < ncmd) {
            eprint("   arg[");
            utoa(k, nb*adr);
            eprint(nb*adr);
            eprint("]= '");
            eprint((u8*)load_u64_at((u8*)argv2, k));
            eprint("'\n");
            k = k + 1;
        }
    }
    j = 0;
    while (j < cmdlen) {
        if (cmd[j] == 47) { has_slash = 1; break; }
        j = j + 1;
    }
    if (has_slash == 1) {
        r = sys_execve(cmd, (u8*)argv2, (u8*)envp2);
        err = 0 - r;
        eprint("env: '");
        eprint(cmd);
        eprint("': ");
        eprint(strerror(err));
        eprint("\n");
        if (err == 2) { return(127); }
        return(126);
    }
    k = 0;
    while (k < envw:e_n) {
        u64 ep = load_u64_at((u8*)envw:e_arr, k * 2);
        u64 el = load_u64_at((u8*)envw:e_arr, k * 2 + 1);
        if (key_of(ep, el) == 4 && memcmp((u8*)ep, (u8*)"PATH", 4) == 0) {
            pathp = ep + 5;
            pathl = el - 5;
            have_path = 1;
            break;
        }
        k = k + 1;
    }
    if (have_path == 0) {
        pathp = (u64)"/bin:/usr/bin";
        pathl = 13;
    }
    pathb = (u8*)pathp;
    dstart = 0;
    while (dstart <= pathl) {
        dend = dstart;
        while (dend < pathl && pathb[dend] != 58) { dend = dend + 1; }
        candlen = (dend - dstart) + 1 + cmdlen;
        cand = malloc(candlen + 1);
        if (cand != null) {
            u64 co = 0;
            if (dend > dstart) {
                memcpy(cand, (u8*)pathp + dstart, dend - dstart);
                co = dend - dstart;
                cand[co] = 47;
                co = co + 1;
            } else {
                cand[0] = 46;
                cand[1] = 47;
                co = 2;
            }
            memcpy(cand + co, cmd, cmdlen);
            cand[candlen] = 0;
            r = sys_execve(cand, (u8*)argv2, (u8*)envp2);
            err = 0 - r;
            if (err == 13) {
                saw_eacces = 1;
            } else if (err != 2 && err != 20) {
                if (other_err == 0) { other_err = err; }
            }
            mfree(cand);
        }
        if (dend >= pathl) { break; }
        dstart = dend + 1;
    }
    eprint("env: '");
    eprint(cmd);
    eprint("': ");
    if (saw_eacces == 1) {
        eprint(strerror(13));
        eprint("\n");
        return(126);
    }
    if (other_err != 0) {
        eprint(strerror(other_err));
        eprint("\n");
        return(126);
    }
    eprint(strerror(2));
    eprint("\n");
    return(127);
}
