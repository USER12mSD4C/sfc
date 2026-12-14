sc.true
// hostid - print the numeric identifier (in hexadecimal) for the current host
// Wand implementation. Mirrors glibc gethostid(): resolve the hostname
// (from /proc/sys/kernel/hostname) through /etc/hosts, take the IPv4
// address bytes [a,b,c,d] and print them pairwise-swapped ([b,a,d,c]) as
// eight lowercase hex digits. Unresolvable hostname prints 00000000.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

sect.hostid
    u8 hostname[256];
    u64 octets[4];
    u64 found = 0;
EOS

fn eprint_char(u8 c) {
    u8 b[1];
    b[0] = c;
    write_all(2, b*adr, 1);
}

fn print_error_tail() {
    eprint("Try 'hostid --help' for more information.\n");
}

fn print_help() {
    print_string("Usage: hostid [OPTION]\nPrint the numeric identifier (in hexadecimal) for the current host.\n\n      --help        display this help and exit\n      --version     output version information and exit\n");
}

fn print_version() {
    print_string("hostid (sfc wand coreutils) 1.0\n");
}

fn hex_digit(u64 v) {
    u8 c = 0;
    if (v < 10) {
        print_char((u8)(48 + v));
        return;
    }
    c = (u8)(97 + v - 10);
    print_char(c);
}

fn print_hex8(u64 v) {
    u64 shift = 28;
    while (1) {
        hex_digit((v >> shift) & 15);
        if (shift == 0) {
            break;
        }
        shift = shift - 4;
    }
    print_char(10);
}

fn read_hostname() {
    u8 buf[512];
    u64 n = 0;
    u64 i = 0;
    u64 fd = sys_open("/proc/sys/kernel/hostname", O_RDONLY, 0);
    hostid:hostname[0] = 0;
    if (syscall_error(fd) == 1) {
        return;
    }
    n = sys_read(fd, buf*adr, 511);
    sys_close(fd);
    if (syscall_error(n) == 1) {
        return;
    }
    while (i < n && buf[i] != 0 && buf[i] != 10 && buf[i] != 13 && i + 1 < 256) {
        hostid:hostname[i] = buf[i];
        i = i + 1;
    }
    hostid:hostname[i] = 0;
}

fn lower(u8 c) -> u8 {
    if (c >= 65 && c <= 90) {
        return((u8)(c + 32));
    }
    return(c);
}

fn name_eq(u8* token, u64 tlen, u8* name) -> u64 {
    u64 i = 0;
    while (i < tlen && name[i] != 0) {
        if (lower(token[i]) != lower(name[i])) {
            return(0);
        }
        i = i + 1;
    }
    if (i != tlen || name[i] != 0) {
        return(0);
    }
    return(1);
}

// Parse a dotted-quad token; on success fills hostid:octets and returns 1.
fn parse_ipv4(u8* tok, u64 tlen) -> u64 {
    u64 part = 0;
    u64 val = 0;
    u64 digits = 0;
    u64 i = 0;
    u64 c = 0;
    while (i <= tlen) {
        if (i == tlen || tok[i] == 46) {
            if (digits == 0 || val > 255 || part >= 4) {
                return(0);
            }
            hostid:octets[part] = val;
            part = part + 1;
            val = 0;
            digits = 0;
        } else {
            c = (u64)tok[i];
            if (c < 48 || c > 57) {
                return(0);
            }
            val = val * 10 + c - 48;
            digits = digits + 1;
            if (val > 255) {
                return(0);
            }
        }
        i = i + 1;
    }
    if (part != 4) {
        return(0);
    }
    return(1);
}

fn hex_val(u8 c) -> u64 {
    if (c >= 48 && c <= 57) {
        return((u64)(c - 48));
    }
    if (c >= 97 && c <= 102) {
        return((u64)(c - 87));
    }
    if (c >= 65 && c <= 70) {
        return((u64)(c - 55));
    }
    return(64);
}

// Parse "hhhh:hhhh" (1-4 hex digits each) into octets.
fn parse_two_hex(u8* s, u64 n) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 digits = 0;
    u64 hv = 0;
    u64 part = 0;
    while (i <= n) {
        if (i == n || s[i] == 58) {
            if (digits == 0 || digits > 4 || part >= 2) {
                return(0);
            }
            if (part == 0) {
                hostid:octets[0] = v >> 8;
                hostid:octets[1] = v & 255;
            } else {
                hostid:octets[2] = v >> 8;
                hostid:octets[3] = v & 255;
            }
            part = part + 1;
            v = 0;
            digits = 0;
        } else {
            hv = hex_val(s[i]);
            if (hv > 15) {
                return(0);
            }
            v = (v << 4) | hv;
            digits = digits + 1;
        }
        i = i + 1;
    }
    if (part != 2) {
        return(0);
    }
    return(1);
}

// glibc files-NSS answers AF_INET queries from IPv6 entries too:
// ::1 becomes 127.0.0.1 and ::ffff:a.b.c.d becomes a.b.c.d.
fn parse_addr_token(u8* tok, u64 tlen) -> u64 {
    u64 i = 0;
    u64 colons = 0;
    u64 ok = 1;
    if (parse_ipv4(tok, tlen) == 1) {
        return(1);
    }
    // loopback forms: ::1, ::0001, 0:0:0:0:0:0:0:1, ...
    if (tlen >= 3 && tok[tlen - 1] == 49) {
        i = 0;
        while (i < tlen - 1) {
            if (tok[i] == 58) {
                colons = colons + 1;
            } else if (tok[i] != 48) {
                ok = 0;
            }
            i = i + 1;
        }
        if (ok == 1 && colons >= 2) {
            hostid:octets[0] = 127;
            hostid:octets[1] = 0;
            hostid:octets[2] = 0;
            hostid:octets[3] = 1;
            return(1);
        }
    }
    // ::ffff:a.b.c.d and 0:0:0:0:0:ffff:a.b.c.d
    if (tlen > 7 && lower(tok[2]) == 102 && lower(tok[3]) == 102 && lower(tok[4]) == 102 && lower(tok[5]) == 102 && tok[6] == 58 && tok[0] == 58 && tok[1] == 58) {
        if (parse_ipv4(tok + 7, tlen - 7) == 1) {
            return(1);
        }
    }
    if (tlen > 16 && tok[0] == 48 && tok[1] == 58 && tok[2] == 48 && tok[3] == 58 && tok[4] == 48 && tok[5] == 58 && tok[6] == 48 && tok[7] == 58 && tok[8] == 48 && tok[9] == 58 && lower(tok[10]) == 102 && lower(tok[11]) == 102 && lower(tok[12]) == 102 && lower(tok[13]) == 102 && tok[14] == 58) {
        if (parse_ipv4(tok + 15, tlen - 15) == 1) {
            return(1);
        }
        if (parse_two_hex(tok + 15, tlen - 15) == 1) {
            return(1);
        }
    }
    if (tlen > 7 && lower(tok[2]) == 102 && lower(tok[3]) == 102 && lower(tok[4]) == 102 && lower(tok[5]) == 102 && tok[6] == 58 && tok[0] == 58 && tok[1] == 58) {
        if (parse_two_hex(tok + 7, tlen - 7) == 1) {
            return(1);
        }
    }
    return(0);
}

fn lookup_hosts() {
    u64 fd = sys_open("/etc/hosts", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    u64 tstart = 0;
    u64 tlen = 0;
    u64 idx = 0;
    u64 is_ip = 0;
    if (syscall_error(fd) == 1) {
        return;
    }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        if (hostid:hostname[0] == 0) {
            break;
        }
        i = 0;
        idx = 0;
        is_ip = 0;
        while (line[i] != 0) {
            while (line[i] == 32 || line[i] == 9) {
                i = i + 1;
            }
            if (line[i] == 0 || line[i] == 35) {
                break;
            }
            tstart = i;
            while (line[i] != 0 && line[i] != 32 && line[i] != 9) {
                i = i + 1;
            }
            tlen = i - tstart;
            if (idx == 0) {
                is_ip = parse_addr_token(line*adr + tstart, tlen);
                if (is_ip == 0) {
                    break;
                }
                idx = 1;
            } else if (name_eq(line*adr + tstart, tlen, hostid:hostname*adr) == 1) {
                hostid:found = 1;
                sys_close(fd);
                return;
            }
        }
    }
    sys_close(fd);
}

// Is token[0..tlen] a prefix of the NUL-terminated word?
fn is_prefix_of(u8* token, u64 tlen, u8* word) -> u64 {
    u64 i = 0;
    if (tlen == 0) {
        return(0);
    }
    while (i < tlen) {
        if (token[i] != word[i]) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn err_unrecognized(u8* arg) -> u64 {
    eprint("hostid: unrecognized option '");
    eprint(arg);
    eprint("'\n");
    print_error_tail();
    return(1);
}

fn err_no_argument(u8* canonical) -> u64 {
    eprint("hostid: option '--");
    eprint(canonical);
    eprint("' doesn't allow an argument\n");
    print_error_tail();
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u8* extra = null;
    u64 end_opts = 0;
    u64 namelen = 0;
    u64 has_eq = 0;
    u64 is_help = 0;
    u64 j = 0;
    hostid:found = 0;
    hostid:octets[0] = 0;
    hostid:octets[1] = 0;
    hostid:octets[2] = 0;
    hostid:octets[3] = 0;
    while (i < argc) {
        a = get_arg(argv, i);
        if (end_opts == 0 && strcmp(a, "--") == 0) {
            end_opts = 1;
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && a[0] == 45 && a[1] == 45 && a[2] != 0) {
            namelen = strlen(a + 2);
            has_eq = 0;
            is_help = 0;
            j = 0;
            while (j < namelen) {
                if (a[2 + j] == 61) {
                    has_eq = 1;
                    namelen = j;
                    break;
                }
                j = j + 1;
            }
            if (namelen == 0) {
                eprint("hostid: option '");
                eprint(a);
                eprint("' is ambiguous; possibilities: '--help' '--version'\n");
                print_error_tail();
                return(1);
            }
            if (is_prefix_of(a + 2, namelen, "help") == 1) {
                is_help = 1;
            } else if (is_prefix_of(a + 2, namelen, "version") == 0) {
                return(err_unrecognized(a));
            }
            if (has_eq == 1) {
                if (is_help == 1) {
                    return(err_no_argument("help"));
                }
                return(err_no_argument("version"));
            }
            if (is_help == 1) {
                print_help();
                return(0);
            }
            print_version();
            return(0);
        }
        if (end_opts == 0 && a[0] == 45 && a[1] != 0 && a[1] != 45) {
            eprint("hostid: invalid option -- '");
            eprint_char(a[1]);
            eprint("'\n");
            print_error_tail();
            return(1);
        }
        if (extra == null) {
            extra = a;
        }
        i = i + 1;
    }
    if (extra != null) {
        eprint("hostid: extra operand ");
        eprint_char(226);
        eprint_char(128);
        eprint_char(152);
        eprint(extra);
        eprint_char(226);
        eprint_char(128);
        eprint_char(153);
        eprint("\n");
        print_error_tail();
        return(1);
    }
    read_hostname();
    lookup_hosts();
    if (hostid:found == 1) {
        u64 v = (hostid:octets[1] << 24) | (hostid:octets[0] << 16) | (hostid:octets[3] << 8) | hostid:octets[2];
        print_hex8(v);
    } else {
        print_hex8(0);
    }
    return(0);
}
