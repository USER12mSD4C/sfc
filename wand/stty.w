sc.true
// stty - print or change terminal characteristics (Wand port)
//
// Supports: -a/--all display, -g/--save stty-readable output, restoring
// -g output as an operand, -F/--file device selection, size/rows/cols,
// speed/ispeed/ospeed (via TCGETS2), line, min/time, control-character
// settings, boolean flag modes, and the sane/raw/cooked/pass8/evenp/
// oddp/parity combination modes. Termios is read/written with the
// TCGETS2/TCSETS2 ioctls like glibc tcgetattr/tcsetattr, so split
// speeds and cflag presentation match GNU stty.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

sect.stty
    u8 tbuf[44];
    u8 wbuf[44];
    u8 rbuf[44];
    u64 fd = 0;
    u64 dirty = 0;
    u64 failed = 0;
    u8* devname = null;
    u8* prog_full = null;
    u8* prog_base = null;
    u64 outcol = 0;
    u64 outwidth = 80;
    u64 wsrows = 0;
    u64 wscols = 0;
    u64 drain_g = 1;
    u64 validate = 0;
    u64 g_bother = 0;
    u64 g_speed_mismatch = 0;
    u64 init_isp = 0;
    u64 init_osp = 0;
EOS

fn eprint_char(u8 c) {
    u8 b[1];
    b[0] = c;
    write_all(2, b*adr, 1);
}

fn eprint_num(u64 v) {
    u8 b[32];
    utoa(v, b*adr);
    eprint(b*adr);
}

fn print_num(u64 v) {
    u8 b[32];
    utoa(v, b*adr);
    print_string(b*adr);
}

fn print_hex(u64 v) {
    u8 buf[24];
    u64 i = 0;
    u64 n = 0;
    u8 tmp[24];
    if (v == 0) {
        print_char(48);
        return;
    }
    while (v > 0) {
        u64 d = v & 15;
        if (d < 10) {
            tmp[n] = (u8)(48 + d);
        } else {
            tmp[n] = (u8)(97 + d - 10);
        }
        n = n + 1;
        v = v >> 4;
    }
    i = n;
    while (i > 0) {
        i = i - 1;
        print_char(tmp[i]);
    }
    buf[0] = 0;
}

fn try_help_line() {
    eprint("Try '");
    eprint(stty:prog_full);
    eprint(" --help' for more information.\n");
}

fn print_help() {
    print_string("Usage: stty [-F device] [-a | -g] [settings...]\nPrint or change terminal characteristics.\n\n  -a, --all          print all current settings in human-readable form\n  -g, --save         print all current settings in stty-readable form\n  -F, --file DEVICE  open and use the given device rather than stdin\n\nSettings are special modes: sane, raw, cooked, pass8, evenp, oddp,\nparity, size, rows, columns (cols), speed, ispeed, ospeed, line, min,\ntime and control characters (intr, quit, erase, kill, eof, eol, eol2,\nswtch, start, stop, susp, rprnt, werase, lnext, discard), plus boolean\nterminal flags (echo, icanon, isig, ixon, icrnl, opost, ...) which may\nalso be negated with a leading '-'.\n");
}

fn print_version() {
    print_string("stty (sfc wand coreutils) 1.0\n");
}

fn get32(u8* buf, u64 off) -> u64 {
    return(((u64)buf[off]) | ((u64)buf[off + 1] << 8) | ((u64)buf[off + 2] << 16) | ((u64)buf[off + 3] << 24));
}

fn put32(u8* buf, u64 off, u64 v) {
    buf[off] = (u8)(v & 255);
    buf[off + 1] = (u8)((v >> 8) & 255);
    buf[off + 2] = (u8)((v >> 16) & 255);
    buf[off + 3] = (u8)((v >> 24) & 255);
}

fn is_blank(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
        return(1);
    }
    return(0);
}

fn hex_val(u8 c) -> u64 {
    if (c >= 48 && c <= 57) { return((u64)(c - 48)); }
    if (c >= 97 && c <= 102) { return((u64)(c - 87)); }
    if (c >= 65 && c <= 70) { return((u64)(c - 55)); }
    return(64);
}

// strtoumax-style unsigned parse (decimal). Returns 1 ok, 2 range error,
// 0 invalid. Leading blanks and '+' allowed, trailing blanks allowed.
fn parse_uint_full(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] == 43) { i = i + 1; }
    while (s[i] >= 48 && s[i] <= 57) {
        u64 d = (u64)(s[i] - 48);
        if (v > (18446744073709551615 - d) / 10) { ovf = 1; }
        v = v * 10 + d;
        any = 1;
        i = i + 1;
    }
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (any == 0 || s[i] != 0) {
        return(0);
    }
    if (ovf == 1) {
        return(2);
    }
    out = v;
    return(1);
}

// Baud rate tables. encode_kernel_speed(v) -> CBAUD field value (kernel
// encoding incl. CBAUDEX bit 0x1000); 0x1000 (BOTHER) if not standard.
fn speed_std_idx(u64 v) -> i64 {
    if (v == 0) { return(0); }
    if (v == 50) { return(1); }
    if (v == 75) { return(2); }
    if (v == 110) { return(3); }
    if (v == 134) { return(4); }
    if (v == 150) { return(5); }
    if (v == 200) { return(6); }
    if (v == 300) { return(7); }
    if (v == 600) { return(8); }
    if (v == 1200) { return(9); }
    if (v == 1800) { return(10); }
    if (v == 2400) { return(11); }
    if (v == 4800) { return(12); }
    if (v == 9600) { return(13); }
    if (v == 19200) { return(14); }
    if (v == 38400) { return(15); }
    return(-1);
}

fn speed_ext_idx(u64 v) -> i64 {
    if (v == 57600) { return(1); }
    if (v == 115200) { return(2); }
    if (v == 230400) { return(3); }
    if (v == 460800) { return(4); }
    if (v == 500000) { return(5); }
    if (v == 576000) { return(6); }
    if (v == 921600) { return(7); }
    if (v == 1000000) { return(8); }
    if (v == 1152000) { return(9); }
    if (v == 1500000) { return(10); }
    if (v == 2000000) { return(11); }
    if (v == 2500000) { return(12); }
    if (v == 3000000) { return(13); }
    if (v == 3500000) { return(14); }
    if (v == 4000000) { return(15); }
    return(-1);
}

fn speed_at_std(i64 idx) -> u64 {
    if (idx == 0) { return(0); }
    if (idx == 1) { return(50); }
    if (idx == 2) { return(75); }
    if (idx == 3) { return(110); }
    if (idx == 4) { return(134); }
    if (idx == 5) { return(150); }
    if (idx == 6) { return(200); }
    if (idx == 7) { return(300); }
    if (idx == 8) { return(600); }
    if (idx == 9) { return(1200); }
    if (idx == 10) { return(1800); }
    if (idx == 11) { return(2400); }
    if (idx == 12) { return(4800); }
    if (idx == 13) { return(9600); }
    if (idx == 14) { return(19200); }
    return(38400);
}

fn speed_at_ext(i64 idx) -> u64 {
    if (idx == 1) { return(57600); }
    if (idx == 2) { return(115200); }
    if (idx == 3) { return(230400); }
    if (idx == 4) { return(460800); }
    if (idx == 5) { return(500000); }
    if (idx == 6) { return(576000); }
    if (idx == 7) { return(921600); }
    if (idx == 8) { return(1000000); }
    if (idx == 9) { return(1152000); }
    if (idx == 10) { return(1500000); }
    if (idx == 11) { return(2000000); }
    if (idx == 12) { return(2500000); }
    if (idx == 13) { return(3000000); }
    if (idx == 14) { return(3500000); }
    return(4000000);
}

fn baud_field_kernel(u64 v) -> u64 {
    i64 idx = speed_std_idx(v);
    i64 eidx = 0;
    if (idx >= 0) {
        return((u64)idx);
    }
    eidx = speed_ext_idx(v);
    if (eidx >= 0) {
        return((u64)(4096 + eidx));
    }
    return(4096);
}

// glibc cflag translation from the kernel termios2 contents, matching
// what glibc tcgetattr presents (and GNU stty prints).
fn glibc_cflag() -> u64 {
    u64 kc = get32(stty:tbuf*adr, 8);
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    u64 baud = 0;
    u64 g = 0;
    if (isp == osp) {
        baud = kc & 4111;
        g = (kc & ~4111) | baud | (baud << 16);
        return(g);
    }
    return(kc);
}

fn set_kernel_baud() {
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    u64 kc = get32(stty:tbuf*adr, 8);
    u64 baud = 0;
    if (isp == osp) {
        baud = baud_field_kernel(isp);
    } else {
        baud = 4096;
    }
    put32(stty:tbuf*adr, 8, (kc & ~4111) | baud);
}

fn read_winsize() -> u64 {
    u8 ws[8];
    u64 r = sys_ioctl(stty:fd, 21523, ws*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    stty:wsrows = (u64)ws[0] | ((u64)ws[1] << 8);
    stty:wscols = (u64)ws[2] | ((u64)ws[3] << 8);
    return(1);
}

fn write_winsize() -> u64 {
    u8 ws[8];
    u64 r = 0;
    u64 xpix = 0;
    u64 ypix = 0;
    r = sys_ioctl(stty:fd, 21523, ws*adr);
    if (syscall_error(r) == 0) {
        xpix = (u64)ws[4] | ((u64)ws[5] << 8);
        ypix = (u64)ws[6] | ((u64)ws[7] << 8);
    }
    ws[0] = (u8)(stty:wsrows & 255);
    ws[1] = (u8)((stty:wsrows >> 8) & 255);
    ws[2] = (u8)(stty:wscols & 255);
    ws[3] = (u8)((stty:wscols >> 8) & 255);
    ws[4] = (u8)(xpix & 255);
    ws[5] = (u8)((xpix >> 8) & 255);
    ws[6] = (u8)(ypix & 255);
    ws[7] = (u8)((ypix >> 8) & 255);
    r = sys_ioctl(stty:fd, 21524, ws*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn out_token(u8* s) {
    u64 len = strlen(s);
    if (stty:outcol > 0) {
        if (stty:outcol + 1 + len > stty:outwidth) {
            print_char(10);
            stty:outcol = 0;
        } else {
            print_char(32);
            stty:outcol = stty:outcol + 1;
        }
    }
    print_string(s);
    stty:outcol = stty:outcol + len;
}

fn out_newline() {
    print_char(10);
    stty:outcol = 0;
}

fn flag_token(u8* buf, u8* name, u64 set_flag) {
    u64 i = 0;
    u64 j = 0;
    if (set_flag == 0) {
        buf[0] = 45;
        i = 1;
    }
    while (name[j] != 0) {
        buf[i] = name[j];
        i = i + 1;
        j = j + 1;
    }
    buf[i] = 0;
    out_token(buf);
}

fn cc_display(u8* buf, u64 v) {
    if (v == 0) {
        buf[0] = 60;
        buf[1] = 117;
        buf[2] = 110;
        buf[3] = 100;
        buf[4] = 101;
        buf[5] = 102;
        buf[6] = 62;
        buf[7] = 0;
        return;
    }
    if (v == 127) {
        buf[0] = 94;
        buf[1] = 63;
        buf[2] = 0;
        return;
    }
    if (v < 32) {
        buf[0] = 94;
        buf[1] = (u8)(v + 64);
        buf[2] = 0;
        return;
    }
    buf[0] = (u8)v;
    buf[1] = 0;
}


fn cc_disp_name(u64 i) -> u8* {
    if (i == 0) { return("intr"); }
    if (i == 1) { return("quit"); }
    if (i == 2) { return("erase"); }
    if (i == 3) { return("kill"); }
    if (i == 4) { return("eof"); }
    if (i == 5) { return("eol"); }
    if (i == 6) { return("eol2"); }
    if (i == 7) { return("swtch"); }
    if (i == 8) { return("start"); }
    if (i == 9) { return("stop"); }
    if (i == 10) { return("susp"); }
    if (i == 11) { return("rprnt"); }
    if (i == 12) { return("werase"); }
    if (i == 13) { return("lnext"); }
    return("discard");
}

fn cc_disp_idx(u64 i) -> u64 {
    if (i == 0) { return(0); }
    if (i == 1) { return(1); }
    if (i == 2) { return(2); }
    if (i == 3) { return(3); }
    if (i == 4) { return(4); }
    if (i == 5) { return(11); }
    if (i == 6) { return(16); }
    if (i == 7) { return(7); }
    if (i == 8) { return(8); }
    if (i == 9) { return(9); }
    if (i == 10) { return(10); }
    if (i == 11) { return(12); }
    if (i == 12) { return(14); }
    if (i == 13) { return(15); }
    return(13);
}

fn display_all() {
    u8 tok[128];
    u8 name[32];
    u8 ws[8];
    u64 wr = 0;
    u64 wc = 0;
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    u64 iflag = get32(stty:tbuf*adr, 0);
    u64 oflag = get32(stty:tbuf*adr, 4);
    u64 cflag = glibc_cflag();
    u64 lflag = get32(stty:tbuf*adr, 12);
    u64 i = 0;
    u64 v = 0;
    u64 cs = 0;
    u8 nb[32];
    u8 cb[8];
    u64 k = 0;
    // output width: stdout tty winsize else 80
    stty:outwidth = 80;
    stty:outcol = 0;
    wr = sys_ioctl(1, 21523, ws*adr);
    if (ff_isatty(1) == 1 && syscall_error(wr) == 0) {
        wc = (u64)ws[2] | ((u64)ws[3] << 8);
        if (wc > 0) {
            stty:outwidth = wc;
        }
    }
    if (isp == osp) {
        utoa(isp, nb*adr);
        tok[0] = 0;
        strcat(tok*adr, "speed ");
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
    } else {
        tok[0] = 0;
        strcat(tok*adr, "ispeed ");
        utoa(isp, nb*adr);
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
        tok[0] = 0;
        strcat(tok*adr, "ospeed ");
        utoa(osp, nb*adr);
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
    }
    read_winsize();
    tok[0] = 0;
    strcat(tok*adr, "rows ");
    utoa(stty:wsrows, nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "columns ");
    utoa(stty:wscols, nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "line = ");
    utoa((u64)stty:tbuf[16], nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    out_newline();
    while (i < 15) {
        cc_display(cb*adr, (u64)stty:tbuf[17 + cc_disp_idx(i)]);
        tok[0] = 0;
        strcat(tok*adr, cc_disp_name(i));
        strcat(tok*adr, " = ");
        strcat(tok*adr, cb*adr);
        strcat(tok*adr, ";");
        out_token(tok*adr);
        i = i + 1;
    }
    if (stty:outcol > 80) {
        out_newline();
    }
    tok[0] = 0;
    strcat(tok*adr, "min = ");
    utoa((u64)stty:tbuf[17 + 6], nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "time = ");
    utoa((u64)stty:tbuf[17 + 5], nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    out_newline();
    // cflag group
    flag_token(name*adr, "parenb", (cflag >> 8) & 1);
    flag_token(name*adr, "parodd", (cflag >> 9) & 1);
    flag_token(name*adr, "cmspar", (cflag >> 30) & 1);
    cs = (cflag >> 4) & 3;
    tok[0] = 0;
    strcat(tok*adr, "cs");
    if (cs == 0) { strcat(tok*adr, "5"); }
    if (cs == 1) { strcat(tok*adr, "6"); }
    if (cs == 2) { strcat(tok*adr, "7"); }
    if (cs == 3) { strcat(tok*adr, "8"); }
    out_token(tok*adr);
    flag_token(name*adr, "hupcl", (cflag >> 10) & 1);
    flag_token(name*adr, "cstopb", (cflag >> 6) & 1);
    flag_token(name*adr, "cread", (cflag >> 7) & 1);
    flag_token(name*adr, "clocal", (cflag >> 11) & 1);
    flag_token(name*adr, "crtscts", (cflag >> 31) & 1);
    out_newline();
    // iflag group
    flag_token(name*adr, "ignbrk", iflag & 1);
    flag_token(name*adr, "brkint", (iflag >> 1) & 1);
    flag_token(name*adr, "ignpar", (iflag >> 2) & 1);
    flag_token(name*adr, "parmrk", (iflag >> 3) & 1);
    flag_token(name*adr, "inpck", (iflag >> 4) & 1);
    flag_token(name*adr, "istrip", (iflag >> 5) & 1);
    flag_token(name*adr, "inlcr", (iflag >> 6) & 1);
    flag_token(name*adr, "igncr", (iflag >> 7) & 1);
    flag_token(name*adr, "icrnl", (iflag >> 8) & 1);
    flag_token(name*adr, "ixon", (iflag >> 10) & 1);
    flag_token(name*adr, "ixoff", (iflag >> 12) & 1);
    flag_token(name*adr, "iuclc", (iflag >> 9) & 1);
    flag_token(name*adr, "ixany", (iflag >> 11) & 1);
    flag_token(name*adr, "imaxbel", (iflag >> 13) & 1);
    flag_token(name*adr, "iutf8", (iflag >> 14) & 1);
    out_newline();
    // oflag group
    flag_token(name*adr, "opost", oflag & 1);
    flag_token(name*adr, "olcuc", (oflag >> 1) & 1);
    flag_token(name*adr, "ocrnl", (oflag >> 3) & 1);
    flag_token(name*adr, "onlcr", (oflag >> 2) & 1);
    flag_token(name*adr, "onocr", (oflag >> 4) & 1);
    flag_token(name*adr, "onlret", (oflag >> 5) & 1);
    flag_token(name*adr, "ofill", (oflag >> 6) & 1);
    flag_token(name*adr, "ofdel", (oflag >> 7) & 1);
    tok[0] = 0;
    strcat(tok*adr, "nl");
    if (oflag & 256) { strcat(tok*adr, "1"); } else { strcat(tok*adr, "0"); }
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "cr");
    v = (oflag >> 9) & 3;
    utoa(v, nb*adr);
    strcat(tok*adr, nb*adr);
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "tab");
    v = oflag & 7168;
    if (v == 0) { strcat(tok*adr, "0"); }
    if (v == 1024) { strcat(tok*adr, "1"); }
    if (v == 2048) { strcat(tok*adr, "2"); }
    if (v >= 6144) { strcat(tok*adr, "3"); }
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "bs");
    if (oflag & 8192) { strcat(tok*adr, "1"); } else { strcat(tok*adr, "0"); }
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "vt");
    if (oflag & 16384) { strcat(tok*adr, "1"); } else { strcat(tok*adr, "0"); }
    out_token(tok*adr);
    tok[0] = 0;
    strcat(tok*adr, "ff");
    if (oflag & 32768) { strcat(tok*adr, "1"); } else { strcat(tok*adr, "0"); }
    out_token(tok*adr);
    out_newline();
    // lflag group
    flag_token(name*adr, "isig", lflag & 1);
    flag_token(name*adr, "icanon", (lflag >> 1) & 1);
    flag_token(name*adr, "iexten", (lflag >> 15) & 1);
    flag_token(name*adr, "echo", (lflag >> 3) & 1);
    flag_token(name*adr, "echoe", (lflag >> 4) & 1);
    flag_token(name*adr, "echok", (lflag >> 5) & 1);
    flag_token(name*adr, "echonl", (lflag >> 6) & 1);
    flag_token(name*adr, "noflsh", (lflag >> 7) & 1);
    flag_token(name*adr, "xcase", (lflag >> 2) & 1);
    flag_token(name*adr, "tostop", (lflag >> 8) & 1);
    flag_token(name*adr, "echoprt", (lflag >> 10) & 1);
    flag_token(name*adr, "echoctl", (lflag >> 9) & 1);
    flag_token(name*adr, "echoke", (lflag >> 11) & 1);
    flag_token(name*adr, "flusho", (lflag >> 12) & 1);
    flag_token(name*adr, "extproc", (lflag >> 16) & 1);
    out_newline();
    k = 0;
}

fn display_g() {
    u64 i = 0;
    u64 first = 1;
    u64 vals_lo = 0;
    print_hex(get32(stty:tbuf*adr, 0));
    print_char(58);
    print_hex(get32(stty:tbuf*adr, 4));
    print_char(58);
    print_hex(glibc_cflag());
    print_char(58);
    print_hex(get32(stty:tbuf*adr, 12));
    while (i < 19) {
        print_char(58);
        print_hex((u64)stty:tbuf[17 + i]);
        i = i + 1;
    }
    while (i < 32) {
        print_char(58);
        print_char(48);
        i = i + 1;
    }
    print_char(10);
    first = 0;
    vals_lo = first;
}

fn ff_isatty(u64 fd) -> u64 {
    u8 tbuf[64];
    u64 r = sys_ioctl(fd, 0x5401, tbuf*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn apply_flag_bits(u64 off, u64 set_mask, u64 clear_mask) {
    u64 v = get32(stty:tbuf*adr, off);
    v = (v & ~clear_mask) | set_mask;
    put32(stty:tbuf*adr, off, v);
    stty:dirty = 1;
}

fn apply_named_flag(u8* name, u64 on) -> u64 {
    u64 off = 0;
    u64 bit = 0;
    u64 found = 1;
    if (strcmp(name, "ignbrk") == 0) { off = 0; bit = 1; }
    else if (strcmp(name, "brkint") == 0) { off = 0; bit = 2; }
    else if (strcmp(name, "ignpar") == 0) { off = 0; bit = 4; }
    else if (strcmp(name, "parmrk") == 0) { off = 0; bit = 8; }
    else if (strcmp(name, "inpck") == 0) { off = 0; bit = 16; }
    else if (strcmp(name, "istrip") == 0) { off = 0; bit = 32; }
    else if (strcmp(name, "inlcr") == 0) { off = 0; bit = 64; }
    else if (strcmp(name, "igncr") == 0) { off = 0; bit = 128; }
    else if (strcmp(name, "icrnl") == 0) { off = 0; bit = 256; }
    else if (strcmp(name, "iuclc") == 0) { off = 0; bit = 512; }
    else if (strcmp(name, "ixon") == 0) { off = 0; bit = 1024; }
    else if (strcmp(name, "ixany") == 0) { off = 0; bit = 2048; }
    else if (strcmp(name, "ixoff") == 0) { off = 0; bit = 4096; }
    else if (strcmp(name, "imaxbel") == 0) { off = 0; bit = 8192; }
    else if (strcmp(name, "iutf8") == 0) { off = 0; bit = 16384; }
    else if (strcmp(name, "opost") == 0) { off = 4; bit = 1; }
    else if (strcmp(name, "olcuc") == 0) { off = 4; bit = 2; }
    else if (strcmp(name, "onlcr") == 0) { off = 4; bit = 4; }
    else if (strcmp(name, "ocrnl") == 0) { off = 4; bit = 8; }
    else if (strcmp(name, "onocr") == 0) { off = 4; bit = 16; }
    else if (strcmp(name, "onlret") == 0) { off = 4; bit = 32; }
    else if (strcmp(name, "ofill") == 0) { off = 4; bit = 64; }
    else if (strcmp(name, "ofdel") == 0) { off = 4; bit = 128; }
    else if (strcmp(name, "parenb") == 0) { off = 8; bit = 256; }
    else if (strcmp(name, "parodd") == 0) { off = 8; bit = 512; }
    else if (strcmp(name, "cmspar") == 0) { off = 8; bit = 1073741824; }
    else if (strcmp(name, "hupcl") == 0) { off = 8; bit = 1024; }
    else if (strcmp(name, "cstopb") == 0) { off = 8; bit = 64; }
    else if (strcmp(name, "cread") == 0) { off = 8; bit = 128; }
    else if (strcmp(name, "clocal") == 0) { off = 8; bit = 2048; }
    else if (strcmp(name, "crtscts") == 0) { off = 8; bit = 2147483648; }
    else if (strcmp(name, "isig") == 0) { off = 12; bit = 1; }
    else if (strcmp(name, "icanon") == 0) { off = 12; bit = 2; }
    else if (strcmp(name, "xcase") == 0) { off = 12; bit = 4; }
    else if (strcmp(name, "echo") == 0) { off = 12; bit = 8; }
    else if (strcmp(name, "echoe") == 0) { off = 12; bit = 16; }
    else if (strcmp(name, "echok") == 0) { off = 12; bit = 32; }
    else if (strcmp(name, "echonl") == 0) { off = 12; bit = 64; }
    else if (strcmp(name, "noflsh") == 0) { off = 12; bit = 128; }
    else if (strcmp(name, "tostop") == 0) { off = 12; bit = 256; }
    else if (strcmp(name, "echoctl") == 0) { off = 12; bit = 512; }
    else if (strcmp(name, "echoprt") == 0) { off = 12; bit = 1024; }
    else if (strcmp(name, "echoke") == 0) { off = 12; bit = 2048; }
    else if (strcmp(name, "flusho") == 0) { off = 12; bit = 4096; }
    else if (strcmp(name, "pendin") == 0) { off = 12; bit = 16384; }
    else if (strcmp(name, "iexten") == 0) { off = 12; bit = 32768; }
    else if (strcmp(name, "extproc") == 0) { off = 12; bit = 65536; }
    else { found = 0; }
    if (found == 0) {
        return(0);
    }
    if (on == 1) {
        apply_flag_bits(off, bit, 0);
    } else {
        apply_flag_bits(off, 0, bit);
    }
    return(1);
}

fn apply_sane() {
    u64 dfl[19];
    u64 i = 0;
    dfl[0] = 3;
    dfl[1] = 28;
    dfl[2] = 127;
    dfl[3] = 21;
    dfl[4] = 4;
    dfl[5] = 0;
    dfl[6] = 1;
    dfl[7] = 0;
    dfl[8] = 17;
    dfl[9] = 19;
    dfl[10] = 26;
    dfl[11] = 0;
    dfl[12] = 18;
    dfl[13] = 15;
    dfl[14] = 23;
    dfl[15] = 22;
    dfl[16] = 0;
    dfl[17] = 0;
    dfl[18] = 0;
    apply_flag_bits(0, 8450, 23233);
    apply_flag_bits(4, 5, 65530);
    apply_flag_bits(12, 35387, 67012);
    apply_flag_bits(8, 128, 0);
    while (i < 19) {
        stty:tbuf[17 + i] = (u8)dfl[i];
        i = i + 1;
    }
    stty:dirty = 1;
}

fn apply_raw() {
    apply_flag_bits(0, 0, 32767);
    apply_flag_bits(4, 0, 1);
    apply_flag_bits(12, 0, 7);
    apply_flag_bits(8, 48, 256 + 48);
    stty:tbuf[17 + 6] = 1;
    stty:tbuf[17 + 5] = 0;
    stty:dirty = 1;
}

fn apply_cooked() {
    apply_flag_bits(0, 1318, 0);
    stty:tbuf[17 + 4] = 4;
    stty:tbuf[17 + 11] = 0;
    apply_flag_bits(4, 1, 0);
    apply_flag_bits(12, 3, 0);
}

fn cc_index(u8* name) -> i64 {
    if (strcmp(name, "intr") == 0) { return(0); }
    if (strcmp(name, "quit") == 0) { return(1); }
    if (strcmp(name, "erase") == 0) { return(2); }
    if (strcmp(name, "kill") == 0) { return(3); }
    if (strcmp(name, "eof") == 0) { return(4); }
    if (strcmp(name, "time") == 0) { return(5); }
    if (strcmp(name, "min") == 0) { return(6); }
    if (strcmp(name, "swtch") == 0) { return(7); }
    if (strcmp(name, "start") == 0) { return(8); }
    if (strcmp(name, "stop") == 0) { return(9); }
    if (strcmp(name, "susp") == 0) { return(10); }
    if (strcmp(name, "eol") == 0) { return(11); }
    if (strcmp(name, "rprnt") == 0) { return(12); }
    if (strcmp(name, "discard") == 0) { return(13); }
    if (strcmp(name, "werase") == 0) { return(14); }
    if (strcmp(name, "lnext") == 0) { return(15); }
    if (strcmp(name, "eol2") == 0) { return(16); }
    return(-1);
}

// Parse a control-character value. 1 = ok (*out set), 0 = invalid,
// 2 = range error (message gets the ERANGE suffix).
fn parse_cc_value(u8* s, u64* out*o) -> u64 {
    u64 len = strlen(s);
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    u64 neg = 0;
    u64 base = 10;
    u64 d = 0;
    if (strcmp(s, "undef") == 0) {
        out = 0;
        return(1);
    }
    if (len == 0) {
        out = 0;
        return(1);
    }
    if (len == 1) {
        out = (u64)s[0];
        return(1);
    }
    if (len == 2 && s[0] == 94 && s[1] == 45) {
        out = 0;
        return(1);
    }
    if (len == 2 && s[0] == 94) {
        if (s[1] == 63) {
            out = 127;
        } else {
            out = (u64)(s[1] & 31);
        }
        return(1);
    }
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] == 43) {
        i = i + 1;
    } else if (s[i] == 45) {
        neg = 1;
        i = i + 1;
    }
    if (s[i] == 48 && (s[i + 1] == 120 || s[i + 1] == 88)) {
        base = 16;
        i = i + 2;
    } else if (s[i] == 48 && (s[i + 1] == 98 || s[i + 1] == 66)) {
        base = 2;
        i = i + 2;
    } else if (s[i] == 48 && s[i + 1] >= 48 && s[i + 1] <= 57) {
        base = 8;
    }
    while (s[i] != 0) {
        d = hex_val(s[i]);
        if (d >= base) {
            break;
        }
        if (v > (18446744073709551615 - d) / base) { ovf = 1; }
        v = v * base + d;
        any = 1;
        i = i + 1;
    }
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (any == 0 || s[i] != 0) {
        return(0);
    }
    if (neg == 1) {
        if (v == 0) {
            out = 0;
            return(1);
        }
        return(0);
    }
    if (ovf == 1 || v > 255) {
        return(2);
    }
    out = v;
    return(1);
}

// Base-0 unsigned parse (strtol base 0 style): 0x hex, 0b binary,
// leading 0 octal, else decimal. 1 ok, 2 range (overflow), 0 invalid.
fn parse_base0_uint(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    u64 base = 10;
    u64 d = 0;
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] == 43) { i = i + 1; }
    if (s[i] == 48 && (s[i + 1] == 120 || s[i + 1] == 88)) {
        base = 16;
        i = i + 2;
    } else if (s[i] == 48 && (s[i + 1] == 98 || s[i + 1] == 66)) {
        base = 2;
        i = i + 2;
    } else if (s[i] == 48 && s[i + 1] >= 48 && s[i + 1] <= 57) {
        base = 8;
    }
    while (s[i] != 0) {
        d = hex_val(s[i]);
        if (d >= base) {
            break;
        }
        if (v > (18446744073709551615 - d) / base) { ovf = 1; }
        v = v * base + d;
        any = 1;
        i = i + 1;
    }
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (any == 0 || s[i] != 0) {
        return(0);
    }
    if (ovf == 1) {
        return(2);
    }
    out = v;
    return(1);
}

fn err_invalid_int(u8* arg, u64 range) -> u64 {
    eprint(stty:prog_base);
    eprint(": invalid integer argument: ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(arg);
    eprint_char(226);
    eprint_char(128);
    eprint_char(153);
    if (range == 1) {
        eprint(": Value too large for defined data type");
    }
    eprint("\n");
    return(1);
}

fn err_missing_arg(u8* name) -> u64 {
    eprint(stty:prog_base);
    eprint(": missing argument to ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(name);
    eprint_char(226);
    eprint_char(128);
    eprint_char(153);
    eprint("\n");
    try_help_line();
    return(1);
}

fn err_invalid_arg(u8* arg) -> u64 {
    eprint(stty:prog_base);
    eprint(": invalid argument ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(arg);
    eprint_char(226);
    eprint_char(128);
    eprint_char(153);
    eprint("\n");
    try_help_line();
    return(1);
}

fn decode_obaud(u64 v) -> u64 {
    u64 idx = v & 15;
    if ((v & 4096) != 0 && idx == 0) {
        return(0);
    }
    if ((v & 4096) != 0) {
        return(speed_at_ext((i64)idx));
    }
    return(speed_at_std((i64)idx));
}

fn decode_ibaud(u64 gc) -> u64 {
    u64 idx = (gc >> 16) & 15;
    if ((gc & 268435456) != 0) {
        if (idx == 0) {
            return(0);
        }
        return(speed_at_ext((i64)idx));
    }
    return(speed_at_std((i64)idx));
}

// Parse and apply stty-readable (-g) operand. Returns 1 ok, 0 malformed.
fn apply_g_operand(u8* s) -> u64 {
    u64 i = 0;
    u64 field = 0;
    u64 v = 0;
    u64 any = 0;
    u64 isp = 0;
    u64 osp = 0;
    u64 kc = 0;
    while (1) {
        v = 0;
        any = 0;
        while (hex_val(s[i]) < 16) {
            v = (v << 4) | hex_val(s[i]);
            any = 1;
            i = i + 1;
        }
        if (any == 0 || field >= 36) {
            return(0);
        }
        if (field == 0) {
            put32(stty:tbuf*adr, 0, v);
        } else if (field == 1) {
            put32(stty:tbuf*adr, 4, v);
        } else if (field == 2) {
            if ((v & 4111) == 4096 || ((v & 268435456) != 0 && ((v >> 16) & 15) == 0)) {
                stty:g_bother = 1;
            }
            osp = decode_obaud(v);
            isp = decode_ibaud(v);
            put32(stty:tbuf*adr, 36, isp);
            put32(stty:tbuf*adr, 40, osp);
            kc = get32(stty:tbuf*adr, 8);
            put32(stty:tbuf*adr, 8, (v & ~4111 & ~983040 & ~268435456) | baud_field_kernel(osp));
            if (isp != osp) {
                kc = get32(stty:tbuf*adr, 8);
                put32(stty:tbuf*adr, 8, (kc & ~4111) | 4096);
            }
            if (stty:validate == 0 && (isp != stty:init_isp || osp != stty:init_osp)) {
                stty:g_speed_mismatch = 1;
            }
        } else if (field == 3) {
            put32(stty:tbuf*adr, 12, v);
        } else if (field >= 4 && field < 23) {
            stty:tbuf[17 + (field - 4)] = (u8)(v & 255);
        }
        field = field + 1;
        if (s[i] == 0) {
            break;
        }
        if (s[i] != 58) {
            return(0);
        }
        i = i + 1;
        if (s[i] == 0) {
            return(0);
        }
    }
    if (field < 4) {
        return(0);
    }
    stty:dirty = 1;
    return(1);
}

fn has_colon(u8* s) -> u64 {
    u64 i = 0;
    while (s[i] != 0) {
        if (s[i] == 58) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

// Delay/size field modes. Returns 1 if handled.
fn apply_delay_mode(u8* name) -> u64 {
    u64 oflag = get32(stty:tbuf*adr, 4);
    u64 cflag = 0;
    if (strcmp(name, "nl0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~256); }
    else if (strcmp(name, "nl1") == 0) { put32(stty:tbuf*adr, 4, oflag | 256); }
    else if (strcmp(name, "cr0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~1536); }
    else if (strcmp(name, "cr1") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~1536) | 512); }
    else if (strcmp(name, "cr2") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~1536) | 1024); }
    else if (strcmp(name, "cr3") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~1536) | 1536); }
    else if (strcmp(name, "tab0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~7168); }
    else if (strcmp(name, "tab1") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~7168) | 1024); }
    else if (strcmp(name, "tab2") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~7168) | 2048); }
    else if (strcmp(name, "tab3") == 0) { put32(stty:tbuf*adr, 4, (oflag & ~7168) | 6144); }
    else if (strcmp(name, "tabs") == 0) { put32(stty:tbuf*adr, 4, oflag & ~7168); }
    else if (strcmp(name, "bs0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~8192); }
    else if (strcmp(name, "bs1") == 0) { put32(stty:tbuf*adr, 4, oflag | 8192); }
    else if (strcmp(name, "vt0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~16384); }
    else if (strcmp(name, "vt1") == 0) { put32(stty:tbuf*adr, 4, oflag | 16384); }
    else if (strcmp(name, "ff0") == 0) { put32(stty:tbuf*adr, 4, oflag & ~32768); }
    else if (strcmp(name, "ff1") == 0) { put32(stty:tbuf*adr, 4, oflag | 32768); }
    else if (strcmp(name, "cs5") == 0 || strcmp(name, "cs6") == 0 || strcmp(name, "cs7") == 0 || strcmp(name, "cs8") == 0) {
        cflag = get32(stty:tbuf*adr, 8);
        cflag = cflag & ~48;
        if (strcmp(name, "cs6") == 0) { cflag = cflag | 16; }
        if (strcmp(name, "cs7") == 0) { cflag = cflag | 32; }
        if (strcmp(name, "cs8") == 0) { cflag = cflag | 48; }
        put32(stty:tbuf*adr, 8, cflag);
    } else {
        return(0);
    }
    stty:dirty = 1;
    return(1);
}

fn print_speeds() {
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    if (isp == osp) {
        print_num(isp);
        print_char(10);
    } else {
        print_num(isp);
        print_char(32);
        print_num(osp);
        print_char(10);
    }
}

// Process one mode operand (with following arg consumption).
// Returns 0 ok, 1 error (message already printed).
fn process_mode(u64 argc, u64 argv, u64 at, u64* next_at*o) -> u64 {
    u8* a = get_arg(argv, at);
    u8* name = a;
    u8* arg = null;
    u64 neg = 0;
    u64 v = 0;
    u64 pr = 0;
    i64 cci = -1;
    next_at = at + 1;
    if (a[0] == 45 && a[1] != 0) {
        neg = 1;
        name = a + 1;
    }
    if (has_colon(name) == 1 && neg == 0) {
        if (apply_g_operand(name) == 1) {
            return(0);
        }
        return(err_invalid_arg(a));
    }
    if (strcmp(name, "size") == 0 && neg == 0) {
        if (stty:validate == 0) {
            read_winsize();
            print_num(stty:wsrows);
            print_char(32);
            print_num(stty:wscols);
            print_char(10);
        }
        return(0);
    }
    cci = cc_index(name);
    if (cci >= 0 && neg == 0) {
        if (strcmp(name, "min") == 0 || strcmp(name, "time") == 0) {
            if (at + 1 >= argc) {
                return(err_missing_arg(name));
            }
            arg = get_arg(argv, at + 1);
            next_at = at + 2;
            pr = parse_base0_uint(arg, v*adr);
            if (pr == 0) {
                return(err_invalid_int(arg, 0));
            }
            if (pr == 2 || v > 255) {
                return(err_invalid_int(arg, 1));
            }
            stty:tbuf[17 + (u64)cci] = (u8)v;
            stty:dirty = 1;
            return(0);
        }
        if (at + 1 >= argc) {
            return(err_missing_arg(name));
        }
        arg = get_arg(argv, at + 1);
        next_at = at + 2;
        pr = parse_cc_value(arg, v*adr);
        if (pr == 0) {
            return(err_invalid_int(arg, 0));
        }
        if (pr == 2) {
            return(err_invalid_int(arg, 1));
        }
        stty:tbuf[17 + (u64)cci] = (u8)v;
        stty:dirty = 1;
        return(0);
    }
    if (neg == 0 && (strcmp(name, "rows") == 0 || strcmp(name, "cols") == 0 || strcmp(name, "columns") == 0)) {
        if (at + 1 >= argc) {
            return(err_missing_arg(name));
        }
        arg = get_arg(argv, at + 1);
        next_at = at + 2;
        pr = parse_base0_uint(arg, v*adr);
        if (pr == 0) {
            return(err_invalid_int(arg, 0));
        }
        if (pr == 2) {
            return(err_invalid_int(arg, 1));
        }
        if (stty:validate == 0) {
            read_winsize();
            if (strcmp(name, "rows") == 0) {
                stty:wsrows = v;
            } else {
                stty:wscols = v;
            }
            write_winsize();
        }
        return(0);
    }
    if (neg == 0 && strcmp(name, "line") == 0) {
        if (at + 1 >= argc) {
            return(err_missing_arg(name));
        }
        arg = get_arg(argv, at + 1);
        next_at = at + 2;
        pr = parse_base0_uint(arg, v*adr);
        if (pr == 0) {
            return(err_invalid_int(arg, 0));
        }
        if (pr == 2 || v > 255) {
            if (stty:validate == 1) {
                u64 rep = 0;
                while (rep < 2) {
                    eprint(stty:prog_base);
                    eprint(": invalid line discipline ");
                    eprint_char(226);
                    eprint_char(128);
                    eprint_char(152);
                    eprint(arg);
                    eprint_char(226);
                    eprint_char(128);
                    eprint_char(153);
                    eprint(": Value too large for defined data type\n");
                    rep = rep + 1;
                }
            }
            return(0);
        }
        stty:tbuf[16] = (u8)v;
        stty:dirty = 1;
        return(0);
    }
    if (neg == 0 && strcmp(name, "speed") == 0) {
        // GNU `speed` only prints; a following number is a separate
        // numeric mode operand that sets both speeds.
        if (stty:validate == 0) {
            print_speeds();
        }
        return(0);
    }
    if (neg == 0 && (strcmp(name, "ispeed") == 0 || strcmp(name, "ospeed") == 0)) {
        if (at + 1 >= argc) {
            return(err_missing_arg(name));
        }
        arg = get_arg(argv, at + 1);
        next_at = at + 2;
        pr = parse_base0_uint(arg, v*adr);
        if (pr != 1 || v > 4294967295) {
            eprint(stty:prog_base);
            eprint(": invalid ");
            eprint(name);
            eprint(" ");
            eprint_char(226);
            eprint_char(128);
            eprint_char(152);
            eprint(arg);
            eprint_char(226);
            eprint_char(128);
            eprint_char(153);
            eprint("\n");
            try_help_line();
            return(1);
        }
        if (strcmp(name, "ispeed") == 0) {
            put32(stty:tbuf*adr, 36, v);
        } else {
            put32(stty:tbuf*adr, 40, v);
        }
        set_kernel_baud();
        stty:dirty = 1;
        return(0);
    }
    if (neg == 0 && parse_base0_uint(name, v*adr) == 1 && v <= 4294967295) {
        // bare numeric operand: set both speeds, no output
        put32(stty:tbuf*adr, 36, v);
        put32(stty:tbuf*adr, 40, v);
        set_kernel_baud();
        stty:dirty = 1;
        return(0);
    }
    if (neg == 0) {
        if (strcmp(name, "sane") == 0) {
            apply_sane();
            return(0);
        }
        if (strcmp(name, "raw") == 0) {
            apply_raw();
            return(0);
        }
        if (strcmp(name, "cooked") == 0) {
            apply_cooked();
            return(0);
        }
        if (strcmp(name, "pass8") == 0) {
            apply_flag_bits(0, 0, 32);
            apply_flag_bits(8, 48, 256 + 48);
            return(0);
        }
        if (strcmp(name, "evenp") == 0 || strcmp(name, "parity") == 0) {
            apply_flag_bits(8, 256 + 32, 512 + 48);
            return(0);
        }
        if (strcmp(name, "oddp") == 0) {
            apply_flag_bits(8, 256 + 512 + 32, 48);
            return(0);
        }
        if (strcmp(name, "litout") == 0) {
            apply_flag_bits(0, 0, 32);
            apply_flag_bits(4, 0, 1);
            apply_flag_bits(8, 48, 256 + 48);
            return(0);
        }
        if (strcmp(name, "nl") == 0) {
            apply_flag_bits(0, 0, 256);
            apply_flag_bits(4, 0, 4);
            return(0);
        }
        if (strcmp(name, "cbreak") == 0) {
            apply_flag_bits(12, 0, 2);
            return(0);
        }
        if (strcmp(name, "crt") == 0) {
            apply_flag_bits(12, 16 + 512 + 2048, 0);
            return(0);
        }
        if (strcmp(name, "dec") == 0) {
            apply_flag_bits(12, 16 + 512 + 2048, 0);
            apply_flag_bits(0, 0, 2048);
            stty:tbuf[17 + 0] = 3;
            stty:tbuf[17 + 2] = 127;
            stty:tbuf[17 + 3] = 21;
            stty:dirty = 1;
            return(0);
        }
        if (strcmp(name, "ek") == 0) {
            stty:tbuf[17 + 2] = 127;
            stty:tbuf[17 + 3] = 21;
            stty:dirty = 1;
            return(0);
        }
        if (strcmp(name, "drain") == 0) {
            stty:drain_g = 1;
            return(0);
        }
        if (strcmp(name, "lcase") == 0 || strcmp(name, "LCASE") == 0) {
            apply_flag_bits(12, 4, 0);
            apply_flag_bits(0, 512, 0);
            apply_flag_bits(4, 2, 0);
            return(0);
        }
        if (strcmp(name, "crtkill") == 0) {
            apply_flag_bits(12, 2048, 0);
            return(0);
        }
        if (strcmp(name, "decctlq") == 0) {
            apply_flag_bits(0, 0, 2048);
            return(0);
        }
        if (apply_delay_mode(name) == 1) {
            return(0);
        }
    }
    if (neg == 1 && strcmp(name, "raw") == 0) {
        apply_cooked();
        return(0);
    }
    if (neg == 1 && strcmp(name, "cooked") == 0) {
        apply_raw();
        return(0);
    }
    if (neg == 1 && strcmp(name, "parity") == 0 || neg == 1 && strcmp(name, "evenp") == 0 || neg == 1 && strcmp(name, "oddp") == 0) {
        apply_flag_bits(8, 48, 256 + 48);
        return(0);
    }
    if (neg == 1 && strcmp(name, "pass8") == 0) {
        apply_flag_bits(0, 32, 0);
        apply_flag_bits(8, 256 + 32, 48);
        return(0);
    }
    if (neg == 1 && strcmp(name, "litout") == 0) {
        apply_flag_bits(0, 32, 0);
        apply_flag_bits(4, 1, 0);
        apply_flag_bits(8, 256 + 32, 48);
        return(0);
    }
    if (neg == 1 && strcmp(name, "nl") == 0) {
        apply_flag_bits(0, 256, 64 + 128);
        apply_flag_bits(4, 4, 8 + 32);
        return(0);
    }
    if (neg == 1 && strcmp(name, "tabs") == 0) {
        apply_flag_bits(4, 6144, 7168);
        return(0);
    }
    if (neg == 1 && strcmp(name, "cbreak") == 0) {
        apply_flag_bits(12, 2, 0);
        return(0);
    }
    if (neg == 1 && strcmp(name, "drain") == 0) {
        stty:drain_g = 0;
        return(0);
    }
    if (neg == 1 && (strcmp(name, "lcase") == 0 || strcmp(name, "LCASE") == 0)) {
        apply_flag_bits(12, 0, 4);
        apply_flag_bits(0, 0, 512);
        apply_flag_bits(4, 0, 2);
        return(0);
    }
    if (neg == 1 && strcmp(name, "decctlq") == 0) {
        apply_flag_bits(0, 2048, 0);
        return(0);
    }
    if (neg == 1 && strcmp(name, "crtkill") == 0) {
        apply_flag_bits(12, 0, 2048);
        return(0);
    }
    if (strcmp(name, "hup") == 0) { name = "hupcl"; }
    if (strcmp(name, "tandem") == 0) { name = "ixoff"; }
    if (strcmp(name, "ctlecho") == 0) { name = "echoctl"; }
    if (strcmp(name, "crterase") == 0) { name = "echoe"; }
    if (strcmp(name, "prterase") == 0) { name = "echoprt"; }
    v = 1;
    if (neg == 1) {
        v = 0;
    }
    if (apply_named_flag(name, v) == 1) {
        return(0);
    }
    return(err_invalid_arg(a));
}


fn cc_sane_default(u64 idx) -> u64 {
    if (idx == 0) { return(3); }
    if (idx == 1) { return(28); }
    if (idx == 2) { return(127); }
    if (idx == 3) { return(21); }
    if (idx == 4) { return(4); }
    if (idx == 6) { return(1); }
    if (idx == 8) { return(17); }
    if (idx == 9) { return(19); }
    if (idx == 10) { return(26); }
    if (idx == 12) { return(18); }
    if (idx == 13) { return(15); }
    if (idx == 14) { return(23); }
    if (idx == 15) { return(22); }
    return(0);
}

fn display_deviations() {
    u8 tok[128];
    u8 name[32];
    u8 ws[8];
    u8 cb[8];
    u8 nb[32];
    u64 wr = 0;
    u64 wc = 0;
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    u64 iflag = get32(stty:tbuf*adr, 0);
    u64 oflag = get32(stty:tbuf*adr, 4);
    u64 cflag = get32(stty:tbuf*adr, 8);
    u64 lflag = get32(stty:tbuf*adr, 12);
    u64 i = 0;
    u64 idx = 0;
    u64 cur = 0;
    u64 sv = 0;
    u64 any = 0;
    stty:outwidth = 80;
    stty:outcol = 0;
    wr = sys_ioctl(1, 21523, ws*adr);
    if (ff_isatty(1) == 1 && syscall_error(wr) == 0) {
        wc = (u64)ws[2] | ((u64)ws[3] << 8);
        if (wc > 0) {
            stty:outwidth = wc;
        }
    }
    if (isp == osp) {
        tok[0] = 0;
        strcat(tok*adr, "speed ");
        utoa(isp, nb*adr);
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
    } else {
        tok[0] = 0;
        strcat(tok*adr, "ispeed ");
        utoa(isp, nb*adr);
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
        tok[0] = 0;
        strcat(tok*adr, "ospeed ");
        utoa(osp, nb*adr);
        strcat(tok*adr, nb*adr);
        strcat(tok*adr, " baud;");
        out_token(tok*adr);
    }
    tok[0] = 0;
    strcat(tok*adr, "line = ");
    utoa((u64)stty:tbuf[16], nb*adr);
    strcat(tok*adr, nb*adr);
    strcat(tok*adr, ";");
    out_token(tok*adr);
    out_newline();
    // control-character deviations from sane defaults
    any = 0;
    i = 0;
    while (i < 15) {
        idx = cc_disp_idx(i);
        cur = (u64)stty:tbuf[17 + idx];
        if (cur != cc_sane_default(idx)) {
            cc_display(cb*adr, cur);
            tok[0] = 0;
            strcat(tok*adr, cc_disp_name(i));
            strcat(tok*adr, " = ");
            strcat(tok*adr, cb*adr);
            strcat(tok*adr, ";");
            out_token(tok*adr);
            any = 1;
        }
        i = i + 1;
    }
    if (any == 1) {
        out_newline();
    }
    // cflag deviations: sane only forces cread on
    if ((cflag & 128) == 0) {
        flag_token(name*adr, "cread", 0);
        out_newline();
    }
    // iflag deviations (sane value per bit; preserved bits never differ)
    any = 0;
    if (((iflag >> 0) & 1) != 0) { flag_token(name*adr, "ignbrk", 1); any = 1; }
    if (((iflag >> 1) & 1) != 1) { flag_token(name*adr, "brkint", 0); any = 1; }
    if (((iflag >> 6) & 1) != 0) { flag_token(name*adr, "inlcr", 1); any = 1; }
    if (((iflag >> 7) & 1) != 0) { flag_token(name*adr, "igncr", 1); any = 1; }
    if (((iflag >> 8) & 1) != 1) { flag_token(name*adr, "icrnl", 0); any = 1; }
    if (((iflag >> 12) & 1) != 0) { flag_token(name*adr, "ixoff", 1); any = 1; }
    if (((iflag >> 9) & 1) != 0) { flag_token(name*adr, "iuclc", 1); any = 1; }
    if (((iflag >> 11) & 1) != 0) { flag_token(name*adr, "ixany", 1); any = 1; }
    if (((iflag >> 13) & 1) != 1) { flag_token(name*adr, "imaxbel", 0); any = 1; }
    if (((iflag >> 14) & 1) != 0) { flag_token(name*adr, "iutf8", 1); any = 1; }
    if (any == 1) {
        out_newline();
    }
    // oflag deviations
    any = 0;
    if ((oflag & 1) != 1) { flag_token(name*adr, "opost", 0); any = 1; }
    if (((oflag >> 1) & 1) != 0) { flag_token(name*adr, "olcuc", 1); any = 1; }
    if (((oflag >> 3) & 1) != 0) { flag_token(name*adr, "ocrnl", 1); any = 1; }
    if (((oflag >> 2) & 1) != 1) { flag_token(name*adr, "onlcr", 0); any = 1; }
    if (((oflag >> 4) & 1) != 0) { flag_token(name*adr, "onocr", 1); any = 1; }
    if (((oflag >> 5) & 1) != 0) { flag_token(name*adr, "onlret", 1); any = 1; }
    if (((oflag >> 6) & 1) != 0) { flag_token(name*adr, "ofill", 1); any = 1; }
    if (((oflag >> 7) & 1) != 0) { flag_token(name*adr, "ofdel", 1); any = 1; }
    if ((oflag & 256) != 0) {
        tok[0] = 0;
        strcat(tok*adr, "nl1");
        out_token(tok*adr);
        any = 1;
    }
    sv = (oflag >> 9) & 3;
    if (sv != 0) {
        tok[0] = 0;
        strcat(tok*adr, "cr");
        utoa(sv, nb*adr);
        strcat(tok*adr, nb*adr);
        out_token(tok*adr);
        any = 1;
    }
    sv = oflag & 7168;
    if (sv != 0) {
        tok[0] = 0;
        strcat(tok*adr, "tab");
        if (sv == 1024) { strcat(tok*adr, "1"); }
        if (sv == 2048) { strcat(tok*adr, "2"); }
        if (sv >= 6144) { strcat(tok*adr, "3"); }
        out_token(tok*adr);
        any = 1;
    }
    if ((oflag & 8192) != 0) {
        tok[0] = 0;
        strcat(tok*adr, "bs1");
        out_token(tok*adr);
        any = 1;
    }
    if ((oflag & 16384) != 0) {
        tok[0] = 0;
        strcat(tok*adr, "vt1");
        out_token(tok*adr);
        any = 1;
    }
    if ((oflag & 32768) != 0) {
        tok[0] = 0;
        strcat(tok*adr, "ff1");
        out_token(tok*adr);
        any = 1;
    }
    if (any == 1) {
        out_newline();
    }
    // lflag deviations
    any = 0;
    cur = lflag & 1;
    if (cur != 1) { flag_token(name*adr, "isig", cur); any = 1; }
    cur = (lflag >> 1) & 1;
    if (cur != 1) { flag_token(name*adr, "icanon", cur); any = 1; }
    cur = (lflag >> 15) & 1;
    if (cur != 1) { flag_token(name*adr, "iexten", cur); any = 1; }
    cur = (lflag >> 3) & 1;
    if (cur != 1) { flag_token(name*adr, "echo", cur); any = 1; }
    cur = (lflag >> 4) & 1;
    if (cur != 1) { flag_token(name*adr, "echoe", cur); any = 1; }
    cur = (lflag >> 5) & 1;
    if (cur != 1) { flag_token(name*adr, "echok", cur); any = 1; }
    cur = (lflag >> 6) & 1;
    if (cur != 0) { flag_token(name*adr, "echonl", cur); any = 1; }
    cur = (lflag >> 7) & 1;
    if (cur != 0) { flag_token(name*adr, "noflsh", cur); any = 1; }
    cur = (lflag >> 2) & 1;
    if (cur != 0) { flag_token(name*adr, "xcase", cur); any = 1; }
    cur = (lflag >> 8) & 1;
    if (cur != 0) { flag_token(name*adr, "tostop", cur); any = 1; }
    cur = (lflag >> 10) & 1;
    if (cur != 0) { flag_token(name*adr, "echoprt", cur); any = 1; }
    cur = (lflag >> 9) & 1;
    if (cur != 1) { flag_token(name*adr, "echoctl", cur); any = 1; }
    cur = (lflag >> 11) & 1;
    if (cur != 1) { flag_token(name*adr, "echoke", cur); any = 1; }
    cur = (lflag >> 12) & 1;
    if (cur != 0) { flag_token(name*adr, "flusho", cur); any = 1; }
    cur = (lflag >> 16) & 1;
    if (cur != 0) { flag_token(name*adr, "extproc", cur); any = 1; }
    if (any == 1) {
        out_newline();
    }
}


fn obauder_of(u64 v) -> u64 {
    return(baud_field_kernel(v));
}

fn glibc_cflag_of(u8* buf) -> u64 {
    u64 kc = get32(buf, 8);
    u64 isp = get32(buf, 36);
    u64 osp = get32(buf, 40);
    u64 baud = 0;
    u64 g = 0;
    if (isp == osp) {
        baud = kc & 4111;
        g = (kc & ~4111) | baud | (baud << 16);
        return(g);
    }
    return(kc);
}

// Build the buffer to hand to TCSETSW2: glibc tcsetattr writes the
// cflag in glibc form (CBAUDEX/CIBAUD bits) when speeds are split.
fn build_write_buf() {
    u64 isp = get32(stty:tbuf*adr, 36);
    u64 osp = get32(stty:tbuf*adr, 40);
    u64 kc = get32(stty:tbuf*adr, 8);
    u64 base = kc & ~4111 & ~983040 & ~268435456;
    u64 wc = 0;
    u64 i = 0;
    while (i < 44) {
        stty:wbuf[i] = stty:tbuf[i];
        i = i + 1;
    }
    if (isp == osp) {
        wc = base | baud_field_kernel(isp);
    } else {
        wc = base | obauder_of(osp) | (baud_field_kernel(isp) << 16);
    }
    put32(stty:wbuf*adr, 8, wc);
}

fn verify_applied() -> u64 {
    u64 i = 0;
    u64 r = sys_ioctl(stty:fd, 0x802C542A, stty:rbuf*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    if (get32(stty:rbuf*adr, 0) != get32(stty:wbuf*adr, 0)) { return(0); }
    if (get32(stty:rbuf*adr, 4) != get32(stty:wbuf*adr, 4)) { return(0); }
    if (get32(stty:rbuf*adr, 12) != get32(stty:wbuf*adr, 12)) { return(0); }
    if (stty:rbuf[16] != stty:wbuf[16]) { return(0); }
    while (i < 19) {
        if (stty:rbuf[17 + i] != stty:wbuf[17 + i]) { return(0); }
        i = i + 1;
    }
    if (glibc_cflag_of(stty:rbuf*adr) != glibc_cflag_of(stty:wbuf*adr)) { return(0); }
    if (get32(stty:rbuf*adr, 36) != get32(stty:wbuf*adr, 36)) { return(0); }
    if (get32(stty:rbuf*adr, 40) != get32(stty:wbuf*adr, 40)) { return(0); }
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u64 style_all = 0;
    u64 style_save = 0;
    u8* device = null;
    u64 end_opts = 0;
    u64 opidx[1024];
    u64 nops = 0;
    u64 j = 0;
    u64 r = 0;
    u64 at = 0;
    u64 next_at = 0;
    u64 rc = 0;
    stty:prog_full = get_arg(argv, 0);
    stty:prog_base = stty:prog_full;
    i = 0;
    while (stty:prog_full[i] != 0) {
        if (stty:prog_full[i] == 47) {
            stty:prog_base = stty:prog_full + i + 1;
        }
        i = i + 1;
    }
    i = 1;
    while (i < argc) {
        a = get_arg(argv, i);
        if (end_opts == 0 && strcmp(a, "--") == 0) {
            end_opts = 1;
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && strcmp(a, "--help") == 0) {
            print_help();
            return(0);
        }
        if (end_opts == 0 && strcmp(a, "--version") == 0) {
            print_version();
            return(0);
        }
        if (end_opts == 0 && (strcmp(a, "-a") == 0 || strcmp(a, "--all") == 0)) {
            style_all = 1;
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && (strcmp(a, "-g") == 0 || strcmp(a, "--save") == 0)) {
            style_save = 1;
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && a[0] == 45 && a[1] == 45) {
            // --file forms
            if (strncmp(a, "--file=", 7) == 0) {
                device = a + 7;
                i = i + 1;
                continue;
            }
            if (strcmp(a, "--file") == 0 && i + 1 < argc) {
                device = get_arg(argv, i + 1);
                i = i + 2;
                continue;
            }
        }
        if (end_opts == 0 && a[0] == 45 && a[1] == 70) {
            // -F forms
            if (a[2] != 0) {
                device = a + 2;
                i = i + 1;
                continue;
            }
            if (i + 1 < argc) {
                device = get_arg(argv, i + 1);
                i = i + 2;
                continue;
            }
        }
        if (end_opts == 0 && a[0] == 45 && a[1] != 45 && a[1] != 0 && a[2] != 0) {
            // -a/-g cluster?
            j = 1;
            while (a[j] == 97 || a[j] == 103) { j = j + 1; }
            if (a[j] == 0) {
                j = 1;
                while (a[j] != 0) {
                    if (a[j] == 97) { style_all = 1; }
                    if (a[j] == 103) { style_save = 1; }
                    j = j + 1;
                }
                i = i + 1;
                continue;
            }
            if (a[1] == 97 || a[1] == 103) {
                if (a[1] == 97) { style_all = 1; }
                if (a[1] == 103) { style_save = 1; }
                if (nops < 1024) {
                    opidx[nops] = i;
                    nops = nops + 1;
                }
                i = i + 1;
                continue;
            }
        }
        if (strcmp(a, "drain") == 0) {
            stty:drain_g = 1;
            i = i + 1;
            continue;
        }
        if (strcmp(a, "-drain") == 0) {
            stty:drain_g = 0;
            i = i + 1;
            continue;
        }
        if (nops < 1024) {
            opidx[nops] = i;
            nops = nops + 1;
        }
        i = i + 1;
    }
    if (style_all == 1 && style_save == 1) {
        eprint(stty:prog_base);
        eprint(": the options for verbose and stty-readable output styles are\nmutually exclusive\n");
        return(1);
    }
    if ((style_all == 1 || style_save == 1) && nops > 0) {
        eprint(stty:prog_base);
        eprint(": when specifying an output style, modes may not be set\n");
        return(1);
    }
    // Validation pass: GNU reports mode errors before touching the
    // device, and printing modes (size/speed) must not fire if a later
    // operand is invalid.
    stty:validate = 1;
    at = 0;
    while (at < nops) {
        j = opidx[at];
        if (process_mode(argc, argv, j, next_at*adr) == 1) {
            return(1);
        }
        at = at + 1;
        while (at < nops && opidx[at] < next_at) {
            at = at + 1;
        }
    }
    stty:validate = 0;
    stty:dirty = 0;
    stty:g_speed_mismatch = 0;
    stty:g_bother = 0;
    if (device != null) {
        stty:devname = device;
        stty:fd = sys_open(device, 2, 0);
        if (syscall_error(stty:fd) == 1) {
            stty:fd = sys_open(device, 0, 0);
        }
        if (syscall_error(stty:fd) == 1) {
            u64 e = 0 - stty:fd;
            eprint(stty:prog_base);
            eprint(": ");
            eprint(device);
            eprint(": ");
            eprint(strerror(e));
            eprint("\n");
            return(1);
        }
    } else {
        stty:devname = "'standard input'";
        stty:fd = 0;
    }
    r = sys_ioctl(stty:fd, 0x802C542A, stty:tbuf*adr);
    stty:init_isp = get32(stty:tbuf*adr, 36);
    stty:init_osp = get32(stty:tbuf*adr, 40);
    if (syscall_error(r) == 1) {
        eprint(stty:prog_base);
        eprint(": ");
        eprint(stty:devname);
        eprint(": ");
        eprint(strerror(0 - r));
        eprint("\n");
        return(1);
    }
    if (style_all == 1) {
        display_all();
        return(0);
    }
    if (style_save == 1) {
        display_g();
        return(0);
    }
    if (nops == 0) {
        display_deviations();
        return(0);
    }
    at = 0;
    while (at < nops) {
        j = opidx[at];
        if (process_mode(argc, argv, j, next_at*adr) == 1) {
            return(1);
        }
        // skip operands consumed as mode arguments
        at = at + 1;
        while (at < nops && opidx[at] < next_at) {
            at = at + 1;
        }
    }
    if (stty:dirty == 1) {
        u64 bother_zero = 0;
        build_write_buf();
        if ((get32(stty:wbuf*adr, 8) & 4111) == 4096 && get32(stty:wbuf*adr, 36) == 0 && get32(stty:wbuf*adr, 40) == 0) {
            bother_zero = 1;
        }
        if (stty:g_bother == 1) {
            r = 1;
        } else {
            r = sys_ioctl(stty:fd, 0x402C542B, stty:wbuf*adr);
        }
        if (syscall_error(r) == 1 || bother_zero == 1 || stty:g_speed_mismatch == 1 || verify_applied() == 0) {
            eprint(stty:prog_base);
            eprint(": ");
            eprint(stty:devname);
            eprint(": unable to perform all requested operations\n");
            return(1);
        }
    }
    if (device != null) {
        sys_close(stty:fd);
    }
    return(rc);
}
