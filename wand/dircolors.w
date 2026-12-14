sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.dircolors
    u8 fbuf[1048576];
    u8 line[4096];
    u8 kw[64];
    u8 val[2048];
    u64 tlen = 0;
    u64 lineno = 0;
    u64 apply = 1;
    u64 last_was_term = 0;
    u64 emit = 1;
    u64 had_error = 0;
    u8* fname = "stdin";
    u8* term_val = null;
    u8* cterm_val = null;
EOS

fn db_chunk1() -> u8* {
    return("\043 Configuration file for dircolors, a utility to help you set the\n\043 LS_COLORS environment variable used by GNU ls with the --color option.\n\043 Copyright (C) 1996-2026 Free Software Foundation, Inc.\n\043 Copying and distribution of this file, with or without modification,\n\043 are permitted provided the copyright notice and this notice are preserved.\n\043\n\043 The keywords COLOR, OPTIONS, and EIGHTBIT (honored by the\n\043 slackware version of dircolors) are recognized but ignored.\n\043 You can copy this file to .dir_colors in your $HOME directory to override\n\043 the system defaults.\n\043 Global config options can be specified before TERM or COLORTERM entries\n\043 ===================================================================\n\043 Terminal filters\n\043 ===================================================================\n\043 Below are TERM or COLORTERM entries, which can be glob patterns, which\n\043 restrict following config to systems with matching environment variables.\nCOLORTERM ?*\nTERM Eterm\nTERM ansi\nTERM *color*\nTERM con[0-9]*x[0-9]*\nTERM cons25\n");
}

fn db_chunk2() -> u8* {
    return("TERM console\nTERM cygwin\nTERM *direct*\nTERM dtterm\nTERM gnome\nTERM hurd\nTERM jfbterm\nTERM konsole\nTERM kterm\nTERM linux\nTERM linux-c\nTERM mlterm\nTERM putty\nTERM rxvt*\nTERM screen*\nTERM st\nTERM terminator\nTERM tmux*\nTERM vt100\nTERM vt220\nTERM xterm*\n\043 ===================================================================\n\043 Basic file attributes\n\043 ===================================================================\n\043 Below are the color init strings for the basic file types.\n\043 One can use codes for 256 or more colors supported by modern terminals.\n\043 The default color codes use the capabilities of an 8 color terminal\n\043 with some additional attributes as per the following codes:\n\043 Attribute codes:\n\043 00=none 01=bold 04=underscore 05=blink 07=reverse 08=concealed\n\043 Text color codes:\n\043 30=black 31=red 32=green 33=yellow 34=blue 35=magenta 36=cyan 37=white\n\043 Background color codes:\n\043 40=black 41=red 42=green 43=yellow 44=blue 45=magenta 46=cyan 47=white\n\043NORMAL 00 \043 no color code at all\n");
}

fn db_chunk3() -> u8* {
    return("\043FILE 00 \043 regular file: use no color at all\nRESET 0 \043 reset to \042normal\042 color\nDIR 01;34 \043 directory\nLINK 01;36 \043 symbolic link. (If you set this to 'target' instead of a\n \043 numerical value, the color is as for the file pointed to.)\nMULTIHARDLINK 00 \043 regular file with more than one link\nFIFO 40;33 \043 pipe\nSOCK 01;35 \043 socket\nDOOR 01;35 \043 door\nBLK 40;33;01 \043 block device driver\nCHR 40;33;01 \043 character device driver\nORPHAN 01;05;37;41 \043 symlink to nonexistent file, or non-stat'able file ...\nMISSING 01;05;37;41 \043 ... and the files they point to\nSETUID 37;41 \043 regular file that is setuid (u+s)\nSETGID 30;43 \043 regular file that is setgid (g+s)\nCAPABILITY 00 \043 regular file with capability (very expensive to lookup)\nSTICKY_OTHER_WRITABLE 30;42 \043 dir that is sticky and other-writable (+t,o+w)\nOTHER_WRITABLE 34;42 \043 dir that is other-writable (o+w) and not sticky\nSTICKY 37;44 \043 dir with the sticky bit set (+t) and not other-writable\n\043 This is for regular files with execute permission:\nEXEC 01;32\n");
}

fn db_chunk4() -> u8* {
    return("\043 ===================================================================\n\043 File extension attributes\n\043 ===================================================================\n\043 List any file extensions like '.gz' or '.tar' that you would like ls\n\043 to color below. Put the suffix, a space, and the color init string.\n\043 (and any comments you want to add after a '\043').\n\043 Suffixes are matched case insensitively, but if you define different\n\043 init strings for separate cases, those will be honored.\n\043\n\043 If you use DOS-style suffixes, you may want to uncomment the following:\n\043.cmd 01;32 \043 executables (bright green)\n\043.exe 01;32\n\043.com 01;32\n\043.btm 01;32\n\043.bat 01;32\n\043 Or if you want to color scripts even if they do not have the\n\043 executable bit actually set.\n\043.sh 01;32\n\043.csh 01;32\n\043 archives or compressed (bright red)\n.7z 01;31\n.ace 01;31\n.alz 01;31\n.apk 01;31\n.arc 01;31\n.arj 01;31\n.bz 01;31\n.bz2 01;31\n.cab 01;31\n.cpio 01;31\n.crate 01;31\n.deb 01;31\n.drpm 01;31\n.dwm 01;31\n.dz 01;31\n.ear 01;31\n.egg 01;31\n");
}

fn db_chunk5() -> u8* {
    return(".esd 01;31\n.gz 01;31\n.jar 01;31\n.lha 01;31\n.lrz 01;31\n.lz 01;31\n.lz4 01;31\n.lzh 01;31\n.lzma 01;31\n.lzo 01;31\n.pyz 01;31\n.rar 01;31\n.rpm 01;31\n.rz 01;31\n.sar 01;31\n.swm 01;31\n.t7z 01;31\n.tar 01;31\n.taz 01;31\n.tbz 01;31\n.tbz2 01;31\n.tgz 01;31\n.tlz 01;31\n.txz 01;31\n.tz 01;31\n.tzo 01;31\n.tzst 01;31\n.udeb 01;31\n.war 01;31\n.whl 01;31\n.wim 01;31\n.xz 01;31\n.z 01;31\n.zip 01;31\n.zoo 01;31\n.zst 01;31\n\043 image formats\n.avif 01;35\n.jpg 01;35\n.jpeg 01;35\n.jxl 01;35\n.mjpg 01;35\n.mjpeg 01;35\n.gif 01;35\n.bmp 01;35\n.pbm 01;35\n.pgm 01;35\n.ppm 01;35\n.tga 01;35\n.xbm 01;35\n.xpm 01;35\n.tif 01;35\n.tiff 01;35\n.png 01;35\n.svg 01;35\n.svgz 01;35\n.mng 01;35\n.pcx 01;35\n.mov 01;35\n.mpg 01;35\n.mpeg 01;35\n.m2v 01;35\n.mkv 01;35\n.webm 01;35\n.webp 01;35\n.ogm 01;35\n.mp4 01;35\n.m4v 01;35\n.mp4v 01;35\n.vob 01;35\n.qt 01;35\n.nuv 01;35\n.wmv 01;35\n.asf 01;35\n.rm 01;35\n.rmvb 01;35\n.flc 01;35\n.avi 01;35\n.fli 01;35\n.flv 01;35\n.gl 01;35\n.dl 01;35\n.xcf 01;35\n.xwd 01;35\n.yuv 01;35\n.cgm 01;35\n.emf 01;35\n");
}

fn db_chunk6() -> u8* {
    return("\043 https://wiki.xiph.org/MIME_Types_and_File_Extensions\n.ogv 01;35\n.ogx 01;35\n\043 Text/document files\n.cfg 00;32\n.conf 00;32\n.diff 00;32\n.doc 00;32\n.ini 00;32\n.log 00;32\n.patch 00;32\n.pdf 00;32\n.ps 00;32\n.tex 00;32\n.txt 00;32\n\043 audio formats\n.aac 00;36\n.au 00;36\n.flac 00;36\n.m4a 00;36\n.mid 00;36\n.midi 00;36\n.mka 00;36\n.mp3 00;36\n.mpc 00;36\n.ogg 00;36\n.ra 00;36\n.wav 00;36\n\043 https://wiki.xiph.org/MIME_Types_and_File_Extensions\n.oga 00;36\n.opus 00;36\n.spx 00;36\n.xspf 00;36\n\043 backup files\n*~ 00;90\n*\043 00;90\n.bak 00;90\n.crdownload 00;90\n.dpkg-dist 00;90\n.dpkg-new 00;90\n.dpkg-old 00;90\n.dpkg-tmp 00;90\n.old 00;90\n.orig 00;90\n.part 00;90\n.rej 00;90\n.rpmnew 00;90\n.rpmorig 00;90\n.rpmsave 00;90\n.swp 00;90\n.tmp 00;90\n.ucf-dist 00;90\n.ucf-new 00;90\n.ucf-old 00;90\n\043\n\043 Subsequent TERM or COLORTERM entries, can be used to add / override\n\043 config specific to those matching environment variables.\n");
}

fn print_default_db() {
    print_string(db_chunk1());
    print_string(db_chunk2());
    print_string(db_chunk3());
    print_string(db_chunk4());
    print_string(db_chunk5());
    print_string(db_chunk6());
}

fn load_default_db() -> u8* {
    dircolors:fbuf[0] = 0;
    strcat(dircolors:fbuf*adr, db_chunk1());
    strcat(dircolors:fbuf*adr, db_chunk2());
    strcat(dircolors:fbuf*adr, db_chunk3());
    strcat(dircolors:fbuf*adr, db_chunk4());
    strcat(dircolors:fbuf*adr, db_chunk5());
    strcat(dircolors:fbuf*adr, db_chunk6());
    return(dircolors:fbuf*adr);
}

fn is_ws(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 13) { return(1); }
    return(0);
}

fn glob_match(u8* pat, u8* s) -> u64 {
    u64 pi = 0;
    u64 si = 0;
    u64 star = 0;
    u64 star_s = 0;
    u64 has_star = 0;
    u64 j = 0;
    u64 neg = 0;
    u64 hit = 0;
    u64 lo = 0;
    u64 hi = 0;
    while (s[si] != 0) {
        if (pat[pi] == 42) {
            star = pi;
            star_s = si;
            has_star = 1;
            pi = pi + 1;
        } else if (pat[pi] == 63 || (pat[pi] != 0 && pat[pi] == s[si])) {
            pi = pi + 1;
            si = si + 1;
        } else if (pat[pi] == 91) {
            j = pi + 1;
            neg = 0;
            hit = 0;
            if (pat[j] == 33 || pat[j] == 94) { neg = 1; j = j + 1; }
            while (pat[j] != 0 && pat[j] != 93) {
                lo = pat[j];
                if (pat[j + 1] == 45 && pat[j + 2] != 93 && pat[j + 2] != 0) {
                    hi = pat[j + 2];
                    j = j + 3;
                } else {
                    hi = lo;
                    j = j + 1;
                }
                if (s[si] >= lo && s[si] <= hi) { hit = 1; }
            }
            if (pat[j] == 93) { j = j + 1; }
            if ((hit == 1 && neg == 0) || (hit == 0 && neg == 1)) {
                pi = j;
                si = si + 1;
            } else if (has_star == 1) {
                star_s = star_s + 1;
                si = star_s;
                pi = star + 1;
            } else {
                return(0);
            }
        } else if (has_star == 1) {
            star_s = star_s + 1;
            si = star_s;
            pi = star + 1;
        } else {
            return(0);
        }
    }
    while (pat[pi] == 42) { pi = pi + 1; }
    if (pat[pi] == 0) { return(1); }
    return(0);
}

fn code_for(u8* k) -> u8* {
    if (strcmp(k, "NORMAL") == 0) { return("no"); }
    if (strcmp(k, "FILE") == 0) { return("fi"); }
    if (strcmp(k, "RESET") == 0) { return("rs"); }
    if (strcmp(k, "DIR") == 0) { return("di"); }
    if (strcmp(k, "LINK") == 0) { return("ln"); }
    if (strcmp(k, "MULTIHARDLINK") == 0) { return("mh"); }
    if (strcmp(k, "FIFO") == 0) { return("pi"); }
    if (strcmp(k, "SOCK") == 0) { return("so"); }
    if (strcmp(k, "DOOR") == 0) { return("do"); }
    if (strcmp(k, "BLK") == 0) { return("bd"); }
    if (strcmp(k, "CHR") == 0) { return("cd"); }
    if (strcmp(k, "ORPHAN") == 0) { return("or"); }
    if (strcmp(k, "MISSING") == 0) { return("mi"); }
    if (strcmp(k, "SETUID") == 0) { return("su"); }
    if (strcmp(k, "SETGID") == 0) { return("sg"); }
    if (strcmp(k, "CAPABILITY") == 0) { return("ca"); }
    if (strcmp(k, "STICKY_OTHER_WRITABLE") == 0) { return("tw"); }
    if (strcmp(k, "OTHER_WRITABLE") == 0) { return("ow"); }
    if (strcmp(k, "STICKY") == 0) { return("st"); }
    if (strcmp(k, "EXEC") == 0) { return("ex"); }
    if (strcmp(k, "LEFTCODE") == 0) { return("lc"); }
    if (strcmp(k, "RIGHTCODE") == 0) { return("rc"); }
    if (strcmp(k, "ENDCODE") == 0) { return("ec"); }
    return(null);
}

fn match_env(u8* env_val, u8* pat) -> u64 {
    if (env_val == null) { return(0); }
    return(glob_match(pat, env_val));
}

fn parse_line(u8* ln) {
    u64 i = 0;
    u64 k = 0;
    u64 v = 0;
    u64 ve = 0;
    u8* code = null;
    while (is_ws(ln[i]) == 1) { i = i + 1; }
    if (ln[i] == 0 || ln[i] == 35) { return; }
    k = 0;
    while (ln[i] != 0 && is_ws(ln[i]) == 0 && k < 63) {
        dircolors:kw[k] = ln[i];
        i = i + 1;
        k = k + 1;
    }
    dircolors:kw[k] = 0;
    while (is_ws(ln[i]) == 1) { i = i + 1; }
    v = i;
    while (ln[i] != 0 && ln[i] != 35) { i = i + 1; }
    ve = i;
    while (ve > v && is_ws(ln[ve - 1]) == 1) { ve = ve - 1; }
    if (ve == v) {
        eprint("dircolors: ");
        eprint(dircolors:fname);
        eprint(":");
        eprint_number(dircolors:lineno);
        eprint(": invalid line;  missing second token\n");
        dircolors:had_error = 1;
        return;
    }
    k = 0;
    while (v + k < ve && k < 2047) {
        dircolors:val[k] = ln[v + k];
        k = k + 1;
    }
    dircolors:val[k] = 0;
    // Consecutive TERM/COLORTERM lines form one OR group: entries after
    // the group apply if any line in the group matches. A non-TERM entry
    // ends the group; comments and blank lines do not.
    if (strcmp(dircolors:kw*adr, "TERM") == 0) {
        if (dircolors:last_was_term == 1) {
            if (match_env(dircolors:term_val, dircolors:val*adr) == 1) { dircolors:apply = 1; }
        } else {
            dircolors:apply = match_env(dircolors:term_val, dircolors:val*adr);
        }
        dircolors:last_was_term = 1;
        return;
    }
    if (strcmp(dircolors:kw*adr, "COLORTERM") == 0) {
        if (dircolors:last_was_term == 1) {
            if (match_env(dircolors:cterm_val, dircolors:val*adr) == 1) { dircolors:apply = 1; }
        } else {
            dircolors:apply = match_env(dircolors:cterm_val, dircolors:val*adr);
        }
        dircolors:last_was_term = 1;
        return;
    }
    dircolors:last_was_term = 0;
    if (strcmp(dircolors:kw*adr, "COLOR") == 0 || strcmp(dircolors:kw*adr, "OPTIONS") == 0
        || strcmp(dircolors:kw*adr, "EIGHTBIT") == 0) { return; }
    if (dircolors:apply == 0) { return; }
    if (dircolors:emit == 0) { return; }
    if (dircolors:kw[0] == 46) {
        print_char(42);
        print_string(dircolors:kw*adr);
        print_char(61);
        print_string(dircolors:val*adr);
        print_char(58);
        return;
    }
    if (dircolors:kw[0] == 42) {
        print_string(dircolors:kw*adr);
        print_char(61);
        print_string(dircolors:val*adr);
        print_char(58);
        return;
    }
    code = code_for(dircolors:kw*adr);
    if (code == null) { return; }
    print_string(code);
    print_char(61);
    print_string(dircolors:val*adr);
    print_char(58);
}

fn parse_text(u8* text) {
    u64 pos = 0;
    u64 ls = 0;
    u64 ll = 0;
    u64 z = 0;
    while (pos <= dircolors:tlen) {
        if (pos == dircolors:tlen || text[pos] == 10) {
            ll = pos - ls;
            if (ll > 4095) { ll = 4095; }
            z = 0;
            while (z < ll) { dircolors:line[z] = text[ls + z]; z = z + 1; }
            dircolors:line[ll] = 0;
            dircolors:lineno = dircolors:lineno + 1;
            parse_line(dircolors:line*adr);
            ls = pos + 1;
        }
        pos = pos + 1;
    }
}

fn load_fd(u64 fd) -> u64 {
    u64 n = 0;
    i64 r = 0;
    while (n < 1048576) {
        r = (i64)sys_read(fd, dircolors:fbuf*adr + n, 1048576 - n);
        if (r <= 0) { break; }
        n = n + (u64)r;
    }
    dircolors:tlen = n;
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 csh = 0;
    u64 print_db = 0;
    u64 have_file = 0;
    u8* file = null;
    u8* a = null;
    u8* text = null;
    u64 fd = 0;
    dircolors:term_val = getenv(envp, "TERM");
    dircolors:cterm_val = getenv(envp, "COLORTERM");
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "-b") == 0 || strcmp(a, "--sh") == 0 || strcmp(a, "--bourne-shell") == 0) { csh = 0; }
        else if (strcmp(a, "-c") == 0 || strcmp(a, "--csh") == 0 || strcmp(a, "--c-shell") == 0) { csh = 1; }
        else if (strcmp(a, "-p") == 0 || strcmp(a, "--print-database") == 0) { print_db = 1; }
        else if (strcmp(a, "--help") == 0) {
            print_string("Usage: dircolors [OPTION]... [FILE]\nOutput commands to set the LS_COLORS environment variable.\n\n  -b, --sh, --bourne-shell    output Bourne shell code to set LS_COLORS\n  -c, --csh, --c-shell        output C shell code to set LS_COLORS\n  -p, --print-database       output defaults\n");
            return(0);
        }
        else if (strcmp(a, "--version") == 0) { print_string("dircolors (sfc wand coreutils) 1.0\n"); return(0); }
        else if (a[0] == 45 && a[1] != 0) { eprint("dircolors: invalid option\n"); return(1); }
        else {
            if (have_file == 1) {
                eprint("dircolors: extra operand '");
                eprint(a);
                eprint("'\nTry 'dircolors --help' for more information.\n");
                return(1);
            }
            file = a;
            have_file = 1;
        }
        i = i + 1;
    }

    if (print_db == 1) {
        if (have_file == 1) {
            eprint("dircolors: extra operand '");
            eprint(file);
            eprint("'\nfile operands cannot be combined with --print-database (-p)\nTry 'dircolors --help' for more information.\n");
            return(1);
        }
        print_default_db();
        return(0);
    }

    if (have_file == 1 && strcmp(file, "-") != 0) {
        dircolors:fname = file;
        fd = sys_open(file, O_RDONLY, 0);
        if (syscall_error(fd) == 1) {
            eprint("dircolors: ");
            eprint(file);
            eprint(": ");
            eprint(strerror(0 - fd));
            eprint("\n");
            return(1);
        }
        load_fd(fd);
        sys_close(fd);
        text = dircolors:fbuf*adr;
    } else if (have_file == 1) {
        dircolors:fname = "-";
        load_fd(0);
        text = dircolors:fbuf*adr;
    } else {
        dircolors:fname = "stdin";
        text = load_default_db();
        dircolors:tlen = strlen(text);
    }

    // GNU emits nothing on stdout when any line was invalid, so parse once
    // with output suppressed to detect errors, then parse again to emit.
    dircolors:emit = 0;
    parse_text(text);
    if (dircolors:had_error == 1) { return(1); }
    dircolors:emit = 1;
    dircolors:lineno = 0;
    dircolors:apply = 1;
    dircolors:last_was_term = 0;
    if (csh == 1) { print_string("setenv LS_COLORS '"); }
    else { print_string("LS_COLORS='"); }
    parse_text(text);
    if (csh == 1) { print_string("'\n"); }
    else { print_string("';\nexport LS_COLORS\n"); }
    return(0);
}
