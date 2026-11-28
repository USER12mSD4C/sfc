use std::env;
use std::fs;
use std::io::{self, Read};
use std::process;

const VERSION: &str = "dircolors (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: dircolors [OPTION]... [FILE]\n\
Output commands to set the LS_COLORS environment variable.\n\
\n\
  -b, --sh, --bourne-shell  output Bourne shell code to set LS_COLORS\n\
  -c, --csh, --c-shell      output C shell code to set LS_COLORS\n\
  -p, --print-database      output defaults\n\
      --print-ls-colors     output fully escaped colors for display\n\
      --help                display this help and exit\n\
      --version             output version information and exit\n";

const DEFAULT_COLORS: &str = r####"rs=0:di=01;34:ln=01;36:mh=00:pi=40;33:so=01;35:do=01;35:bd=40;33;01:cd=40;33;01:or=01;05;37;41:mi=01;05;37;41:su=37;41:sg=30;43:ca=00:tw=30;42:ow=34;42:st=37;44:ex=01;32:*.7z=01;31:*.ace=01;31:*.alz=01;31:*.apk=01;31:*.arc=01;31:*.arj=01;31:*.bz=01;31:*.bz2=01;31:*.cab=01;31:*.cpio=01;31:*.crate=01;31:*.deb=01;31:*.drpm=01;31:*.dwm=01;31:*.dz=01;31:*.ear=01;31:*.egg=01;31:*.esd=01;31:*.gz=01;31:*.jar=01;31:*.lha=01;31:*.lrz=01;31:*.lz=01;31:*.lz4=01;31:*.lzh=01;31:*.lzma=01;31:*.lzo=01;31:*.pyz=01;31:*.rar=01;31:*.rpm=01;31:*.rz=01;31:*.sar=01;31:*.swm=01;31:*.t7z=01;31:*.tar=01;31:*.taz=01;31:*.tbz=01;31:*.tbz2=01;31:*.tgz=01;31:*.tlz=01;31:*.txz=01;31:*.tz=01;31:*.tzo=01;31:*.tzst=01;31:*.udeb=01;31:*.war=01;31:*.whl=01;31:*.wim=01;31:*.xz=01;31:*.z=01;31:*.zip=01;31:*.zoo=01;31:*.zst=01;31:*.avif=01;35:*.jpg=01;35:*.jpeg=01;35:*.jxl=01;35:*.mjpg=01;35:*.mjpeg=01;35:*.gif=01;35:*.bmp=01;35:*.pbm=01;35:*.pgm=01;35:*.ppm=01;35:*.tga=01;35:*.xbm=01;35:*.xpm=01;35:*.tif=01;35:*.tiff=01;35:*.png=01;35:*.svg=01;35:*.svgz=01;35:*.mng=01;35:*.pcx=01;35:*.mov=01;35:*.mpg=01;35:*.mpeg=01;35:*.m2v=01;35:*.mkv=01;35:*.webm=01;35:*.webp=01;35:*.ogm=01;35:*.mp4=01;35:*.m4v=01;35:*.mp4v=01;35:*.vob=01;35:*.qt=01;35:*.nuv=01;35:*.wmv=01;35:*.asf=01;35:*.rm=01;35:*.rmvb=01;35:*.flc=01;35:*.avi=01;35:*.fli=01;35:*.flv=01;35:*.gl=01;35:*.dl=01;35:*.xcf=01;35:*.xwd=01;35:*.yuv=01;35:*.cgm=01;35:*.emf=01;35:*.ogv=01;35:*.ogx=01;35:*.cfg=00;32:*.conf=00;32:*.diff=00;32:*.doc=00;32:*.ini=00;32:*.log=00;32:*.patch=00;32:*.pdf=00;32:*.ps=00;32:*.tex=00;32:*.txt=00;32:*.aac=00;36:*.au=00;36:*.flac=00;36:*.m4a=00;36:*.mid=00;36:*.midi=00;36:*.mka=00;36:*.mp3=00;36:*.mpc=00;36:*.ogg=00;36:*.ra=00;36:*.wav=00;36:*.oga=00;36:*.opus=00;36:*.spx=00;36:*.xspf=00;36:*~=00;90:*#=00;90:*.bak=00;90:*.crdownload=00;90:*.dpkg-dist=00;90:*.dpkg-new=00;90:*.dpkg-old=00;90:*.dpkg-tmp=00;90:*.old=00;90:*.orig=00;90:*.part=00;90:*.rej=00;90:*.rpmnew=00;90:*.rpmorig=00;90:*.rpmsave=00;90:*.swp=00;90:*.tmp=00;90:*.ucf-dist=00;90:*.ucf-new=00;90:*.ucf-old=00;90:"####;
const DEFAULT_DATABASE: &str = r####"# Configuration file for dircolors, a utility to help you set the
# LS_COLORS environment variable used by GNU ls with the --color option.
# Copyright (C) 1996-2026 Free Software Foundation, Inc.
# Copying and distribution of this file, with or without modification,
# are permitted provided the copyright notice and this notice are preserved.
#
# The keywords COLOR, OPTIONS, and EIGHTBIT (honored by the
# slackware version of dircolors) are recognized but ignored.
# You can copy this file to .dir_colors in your $HOME directory to override
# the system defaults.
# Global config options can be specified before TERM or COLORTERM entries
# ===================================================================
# Terminal filters
# ===================================================================
# Below are TERM or COLORTERM entries, which can be glob patterns, which
# restrict following config to systems with matching environment variables.
COLORTERM ?*
TERM Eterm
TERM ansi
TERM *color*
TERM con[0-9]*x[0-9]*
TERM cons25
TERM console
TERM cygwin
TERM *direct*
TERM dtterm
TERM gnome
TERM hurd
TERM jfbterm
TERM konsole
TERM kterm
TERM linux
TERM linux-c
TERM mlterm
TERM putty
TERM rxvt*
TERM screen*
TERM st
TERM terminator
TERM tmux*
TERM vt100
TERM vt220
TERM xterm*
# ===================================================================
# Basic file attributes
# ===================================================================
# Below are the color init strings for the basic file types.
# One can use codes for 256 or more colors supported by modern terminals.
# The default color codes use the capabilities of an 8 color terminal
# with some additional attributes as per the following codes:
# Attribute codes:
# 00=none 01=bold 04=underscore 05=blink 07=reverse 08=concealed
# Text color codes:
# 30=black 31=red 32=green 33=yellow 34=blue 35=magenta 36=cyan 37=white
# Background color codes:
# 40=black 41=red 42=green 43=yellow 44=blue 45=magenta 46=cyan 47=white
#NORMAL 00 # no color code at all
#FILE 00 # regular file: use no color at all
RESET 0 # reset to "normal" color
DIR 01;34 # directory
LINK 01;36 # symbolic link. (If you set this to 'target' instead of a
 # numerical value, the color is as for the file pointed to.)
MULTIHARDLINK 00 # regular file with more than one link
FIFO 40;33 # pipe
SOCK 01;35 # socket
DOOR 01;35 # door
BLK 40;33;01 # block device driver
CHR 40;33;01 # character device driver
ORPHAN 01;05;37;41 # symlink to nonexistent file, or non-stat'able file ...
MISSING 01;05;37;41 # ... and the files they point to
SETUID 37;41 # regular file that is setuid (u+s)
SETGID 30;43 # regular file that is setgid (g+s)
CAPABILITY 00 # regular file with capability (very expensive to lookup)
STICKY_OTHER_WRITABLE 30;42 # dir that is sticky and other-writable (+t,o+w)
OTHER_WRITABLE 34;42 # dir that is other-writable (o+w) and not sticky
STICKY 37;44 # dir with the sticky bit set (+t) and not other-writable
# This is for regular files with execute permission:
EXEC 01;32
# ===================================================================
# File extension attributes
# ===================================================================
# List any file extensions like '.gz' or '.tar' that you would like ls
# to color below. Put the suffix, a space, and the color init string.
# (and any comments you want to add after a '#').
# Suffixes are matched case insensitively, but if you define different
# init strings for separate cases, those will be honored.
#
# If you use DOS-style suffixes, you may want to uncomment the following:
#.cmd 01;32 # executables (bright green)
#.exe 01;32
#.com 01;32
#.btm 01;32
#.bat 01;32
# Or if you want to color scripts even if they do not have the
# executable bit actually set.
#.sh 01;32
#.csh 01;32
# archives or compressed (bright red)
.7z 01;31
.ace 01;31
.alz 01;31
.apk 01;31
.arc 01;31
.arj 01;31
.bz 01;31
.bz2 01;31
.cab 01;31
.cpio 01;31
.crate 01;31
.deb 01;31
.drpm 01;31
.dwm 01;31
.dz 01;31
.ear 01;31
.egg 01;31
.esd 01;31
.gz 01;31
.jar 01;31
.lha 01;31
.lrz 01;31
.lz 01;31
.lz4 01;31
.lzh 01;31
.lzma 01;31
.lzo 01;31
.pyz 01;31
.rar 01;31
.rpm 01;31
.rz 01;31
.sar 01;31
.swm 01;31
.t7z 01;31
.tar 01;31
.taz 01;31
.tbz 01;31
.tbz2 01;31
.tgz 01;31
.tlz 01;31
.txz 01;31
.tz 01;31
.tzo 01;31
.tzst 01;31
.udeb 01;31
.war 01;31
.whl 01;31
.wim 01;31
.xz 01;31
.z 01;31
.zip 01;31
.zoo 01;31
.zst 01;31
# image formats
.avif 01;35
.jpg 01;35
.jpeg 01;35
.jxl 01;35
.mjpg 01;35
.mjpeg 01;35
.gif 01;35
.bmp 01;35
.pbm 01;35
.pgm 01;35
.ppm 01;35
.tga 01;35
.xbm 01;35
.xpm 01;35
.tif 01;35
.tiff 01;35
.png 01;35
.svg 01;35
.svgz 01;35
.mng 01;35
.pcx 01;35
.mov 01;35
.mpg 01;35
.mpeg 01;35
.m2v 01;35
.mkv 01;35
.webm 01;35
.webp 01;35
.ogm 01;35
.mp4 01;35
.m4v 01;35
.mp4v 01;35
.vob 01;35
.qt 01;35
.nuv 01;35
.wmv 01;35
.asf 01;35
.rm 01;35
.rmvb 01;35
.flc 01;35
.avi 01;35
.fli 01;35
.flv 01;35
.gl 01;35
.dl 01;35
.xcf 01;35
.xwd 01;35
.yuv 01;35
.cgm 01;35
.emf 01;35
# https://wiki.xiph.org/MIME_Types_and_File_Extensions
.ogv 01;35
.ogx 01;35
# Text/document files
.cfg 00;32
.conf 00;32
.diff 00;32
.doc 00;32
.ini 00;32
.log 00;32
.patch 00;32
.pdf 00;32
.ps 00;32
.tex 00;32
.txt 00;32
# audio formats
.aac 00;36
.au 00;36
.flac 00;36
.m4a 00;36
.mid 00;36
.midi 00;36
.mka 00;36
.mp3 00;36
.mpc 00;36
.ogg 00;36
.ra 00;36
.wav 00;36
# https://wiki.xiph.org/MIME_Types_and_File_Extensions
.oga 00;36
.opus 00;36
.spx 00;36
.xspf 00;36
# backup files
*~ 00;90
*# 00;90
.bak 00;90
.crdownload 00;90
.dpkg-dist 00;90
.dpkg-new 00;90
.dpkg-old 00;90
.dpkg-tmp 00;90
.old 00;90
.orig 00;90
.part 00;90
.rej 00;90
.rpmnew 00;90
.rpmorig 00;90
.rpmsave 00;90
.swp 00;90
.tmp 00;90
.ucf-dist 00;90
.ucf-new 00;90
.ucf-old 00;90
#
# Subsequent TERM or COLORTERM entries, can be used to add / override
# config specific to those matching environment variables."####;

fn fail(message: &str) -> ! {
    eprintln!("dircolors: {message}");
    eprintln!("Try 'dircolors --help' for more information.");
    process::exit(1);
}

fn escape(value: &str, csh: bool) -> String {
    let mut out = String::new();
    let mut need_backslash = true;
    for ch in value.chars() {
        match ch {
            '\'' => {
                out.push('\'');
                out.push('\\');
                out.push('\'');
                need_backslash = true;
            }
            '\\' | '^' => {
                need_backslash = !need_backslash;
                out.push(ch);
            }
            '!' => {
                if csh {
                    out.push('\\');
                }
                need_backslash = true;
                out.push(ch);
            }
            ':' | '=' => {
                if need_backslash {
                    out.push('\\');
                }
                need_backslash = true;
                out.push(ch);
            }
            _ => {
                need_backslash = true;
                out.push(ch);
            }
        }
    }
    out
}

fn emit(colors: &str, csh: bool) {
    if csh {
        println!("setenv LS_COLORS '{colors}'");
    } else {
        println!("LS_COLORS='{colors}';");
        println!("export LS_COLORS");
    }
}

fn guess_csh() -> bool {
    match env::var("SHELL") {
        Ok(shell) => {
            let name = shell.rsplit('/').next().unwrap_or(&shell);
            name == "csh" || name == "tcsh"
        }
        Err(_) => fail("no SHELL environment variable, and no shell type option given"),
    }
}

fn code_for(keyword: &str) -> Option<&'static str> {
    let table = [
        ("NORMAL", "no"), ("NORM", "no"), ("FILE", "fi"), ("RESET", "rs"),
        ("DIR", "di"), ("LNK", "ln"), ("LINK", "ln"), ("SYMLINK", "ln"),
        ("ORPHAN", "or"), ("MISSING", "mi"), ("FIFO", "pi"), ("PIPE", "pi"),
        ("SOCK", "so"), ("BLK", "bd"), ("BLOCK", "bd"), ("CHR", "cd"),
        ("CHAR", "cd"), ("DOOR", "do"), ("EXEC", "ex"), ("LEFT", "lc"),
        ("LEFTCODE", "lc"), ("RIGHT", "rc"), ("RIGHTCODE", "rc"),
        ("END", "ec"), ("ENDCODE", "ec"), ("SUID", "su"), ("SETUID", "su"),
        ("SGID", "sg"), ("SETGID", "sg"), ("STICKY", "st"),
        ("OTHER_WRITABLE", "ow"), ("OWR", "ow"),
        ("STICKY_OTHER_WRITABLE", "tw"), ("OWT", "tw"),
        ("CAPABILITY", "ca"), ("MULTIHARDLINK", "mh"), ("CLRTOEOL", "cl"),
    ];
    table
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(keyword))
        .map(|(_, code)| *code)
}

fn parse_file(filename: &str, csh: bool) -> Result<String, ()> {
    let text = if filename == "-" {
        let mut text = String::new();
        if io::stdin().read_to_string(&mut text).is_err() {
            fail("'-': read error");
        }
        text
    } else {
        match fs::read_to_string(filename) {
            Ok(text) => text,
            Err(error) => fail(&format!("{filename}: {error}")),
        }
    };
    let mut colors = String::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let stripped = line.trim_start();
        if stripped.is_empty() || stripped.starts_with('#') {
            continue;
        }
        let mut parts = stripped.split_whitespace();
        let keyword = match parts.next() {
            Some(keyword) => keyword,
            None => continue,
        };
        let rest = stripped[keyword.len()..].trim_start();
        let arg = rest.split('#').next().unwrap_or("").trim_end();
        if arg.is_empty() {
            eprintln!("dircolors: {filename}:{line_number}: invalid line;  missing second token");
            return Err(());
        }
        if keyword.eq_ignore_ascii_case("TERM") || keyword.eq_ignore_ascii_case("COLORTERM")
            || keyword.eq_ignore_ascii_case("OPTIONS") || keyword.eq_ignore_ascii_case("COLOR")
            || keyword.eq_ignore_ascii_case("EIGHTBIT")
        {
            continue;
        }
        let key = if let Some(suffix) = keyword.strip_prefix('.') {
            format!("*.{suffix}")
        } else if keyword.starts_with('*') {
            keyword.to_string()
        } else {
            match code_for(keyword) {
                Some(code) => code.to_string(),
                None => continue,
            }
        };
        colors.push_str(&key);
        colors.push('=');
        colors.push_str(&escape(arg, csh));
        colors.push(':');
    }
    Ok(colors)
}

fn print_ls_colors(colors: &str) {
    for entry in colors.split(':') {
        if let Some((key, value)) = entry.split_once('=') {
            println!("\x1b[{value}m{key}\t{value}\x1b[0m");
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut csh: Option<bool> = None;
    let mut print_database = false;
    let mut print_colors = false;
    let mut operands = Vec::new();
    let mut stop_options = false;

    for arg in args {
        if stop_options {
            operands.push(arg);
            continue;
        }
        match arg.as_str() {
            "--" => stop_options = true,
            "-b" | "--sh" | "--bourne-shell" => csh = Some(false),
            "-c" | "--csh" | "--c-shell" => csh = Some(true),
            "-p" | "--print-database" => print_database = true,
            "--print-ls-colors" => print_colors = true,
            "--help" => {
                print!("{HELP}");
                return;
            }
            "--version" => {
                println!("{VERSION}");
                return;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for ch in arg.chars().skip(1) {
                    match ch {
                        'b' => csh = Some(false),
                        'c' => csh = Some(true),
                        'p' => print_database = true,
                        _ => fail(&format!("invalid option -- '{ch}'")),
                    }
                }
            }
            _ => operands.push(arg),
        }
    }

    if (print_database || print_colors) && csh.is_some() {
        fail("the options to output non shell syntax,\nand to select a shell syntax are mutually exclusive");
    }
    if print_database && print_colors {
        fail("options --print-database and --print-ls-colors are mutually exclusive");
    }
    if print_database {
        if !operands.is_empty() {
            fail("file operands cannot be combined with --print-database (-p)");
        }
        println!("{DEFAULT_DATABASE}");
        return;
    }
    if operands.len() > 1 {
        fail(&format!("extra operand '{}'", operands[1]));
    }

    let csh = csh.unwrap_or_else(guess_csh);
    let colors = if let Some(file) = operands.first() {
        match parse_file(file, csh) {
            Ok(colors) => colors,
            Err(()) => process::exit(1),
        }
    } else {
        DEFAULT_COLORS.to_string()
    };
    if print_colors {
        print_ls_colors(&colors);
    } else {
        emit(&colors, csh);
    }
}
