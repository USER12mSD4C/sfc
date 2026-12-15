sc.true
// fasterfetch - fetch-style system information (Wand implementation, phase 1)
// Build: wand2c fasterfetch.w -o fasterfetch -fp
//
// Image sizing: the image is fitted into a box derived from the real
// terminal geometry (TIOCGWINSZ cols/rows and pixel size), preserving the
// source aspect ratio - never stretched. Overrides, in priority order:
// CLI (--image-cols=N --image-rows=N --image-max-cols=N
// --image-max-rows=N --image-box=COLSxROWS --image=PATH --layout=auto|stack|side
// --no-image) > env (FASTERFETCH_IMAGE_COLS, FASTERFETCH_IMAGE_ROWS,
// FASTERFETCH_IMAGE_MAX_COLS, FASTERFETCH_IMAGE_MAX_ROWS, FASTERFETCH_IMAGE,
// FASTERFETCH_LAYOUT, FASTERFETCH_FORCE_ASCII, FASTERFETCH_NO_IMAGE) >
// ~/.config/fasterfetch/config (image=, image_cols=, image_rows=,
// image_max_cols=, image_max_rows=, layout=). ASCII art always uses the
// detailed logo; when it does not fit beside the info block it is stacked
// above the info instead of being replaced by a small stub.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <path>

const OUT_CAP = 16384;
const LINE_CAP = 512;
const LINES_CAP = 8192;
const ART_CAP = 65536;
const FILE_CAP = 65536;

struct Out {
    u8* buf version 1;
    u64 len version 1;
    u64 cap version 1;
}

struct Lines {
    u8 data[8192] version 1;
    u64 offs[24] version 1;
    u64 lens[24] version 1;
    u64 count version 1;
    u64 end version 1;
}

struct Art {
    u8 data[65536] version 1;
    u64 offs[256] version 1;
    u64 lens[256] version 1;
    u64 count version 1;
    u64 end version 1;
    u64 width version 1;
}

struct Theme {
    u8* reset version 1;
    u8* title version 1;
    u8* sep version 1;
    u8* label version 1;
    u8* art version 1;
}

struct DirIter {
    i64 fd version 1;
    u8 buf[2048] version 1;
    u64 pos version 1;
    u64 len version 1;
    u8 name[256] version 1;
}

fn o_init(Out* o, u8* buf, u64 cap) {
    o->buf = buf;
    o->len = 0;
    o->cap = cap;
}

fn o_char(Out* o, u8 c) {
    if (o->len + 1 < o->cap) {
        o->buf[o->len] = c;
        o->len = o->len + 1;
    }
}

fn o_mem(Out* o, u8* s, u64 n) {
    u64 i = 0;
    while (i < n) {
        o_char(o, s[i]);
        i = i + 1;
    }
}

fn o_str(Out* o, u8* s) {
    if (s == null) {
        return;
    }
    o_mem(o, s, strlen(s));
}

fn o_num(Out* o, u64 n) {
    u8 b[32];
    utoa(n, b*adr);
    o_str(o, b*adr);
}

fn o_spaces(Out* o, u64 n) {
    while (n > 0) {
        o_char(o, 32);
        n = n - 1;
    }
}

fn o_dashes(Out* o, u64 n) {
    while (n > 0) {
        o_char(o, 45);
        n = n - 1;
    }
}

fn o_fixed2(Out* o, u64 kb) {
    u64 h = (kb * 100 + 524288) / 1048576;
    o_num(o, h / 100);
    o_char(o, 46);
    if ((h % 100) < 10) {
        o_char(o, 48);
    }
    o_num(o, h % 100);
}

fn o_human(Out* o, u64 kb) {
    u64 bytes = kb * 1024;
    u64 unit = 0;
    u64 div = 1;
    u64 h = 0;
    if (bytes >= 1073741824) {
        unit = 3;
        div = 1073741824;
    } else if (bytes >= 1048576) {
        unit = 2;
        div = 1048576;
    } else if (bytes >= 1024) {
        unit = 1;
        div = 1024;
    }
    h = (bytes * 100 + div / 2) / div;
    if (h >= 102400 && unit < 3) {
        unit = unit + 1;
        div = div * 1024;
        h = (bytes * 100 + div / 2) / div;
    }
    o_num(o, h / 100);
    o_char(o, 46);
    if ((h % 100) < 10) {
        o_char(o, 48);
    }
    o_num(o, h % 100);
    if (unit == 3) {
        o_str(o, " GiB");
    } else if (unit == 2) {
        o_str(o, " MiB");
    } else if (unit == 1) {
        o_str(o, " KiB");
    } else {
        o_str(o, " B");
    }
}

fn o_percent(Out* o, u64 used, u64 total) {
    if (total == 0) {
        o_num(o, 0);
        return;
    }
    u64 p = (used * 100 + total / 2) / total;
    if (p > 100) {
        p = 100;
    }
    o_num(o, p);
}

fn lines_init(Lines* l) {
    l->count = 0;
    l->end = 0;
}

fn lines_add(Lines* l, u8* s, u64 n) {
    if (l->count >= 24 || l->end + n + 1 > 8192) {
        return;
    }
    l->offs[l->count] = l->end;
    l->lens[l->count] = n;
    l->count = l->count + 1;
    u64 i = 0;
    while (i < n) {
        l->data[l->end] = s[i];
        l->end = l->end + 1;
        i = i + 1;
    }
    l->data[l->end] = 0;
    l->end = l->end + 1;
}

fn art_init(Art* a) {
    a->count = 0;
    a->end = 0;
    a->width = 0;
}

fn art_add(Art* a, u8* s) {
    if (a->count >= 256) {
        return;
    }
    u64 n = strlen(s);
    if (a->end + n + 1 > 65536) {
        return;
    }
    a->offs[a->count] = a->end;
    a->lens[a->count] = n;
    a->count = a->count + 1;
    u64 i = 0;
    while (i < n) {
        a->data[a->end] = s[i];
        a->end = a->end + 1;
        i = i + 1;
    }
    a->data[a->end] = 0;
    a->end = a->end + 1;
}

fn visible_len(u8* s) -> u64 {
    u64 n = 0;
    u64 i = 0;
    while (s[i] != 0) {
        if (s[i] == 27 && s[i + 1] == 91) {
            i = i + 2;
            while (s[i] != 0) {
                u8 c = s[i];
                i = i + 1;
                if (c >= 64 && c <= 126) {
                    break;
                }
            }
        } else {
            n = n + 1;
            i = i + 1;
        }
    }
    return(n);
}

fn art_finish(Art* a) {
    u64 w = 0;
    u64 i = 0;
    while (i < a->count) {
        u64 v = visible_len(a->data + a->offs[i]);
        if (v > w) {
            w = v;
        }
        i = i + 1;
    }
    a->width = w;
}

fn builtin_art(Art* a) {
    art_add(a, "                     .----.            ");
    art_add(a, "                    /      \\           ");
    art_add(a, "                   | o      o |        ");
    art_add(a, "                   |    __    |        ");
    art_add(a, "                   |   __)    |        ");
    art_add(a, "                    \\  (o     |        ");
    art_add(a, "                  .---\\___/---        ");
    art_add(a, "                 /     | |    \\       ");
    art_add(a, "                |    .'  '.    |      ");
    art_add(a, "                |   /      \\   |      ");
    art_add(a, "                |   |      |   |      ");
    art_add(a, "                 \\   \\    /   /       ");
    art_add(a, "                  \\   '  '   /        ");
    art_add(a, "                   '-..__..-'          ");
    art_add(a, "                      | | |           ");
    art_add(a, "                     _| |_            ");
    art_add(a, "                    (___|___)          ");
    art_finish(a);
}

fn art_body(Art* a, u8* body) {
    u8 line[1024];
    u64 i = 0;
    while (body[i] != 0) {
        u64 n = 0;
        while (body[i] != 0 && body[i] != 10 && n + 1 < 1024) {
            line[n] = body[i];
            n = n + 1;
            i = i + 1;
        }
        line[n] = 0;
        if (body[i] == 10) {
            i = i + 1;
        }
        art_add(a, line*adr);
    }
}

fn art_color_escape(u8* buf, u64 cap, u64 color) {
    if (color == 0) {
        buf[0] = 0;
        return;
    }
    Out o;
    o_init(o*adr, buf, cap);
    o_str(o*adr, "\033[38;5;");
    o_num(o*adr, color);
    o_char(o*adr, 109);
    buf[o.len] = 0;
}

fn logo_body(u8* name, u64* color, u64 cols) -> u8* {
    if (strcmp(name, "gentoo") == 0 || strcmp(name, "funtoo") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[35m         -/oyddmdhs+:.\033[m\n\033[1m\033[35m     -o\033[37mdNMMMMMMMMNNmhy+\033[35m-`\033[m\n\033[1m\033[35m   -y\033[37mNMMMMMMMMMMMNNNmmdhy\033[35m+-\033[m\n\033[1m\033[35m `o\033[37mmMMMMMMMMMMMMNmdmmmmddhhy\033[35m/`\033[m\n\033[1m\033[35m om\033[37mMMMMMMMMMMMN\033[35mhhyyyo\033[37mhmdddhhhd\033[35mo`\033[m\n\033[1m\033[35m.y\033[37mdMMMMMMMMMMd\033[35mhs++so/s\033[37mmdddhhhhdm\033[35m+`\033[m\n\033[1m\033[35m oy\033[37mhdmNMMMMMMMN\033[35mdyooy\033[37mdmddddhhhhyhN\033[35md.\033[m\n\033[1m\033[35m  :o\033[37myhhdNNMMMMMMMNNNmmdddhhhhhyym\033[35mMh\033[m\n\033[1m\033[35m    .:\033[37m+sydNMMMMMNNNmmmdddhhhhhhmM\033[35mmy\033[m\n\033[1m\033[35m       /m\033[37mMMMMMMNNNmmmdddhhhhhmMNh\033[35ms:\033[m\n\033[1m\033[35m    `o\033[37mNMMMMMMMNNNmmmddddhhdmMNhs\033[35m+`\033[m\n\033[1m\033[35m  `s\033[37mNMMMMMMMMNNNmmmdddddmNMmhs\033[35m/.\033[m\n\033[1m\033[35m /N\033[37mMMMMMMMMNNNNmmmdddmNMNdso\033[35m:`\033[m\n\033[1m\033[35m+M\033[37mMMMMMMNNNNNmmmmdmNMNdso\033[35m/-\033[m\n\033[1m\033[35myM\033[37mMNNNNNNNmmmmmNNMmhs+/\033[35m-`\033[m\n\033[1m\033[35m/h\033[37mMMNNNNNNNNMNdhs++/\033[35m-`\033[m\n\033[1m\033[35m`/\033[37mohdmmddhys+++/:\033[35m.`\033[m\n\033[1m\033[35m  `-//////:--.\033[m");
    } else if (strcmp(name, "arch") == 0 || strcmp(name, "archarm") == 0 || strcmp(name, "archcraft") == 0 || strcmp(name, "archmerge") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[36m                  -`\033[m\n\033[1m\033[36m                 .o+`\033[m\n\033[1m\033[36m                `ooo/\033[m\n\033[1m\033[36m               `+oooo:\033[m\n\033[1m\033[36m              `+oooooo:\033[m\n\033[1m\033[36m              -+oooooo+:\033[m\n\033[1m\033[36m            `/:-:++oooo+:\033[m\n\033[1m\033[36m           `/++++/+++++++:\033[m\n\033[1m\033[36m          `/++++++++++++++:\033[m\n\033[1m\033[36m         `/+++o\033[36moooooooo\033[36moooo/`\033[m\n\033[1m\033[36m        ./\033[36mooosssso++osssssso\033[36m+`\033[m\n\033[1m\033[36m\033[36m       .oossssso-````/ossssss+`\033[m\n\033[1m\033[36m      -osssssso.      :ssssssso.\033[m\n\033[1m\033[36m     :osssssss/        osssso+++.\033[m\n\033[1m\033[36m    /ossssssss/        +ssssooo/-\033[m\n\033[1m\033[36m  `/ossssso+/:-        -:/+osssso+-\033[m\n\033[1m\033[36m `+sso+:-`                 `.-/+oso:\033[m\n\033[1m\033[36m`++:.                           `-/+/\033[m\n\033[1m\033[36m.`                                 `/\033[m");
    } else if (strcmp(name, "nixos") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m          \033[34m▗▄▄▄       \033[36m▗▄▄▄▄    ▄▄▄▖\033[m\n\033[1m\033[36m          \033[34m▜███▙       \033[36m▜███▙  ▟███▛\033[m\n\033[1m\033[36m           \033[34m▜███▙       \033[36m▜███▙▟███▛\033[m\n\033[1m\033[36m            \033[34m▜███▙       \033[36m▜██████▛\033[m\n\033[1m\033[36m     \033[34m▟█████████████████▙ \033[36m▜████▛     \033[34m▟▙\033[m\n\033[1m\033[34m    \033[34m▟███████████████████▙ \033[36m▜███▙    \033[34m▟██▙\033[m\n\033[1m\033[34m           \033[36m▄▄▄▄▖           \033[36m▜███▙  \033[34m▟███▛\033[m\n\033[1m\033[34m          \033[36m▟███▛             \033[36m▜██▛ \033[34m▟███▛\033[m\n\033[1m\033[34m         \033[36m▟███▛               \033[36m▜▛ \033[34m▟███▛\033[m\n\033[1m\033[34m\033[36m▟███████████▛                  \033[34m▟██████████▙\033[m\n\033[1m\033[34m\033[36m▜██████████▛                  \033[34m▟███████████▛\033[m\n\033[1m\033[34m      \033[36m▟███▛ \033[34m▟▙               \033[34m▟███▛\033[m\n\033[1m\033[34m     \033[36m▟███▛ \033[34m▟██▙             \033[34m▟███▛\033[m\n\033[1m\033[34m    \033[36m▟███▛  \033[34m▜███▙           \033[34m▝▀▀▀▀\033[m\n\033[1m\033[34m    \033[36m▜██▛    \033[34m▜███▙ \033[36m▜██████████████████▛\033[m\n\033[1m\033[36m     \033[36m▜▛     \033[34m▟████▙ \033[36m▜████████████████▛\033[m\n\033[1m\033[36m           \033[34m▟██████▙         \033[36m▜███▙\033[m\n\033[1m\033[36m          \033[34m▟███▛▜███▙         \033[36m▜███▙\033[m\n\033[1m\033[36m         \033[34m▟███▛  ▜███▙         \033[36m▜███▙\033[m\n\033[1m\033[36m         \033[34m▝▀▀▀    ▀▀▀▀▘         \033[36m▀▀▀▘\033[m");
    } else if (strcmp(name, "bedrock") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[90m--------------------------------------\033[m\n\033[1m\033[90m--------------------------------------\033[m\n\033[1m\033[90m--------------------------------------\033[m\n\033[1m\033[90m---\033[39m\\\\\\\\\\\\\\\\\\\\\\\\\033[90m-----------------------\033[m\n\033[1m\033[90m----\033[39m\\\\\\      \\\\\\\033[90m----------------------\033[m\n\033[1m\033[90m-----\033[39m\\\\\\      \\\\\\\033[90m---------------------\033[m\n\033[1m\033[90m------\033[39m\\\\\\      \\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\033[90m------\033[m\n\033[1m\033[90m-------\033[39m\\\\\\                    \\\\\\\033[90m-----\033[m\n\033[1m\033[90m--------\033[39m\\\\\\                    \\\\\\\033[90m----\033[m\n\033[1m\033[90m---------\033[39m\\\\\\        ______      \\\\\\\033[90m---\033[m\n\033[1m\033[90m----------\033[39m\\\\\\                   ///\033[90m---\033[m\n\033[1m\033[90m-----------\033[39m\\\\\\                 ///\033[90m----\033[m\n\033[1m\033[90m------------\033[39m\\\\\\               ///\033[90m-----\033[m\n\033[1m\033[90m-------------\033[39m\\\\\\////////////////\033[90m------\033[m\n\033[1m\033[90m--------------------------------------\033[m\n\033[1m\033[90m--------------------------------------\033[m\n\033[1m\033[90m--------------------------------------\033[m");
    } else if (strcmp(name, "fedora") == 0 || strcmp(name, "nobara") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m             .',;::::;,'.\033[m\n\033[1m\033[34m         .';:cccccccccccc:;,.\033[m\n\033[1m\033[34m      .;cccccccccccccccccccccc;.\033[m\n\033[1m\033[34m    .:cccccccccccccccccccccccccc:.\033[m\n\033[1m\033[34m  .;ccccccccccccc;\033[37m.:dddl:.\033[34m;ccccccc;.\033[m\n\033[1m\033[34m .:ccccccccccccc;\033[37mOWMKOOXMWd\033[34m;ccccccc:.\033[m\n\033[1m\033[34m.:ccccccccccccc;\033[37mKMMc\033[34m;cc;\033[37mxMMc\033[34m;ccccccc:.\033[m\n\033[1m\033[34m,cccccccccccccc;\033[37mMMM.\033[34m;cc;\033[37m;WW:\033[34m;cccccccc,\033[m\n\033[1m\033[34m:cccccccccccccc;\033[37mMMM.\033[34m;cccccccccccccccc:\033[m\n\033[1m\033[34m:ccccccc;\033[37moxOOOo\033[34m;\033[37mMMM000k.\033[34m;cccccccccccc:\033[m\n\033[1m\033[34mcccccc;\033[37m0MMKxdd:\033[34m;\033[37mMMMkddc.\033[34m;cccccccccccc;\033[m\n\033[1m\033[34mccccc;\033[37mXMO'\033[34m;cccc;\033[37mMMM.\033[34m;cccccccccccccccc'\033[m\n\033[1m\033[34mccccc;\033[37mMMo\033[34m;ccccc;\033[37mMMW.\033[34m;ccccccccccccccc;\033[m\n\033[1m\033[34mccccc;\033[37m0MNc.\033[34mccc\033[37m.xMMd\033[34m;ccccccccccccccc;\033[m\n\033[1m\033[34mcccccc;\033[37mdNMWXXXWM0:\033[34m;cccccccccccccc:,\033[m\n\033[1m\033[34mcccccccc;\033[37m.:odl:.\033[34m;cccccccccccccc:,.\033[m\n\033[1m\033[34mccccccccccccccccccccccccccccc:'.\033[m\n\033[1m\033[34m:ccccccccccccccccccccccc:;,..\033[m\n\033[1m\033[34m ':cccccccccccccccc::;,.\033[m");
    } else if (strcmp(name, "freebsd") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[37m```                        \033[31m`\033[m\n\033[1m\033[31m  \033[37m` `.....---...\033[31m....--.```   -/\033[m\n\033[1m\033[31m  \033[37m+o   .--`         \033[31m/y:`      +.\033[m\n\033[1m\033[31m   \033[37myo`:.            \033[31m:o      `+-\033[m\n\033[1m\033[31m    \033[37my/               \033[31m-/`   -o/\033[m\n\033[1m\033[31m   \033[37m.-                  \033[31m::/sy+:.\033[m\n\033[1m\033[31m   \033[37m/                     \033[31m`--  /\033[m\n\033[1m\033[31m  \033[37m`:                          \033[31m:`\033[m\n\033[1m\033[31m  \033[37m`:                          \033[31m:`\033[m\n\033[1m\033[31m   \033[37m/                          \033[31m/\033[m\n\033[1m\033[31m   \033[37m.-                        \033[31m-.\033[m\n\033[1m\033[31m    \033[37m--                      \033[31m-.\033[m\n\033[1m\033[31m     \033[37m`:`                  \033[31m`:`\033[m\n\033[1m\033[31m       .--             `--.\033[m\n\033[1m\033[31m          .---.....----.\033[m");
    } else if (strcmp(name, "netbsd") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m\033[31m                     `-/oshdmNMNdhyo+:-`\033[m\n\033[1m\033[31m\033[37my\033[31m/s+:-``    `.-:+oydNMMMMNhs/-``\033[m\n\033[1m\033[31m\033[37m-m+\033[31mNMMMMMMMMMMMMMMMMMMMNdhmNMMMmdhs+/-`\033[m\n\033[1m\033[31m \033[37m-m+\033[31mNMMMMMMMMMMMMMMMMMMMMmy+:`\033[m\n\033[1m\033[31m  \033[37m-N/\033[31mdMMMMMMMMMMMMMMMds:`\033[m\n\033[1m\033[31m   \033[37m-N/\033[31mhMMMMMMMMMmho:`\033[m\n\033[1m\033[31m    \033[37m-N/\033[31m-:/++/:.`\033[m\n\033[1m\033[31m\033[37m     :M+\033[m\n\033[1m\033[37m      :Mo\033[m\n\033[1m\033[37m       :Ms\033[m\n\033[1m\033[37m        :Ms\033[m\n\033[1m\033[37m         :Ms\033[m\n\033[1m\033[37m          :Ms\033[m\n\033[1m\033[37m           :Ms\033[m\n\033[1m\033[37m            :Ms\033[m\n\033[1m\033[37m             :Ms\033[m\n\033[1m\033[37m              :Ms\033[m");
    } else if (strcmp(name, "openbsd") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[33m\033[36m                                     _\033[m\n\033[1m\033[36m                                    (_)\033[m\n\033[1m\033[36m\033[33m              |    .\033[m\n\033[1m\033[33m\033[33m          .   |L  /|   .         \033[36m _\033[m\n\033[1m\033[36m\033[33m      _ . |\\ _| \\--+._/| .       \033[36m(_)\033[m\n\033[1m\033[36m\033[33m     / ||\\| Y J  )   / |/| ./\033[m\n\033[1m\033[33m    J  |)'( |        ` F`.'/       \033[36m _\033[m\n\033[1m\033[36m\033[33m  -<|  F         __     .-<        \033[36m(_)\033[m\n\033[1m\033[36m\033[33m    | /       .-'\033[36m. \033[33m`.  /\033[36m-. \033[33mL___\033[m\n\033[1m\033[33m    J \\      <    \033[36m\\ \033[33m | | \033[90mO\033[36m\\\033[33m|.-' \033[36m _\033[m\n\033[1m\033[36m\033[33m  _J \\  .-    \\\033[36m/ \033[90mO \033[36m| \033[33m| \\  |\033[33mF    \033[36m(_)\033[m\n\033[1m\033[36m\033[33m '-F  -<_.     \\   .-'  `-' L__\033[m\n\033[1m\033[33m__J  _   _.     >-'  \033[33m)\033[31m._.   \033[33m|-'\033[m\n\033[1m\033[33m\033[33m `-|.'   /_.          \033[31m\\_|  \033[33m F\033[m\n\033[1m\033[33m  /.-   .                _.<\033[m\n\033[1m\033[33m /'    /.'             .'  `\\\033[m\n\033[1m\033[33m  /L  /'   |/      _.-'-\\\033[m\n\033[1m\033[33m /'J       ___.---'\\|\033[m\n\033[1m\033[33m   |\\  .--' V  | `. `\033[m\n\033[1m\033[33m   |/`. `-.     `._)\033[m\n\033[1m\033[33m      / .-.\\\033[m\n\033[1m\033[33m      \\ (  `\\\033[m\n\033[1m\033[33m       `.\\\033[m");
    } else if (strcmp(name, "debian") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m        \033[37m_,met\043\043\043\043\043gg.\033[m\n\033[1m\033[37m     ,g\043\043\043\043\043\043\043\043\043\043\043\043\043\043\043P.\033[m\n\033[1m\033[37m   ,g\043\043P\042\042       \042\042\042Y\043\043.\042.\033[m\n\033[1m\033[37m  ,\043\043P'              `\043\043\043.\033[m\n\033[1m\033[37m',\043\043P       ,ggs.     `\043\043b:\033[m\n\033[1m\033[37m`d\043\043'     ,\043P\042'   \033[31m.\033[37m    \043\043\043\033[m\n\033[1m\033[37m \043\043P      d\043'     \033[31m,\033[37m    \043\043P\033[m\n\033[1m\033[37m \043\043:      \043\043.   \033[31m-\033[37m    ,d\043\043'\033[m\n\033[1m\033[37m \043\043;      Y\043b._   _,d\043P'\033[m\n\033[1m\033[37m Y\043\043.    \033[31m`.\033[37m`\042Y\043\043\043\043P\042'\033[m\n\033[1m\033[37m `\043\043b      \033[31m\042-.__\033[m\n\033[1m\033[31m  \033[37m`Y\043\043b\033[m\n\033[1m\033[37m   `Y\043\043.\033[m\n\033[1m\033[37m     `\043\043b.\033[m\n\033[1m\033[37m       `Y\043\043b.\033[m\n\033[1m\033[37m         `\042Y\043b._\033[m\n\033[1m\033[37m             `\042\042\042\042\033[m");
    } else if (strcmp(name, "ubuntu") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m                             ....\033[m\n\033[1m\033[31m              \033[31m.',:clooo:  \033[31m.:looooo:.\033[m\n\033[1m\033[31m           \033[31m.;looooooooc  \033[31m.oooooooooo'\033[m\n\033[1m\033[31m        \033[31m.;looooool:,''.  \033[31m:ooooooooooc\033[m\n\033[1m\033[31m       \033[31m;looool;.         \033[31m'oooooooooo,\033[m\n\033[1m\033[31m      \033[31m;clool'             \033[31m.cooooooc.  \033[31m,,\033[m\n\033[1m\033[31m         \033[31m...                \033[31m......  \033[31m.:oo,\033[m\n\033[1m\033[31m  \033[31m.;clol:,.                        \033[31m.loooo'\033[m\n\033[1m\033[31m \033[31m:ooooooooo,                        \033[31m'ooool\033[m\n\033[1m\033[31m\033[31m'ooooooooooo.                        \033[31mloooo.\033[m\n\033[1m\033[31m\033[31m'ooooooooool                         \033[31mcoooo.\033[m\n\033[1m\033[31m \033[31m,loooooooc.                        \033[31m.loooo.\033[m\n\033[1m\033[31m   \033[31m.,;;;'.                          \033[31m;ooooc\033[m\n\033[1m\033[31m       \033[31m...                         \033[31m,ooool.\033[m\n\033[1m\033[31m    \033[31m.cooooc.              \033[31m..',,'.  \033[31m.cooo.\033[m\n\033[1m\033[31m      \033[31m;ooooo:.           \033[31m;oooooooc.  \033[31m:l.\033[m\n\033[1m\033[31m       \033[31m.coooooc,..      \033[31mcoooooooooo.\033[m\n\033[1m\033[31m         \033[31m.:ooooooolc:. \033[31m.ooooooooooo'\033[m\n\033[1m\033[31m           \033[31m.':loooooo;  \033[31m,oooooooooc\033[m\n\033[1m\033[31m               \033[31m..';::c'  \033[31m.;loooo:'\033[m");
    } else if (strcmp(name, "linuxmint") == 0 || strcmp(name, "mint") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[32m             ............\033[m\n\033[1m\033[32m         .';;;;;.       .,;,.\033[m\n\033[1m\033[32m      .,;;;;;;;.       ';;;;;;;.\033[m\n\033[1m\033[32m    .;::::::::'     .,::;;,''''',.\033[m\n\033[1m\033[32m   ,'.::::::::    .;;'.          ';\033[m\n\033[1m\033[32m  ;'  'cccccc,   ,' :: '..        .:\033[m\n\033[1m\033[32m ,,    :ccccc.  ;: .c, '' :.       ,;\033[m\n\033[1m\033[32m.l.     cllll' ., .lc  :; .l'       l.\033[m\n\033[1m\033[32m.c       :lllc  ;cl:  .l' .ll.      :'\033[m\n\033[1m\033[32m.l        'looc. .   ,o:  'oo'      c,\033[m\n\033[1m\033[32m.o.         .:ool::coc'  .ooo'      o.\033[m\n\033[1m\033[32m ::            .....   .;dddo      ;c\033[m\n\033[1m\033[32m  l:...            .';lddddo.     ,o\033[m\n\033[1m\033[32m   lxxxxxdoolllodxxxxxxxxxc      :l\033[m\n\033[1m\033[32m    ,dxxxxxxxxxxxxxxxxxxl.     'o,\033[m\n\033[1m\033[32m      ,dkkkkkkkkkkkkko;.    .;o;\033[m\n\033[1m\033[32m        .;okkkkkdl;.    .,cl:.\033[m\n\033[1m\033[32m            .,:cccccccc:,.\033[m");
    } else if (strcmp(name, "manjaro") == 0 || strcmp(name, "manjaro-arm") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[32mMMMMMMMMM   MMMMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMMMMMMM   MMMMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM          MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m\n\033[1m\033[32mMMMM  MMMMM   MMMMMMMMMMMMM\033[m");
    } else if (strcmp(name, "endeavouros") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[35m                     \033[31m./\033[35mo\033[34m.\033[m\n\033[1m\033[34m                   \033[31m./\033[35msssso\033[34m-\033[m\n\033[1m\033[34m                 \033[31m`:\033[35mosssssss+\033[34m-\033[m\n\033[1m\033[34m               \033[31m`:+\033[35msssssssssso\033[34m/.\033[m\n\033[1m\033[34m             \033[31m`-/o\033[35mssssssssssssso\033[34m/.\033[m\n\033[1m\033[34m           \033[31m`-/+\033[35msssssssssssssssso\033[34m+:`\033[m\n\033[1m\033[34m         \033[31m`-:/+\033[35msssssssssssssssssso\033[34m+/.\033[m\n\033[1m\033[34m       \033[31m`.://o\033[35msssssssssssssssssssso\033[34m++-\033[m\n\033[1m\033[34m      \033[31m.://+\033[35mssssssssssssssssssssssso\033[34m++:\033[m\n\033[1m\033[34m    \033[31m.:///o\033[35mssssssssssssssssssssssssso\033[34m++:\033[m\n\033[1m\033[34m  \033[31m`:////\033[35mssssssssssssssssssssssssssso\033[34m+++.\033[m\n\033[1m\033[34m\033[31m`-////+\033[35mssssssssssssssssssssssssssso\033[34m++++-\033[m\n\033[1m\033[34m \033[31m`..-+\033[35moosssssssssssssssssssssssso\033[34m+++++/`\033[m\n\033[1m\033[34m   \033[34m./++++++++++++++++++++++++++++++/:.\033[m\n\033[1m\033[34m  `:::::::::::::::::::::::::------``\033[m");
    } else if (strcmp(name, "artix") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[36m                   '\033[m\n\033[1m\033[36m                  'o'\033[m\n\033[1m\033[36m                 'ooo'\033[m\n\033[1m\033[36m                'ooxoo'\033[m\n\033[1m\033[36m               'ooxxxoo'\033[m\n\033[1m\033[36m              'oookkxxoo'\033[m\n\033[1m\033[36m             'oiioxkkxxoo'\033[m\n\033[1m\033[36m            ':;:iiiioxxxoo'\033[m\n\033[1m\033[36m               `'.;::ioxxoo'\033[m\n\033[1m\033[36m          '-.      `':;jiooo'\033[m\n\033[1m\033[36m         'oooio-..     `'i:io'\033[m\n\033[1m\033[36m        'ooooxxxxoio:,.   `'-;'\033[m\n\033[1m\033[36m       'ooooxxxxxkkxoooIi:-.  `'\033[m\n\033[1m\033[36m      'ooooxxxxxkkkkxoiiiiiji'\033[m\n\033[1m\033[36m     'ooooxxxxxkxxoiiii:'`     .i'\033[m\n\033[1m\033[36m    'ooooxxxxxoi:::'`       .;ioxo'\033[m\n\033[1m\033[36m   'ooooxooi::'`         .:iiixkxxo'\033[m\n\033[1m\033[36m  'ooooi:'`                `'';ioxxo'\033[m\n\033[1m\033[36m 'i:'`                          '':io'\033[m\n\033[1m\033[36m'`                                   `'\033[m");
    } else if (strcmp(name, "alpine") == 0 || strcmp(name, "postmarketos") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m       .hddddddddddddddddddddddh.\033[m\n\033[1m\033[34m      :dddddddddddddddddddddddddd:\033[m\n\033[1m\033[34m     /dddddddddddddddddddddddddddd/\033[m\n\033[1m\033[34m    +dddddddddddddddddddddddddddddd+\033[m\n\033[1m\033[34m  `sdddddddddddddddddddddddddddddddds`\033[m\n\033[1m\033[34m `ydddddddddddd++hdddddddddddddddddddy`\033[m\n\033[1m\033[34m.hddddddddddd+`  `+ddddh:-sdddddddddddh.\033[m\n\033[1m\033[34mhdddddddddd+`      `+y:    .sddddddddddh\033[m\n\033[1m\033[34mddddddddh+`   `//`   `.`     -sddddddddd\033[m\n\033[1m\033[34mddddddh+`   `/hddh/`   `:s-    -sddddddd\033[m\n\033[1m\033[34mddddh+`   `/+/dddddh/`   `+s-    -sddddd\033[m\n\033[1m\033[34mddd+`   `/o` :dddddddh/`   `oy-    .yddd\033[m\n\033[1m\033[34mhdddyo+ohddyosdddddddddho+oydddy++ohdddh\033[m\n\033[1m\033[34m.hddddddddddddddddddddddddddddddddddddh.\033[m\n\033[1m\033[34m `yddddddddddddddddddddddddddddddddddy`\033[m\n\033[1m\033[34m  `sdddddddddddddddddddddddddddddddds`\033[m\n\033[1m\033[34m    +dddddddddddddddddddddddddddddd+\033[m\n\033[1m\033[34m     /dddddddddddddddddddddddddddd/\033[m\n\033[1m\033[34m      :dddddddddddddddddddddddddd:\033[m\n\033[1m\033[34m       .hddddddddddddddddddddddh.\033[m");
    } else if (strcmp(name, "void") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[32m                __.;=====;.__\033[m\n\033[1m\033[32m            _.=+==++=++=+=+===;.\033[m\n\033[1m\033[32m             -=+++=+===+=+=+++++=_\033[m\n\033[1m\033[32m        .     -=:``     `--==+=++==.\033[m\n\033[1m\033[32m       _vi,    `            --+=++++:\033[m\n\033[1m\033[32m      .uvnvi.       _._       -==+==+.\033[m\n\033[1m\033[32m     .vvnvnI`    .;==|==;.     :|=||=|.\033[m\n\033[1m\033[32m\033[90m+QmQQm\033[32mpvvnv;\033[90m _yYsyQQWUUQQQm #QmQ#\033[32m:\033[90mQQQWUV\043QQm.\033[m\n\033[1m\033[90m \033[90m-QQWQW\033[32mpvvo\033[90mwZ?.wQQQE\033[32m==<\033[90mQWWQ/QWQW.QQWW\033[32m(:\033[90m jQWQE\033[m\n\033[1m\033[90m  \033[90m-\043QQQQmmU'  jQQQ\033[32m@+=<\033[90mQWQQ)mQQQ.mQQQC\033[32m+;\033[90mjWQQ@'\033[m\n\033[1m\033[90m   \033[90m-\043WQ8Y\033[32mnI:\033[90m   QWQQwgQQWV\033[32m`\033[90mmWQQ.jQWQQgyyWW@!\033[m\n\033[1m\033[90m     \033[32m-1vvnvv.     `~+++`        ++|+++\033[m\n\033[1m\033[32m      +vnvnnv,                 `-|===\033[m\n\033[1m\033[32m       +vnvnvns.           .      :=-\033[m\n\033[1m\033[32m        -Invnvvnsi..___..=sv=.     `\033[m\n\033[1m\033[32m          +Invnvnvnnnnnnnnvvnn;.\033[m\n\033[1m\033[32m            ~|Invnvnvvnvvvnnv}+`\033[m\n\033[1m\033[32m               -~|{*l}*|~\033[m");
    } else if (strcmp(name, "slackware") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m                  :::::::::\033[m\n\033[1m\033[34m            :::::::::::::::::::\033[m\n\033[1m\033[34m         :::::::::::::::::::::::::\033[m\n\033[1m\033[34m       ::::::::\033[37mcllcccccllllllll\033[34m::::::\033[m\n\033[1m\033[34m    :::::::::\033[37mlc               dc\033[34m:::::::\033[m\n\033[1m\033[34m   ::::::::\033[37mcl   clllccllll    oc\033[34m:::::::::\033[m\n\033[1m\033[34m  :::::::::\033[37mo   lc\033[34m::::::::\033[37mco   oc\033[34m::::::::::\033[m\n\033[1m\033[34m ::::::::::\033[37mo    cccclc\033[34m:::::\033[37mclcc\033[34m::::::::::::\033[m\n\033[1m\033[34m :::::::::::\033[37mlc        cclccclc\033[34m:::::::::::::\033[m\n\033[1m\033[34m::::::::::::::\033[37mlcclcc          lc\033[34m::::::::::::\033[m\n\033[1m\033[34m::::::::::\033[37mcclcc\033[34m:::::\033[37mlccclc     oc\033[34m:::::::::::\033[m\n\033[1m\033[34m::::::::::\033[37mo    l\033[34m::::::::::\033[37ml    lc\033[34m:::::::::::\033[m\n\033[1m\033[34m :::::\033[37mcll\033[34m:\033[37mo     clcllcccll     o\033[34m:::::::::::\033[m\n\033[1m\033[34m :::::\033[37mocc\033[34m:\033[37mo                  clc\033[34m:::::::::::\033[m\n\033[1m\033[34m  ::::\033[37mocl\033[34m:\033[37mccslclccclclccclclc\033[34m:::::::::::::\033[m\n\033[1m\033[34m   :::\033[37moclcccccccccccccllllllllllllll\033[34m:::::\033[m\n\033[1m\033[34m    ::\033[37mlcc1lcccccccccccccccccccccccco\033[34m::::\033[m\n\033[1m\033[34m      ::::::::::::::::::::::::::::::::\033[m\n\033[1m\033[34m        ::::::::::::::::::::::::::::\033[m\n\033[1m\033[34m           ::::::::::::::::::::::\033[m\n\033[1m\033[34m                ::::::::::::\033[m");
    } else if (strcmp(name, "opensuse") == 0 || strcmp(name, "opensuse-leap") == 0 || strcmp(name, "opensuse-tumbleweed") == 0 || strcmp(name, "suse") == 0 || strcmp(name, "sles") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[32m           \033[37m.;ldkO0000Okdl;.\033[m\n\033[1m\033[37m       .;d00xl:^''''''^:ok00d;.\033[m\n\033[1m\033[37m     .d00l'                'o00d.\033[m\n\033[1m\033[37m   .d0Kd'\033[32m  Okxol:;,.          \033[37m:O0d\033[m\n\033[1m\033[37m  .OK\033[32mKKK0kOKKKKKKKKKKOxo:,      \033[37mlKO.\033[m\n\033[1m\033[37m ,0K\033[32mKKKKKKKKKKKKKKK0P^\033[37m,,,\033[32m^dx:\033[37m    ;00,\033[m\n\033[1m\033[37m.OK\033[32mKKKKKKKKKKKKKKKk'\033[37m.oOPPb.\033[32m'0k.\033[37m   cKO.\033[m\n\033[1m\033[37m:KK\033[32mKKKKKKKKKKKKKKK: \033[37mkKx..dd \033[32mlKd\033[37m   'OK:\033[m\n\033[1m\033[37mdKK\033[32mKKKKKKKKKOx0KKKd \033[37m^0KKKO' \033[32mkKKc\033[37m   dKd\033[m\n\033[1m\033[37mdKK\033[32mKKKKKKKKKK;.;oOKx,..\033[37m^\033[32m..;kKKK0.\033[37m  dKd\033[m\n\033[1m\033[37m:KK\033[32mKKKKKKKKKK0o;...^cdxxOK0O/^^'  \033[37m.0K:\033[m\n\033[1m\033[37m kKK\033[32mKKKKKKKKKKKKK0x;,,......,;od  \033[37mlKk\033[m\n\033[1m\033[37m '0K\033[32mKKKKKKKKKKKKKKKKKKKK00KKOo^  \033[37mc00'\033[m\n\033[1m\033[37m  'kK\033[32mKKOxddxkOO00000Okxoc;''   \033[37m.dKk'\033[m\n\033[1m\033[37m    l0Ko.                    .c00l'\033[m\n\033[1m\033[37m     'l0Kk:.              .;xK0l'\033[m\n\033[1m\033[37m        'lkK0xl:;,,,,;:ldO0kl'\033[m\n\033[1m\033[37m            '^:ldxkkkkxdl:^'\033[m");
    } else if (strcmp(name, "rhel") == 0 || strcmp(name, "redhat") == 0 || strcmp(name, "rocky") == 0 || strcmp(name, "almalinux") == 0 || strcmp(name, "alma") == 0 || strcmp(name, "oracle") == 0 || strcmp(name, "ol") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m           .MMM..:MMMMMMM\033[m\n\033[1m\033[31m          MMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m          MMMMMMMMMMMMMMMMMMMM.\033[m\n\033[1m\033[31m         MMMMMMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m        ,MMMMMMMMMMMMMMMMMMMMMM:\033[m\n\033[1m\033[31m        MMMMMMMMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m  .MMMM'  MMMMMMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m MMMMMM    `MMMMMMMMMMMMMMMMMMMM.\033[m\n\033[1m\033[31mMMMMMMMM      MMMMMMMMMMMMMMMMMM .\033[m\n\033[1m\033[31mMMMMMMMMM.       `MMMMMMMMMMMMM' MM.\033[m\n\033[1m\033[31mMMMMMMMMMMM.                     MMMM\033[m\n\033[1m\033[31m`MMMMMMMMMMMMM.                 ,MMMMM.\033[m\n\033[1m\033[31m `MMMMMMMMMMMMMMMMM.          ,MMMMMMMM.\033[m\n\033[1m\033[31m    MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m      MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM:\033[m\n\033[1m\033[31m         MMMMMMMMMMMMMMMMMMMMMMMMMMMMMM\033[m\n\033[1m\033[31m            `MMMMMMMMMMMMMMMMMMMMMMMM:\033[m\n\033[1m\033[31m                ``MMMMMMMMMMMMMMMMM'\033[m");
    } else if (strcmp(name, "centos") == 0 || strcmp(name, "centos-stream") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[33m                 ..\033[m\n\033[1m\033[33m               .PLTJ.\033[m\n\033[1m\033[33m              <><><><>\033[m\n\033[1m\033[33m     \033[32mKKSSV' 4KKK \033[33mLJ\033[35m KKKL.'VSSKK\033[m\n\033[1m\033[35m     \033[32mKKV' 4KKKKK \033[33mLJ\033[35m KKKKAL 'VKK\033[m\n\033[1m\033[35m     \033[32mV' ' 'VKKKK \033[33mLJ\033[35m KKKKV' ' 'V\033[m\n\033[1m\033[35m     \033[32m.4MA.' 'VKK \033[33mLJ\033[35m KKV' '.4Mb.\033[m\n\033[1m\033[35m   \033[35m. \033[32mKKKKKA.' 'V \033[33mLJ\033[35m V' '.4KKKKK \033[34m.\033[m\n\033[1m\033[34m \033[35m.4D \033[32mKKKKKKKA.'' \033[33mLJ\033[35m ''.4KKKKKKK \033[34mFA.\033[m\n\033[1m\033[34m\033[35m<QDD ++++++++++++  \033[34m++++++++++++ GFD>\033[m\n\033[1m\033[34m '\033[35mVD \033[34mKKKKKKKK'.. \033[32mLJ \033[33m..'KKKKKKKK \033[34mFV\033[m\n\033[1m\033[34m   \033[35m' \033[34mVKKKKK'. .4 \033[32mLJ \033[33mK. .'KKKKKV \033[34m'\033[m\n\033[1m\033[34m      \033[34m'VK'. .4KK \033[32mLJ \033[33mKKA. .'KV'\033[m\n\033[1m\033[33m     \033[34mA. . .4KKKK \033[32mLJ \033[33mKKKKA. . .4\033[m\n\033[1m\033[33m     \033[34mKKA. 'KKKKK \033[32mLJ \033[33mKKKKK' .4KK\033[m\n\033[1m\033[33m     \033[34mKKSSA. VKKK \033[32mLJ \033[33mKKKV .4SSKK\033[m\n\033[1m\033[33m              \033[32m<><><><>\033[m\n\033[1m\033[32m               \033[32m'MKKM'\033[m\n\033[1m\033[32m                 \033[32m''\033[m");
    } else if (strcmp(name, "kali") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m..............\033[m\n\033[1m\033[34m            ..,;:ccc,.\033[m\n\033[1m\033[34m          ......''';lxO.\033[m\n\033[1m\033[34m.....''''..........,:ld;\033[m\n\033[1m\033[34m           .';;;:::;,,.x,\033[m\n\033[1m\033[34m      ..'''.            0Xxoc:,.  ...\033[m\n\033[1m\033[34m  ....                ,ONkc;,;cokOdc',.\033[m\n\033[1m\033[34m .                   OMo           ':\033[90mdd\033[34mo.\033[m\n\033[1m\033[34m                    dMc               :OO;\033[m\n\033[1m\033[34m                    0M.                 .:o.\033[m\n\033[1m\033[34m                    ;Wd\033[m\n\033[1m\033[34m                     ;XO,\033[m\n\033[1m\033[34m                       ,d0Odlc;,..\033[m\n\033[1m\033[34m                           ..',;:cdOOd::,.\033[m\n\033[1m\033[34m                                    .:d;.':;.\033[m\n\033[1m\033[34m                                       'd,  .'\033[m\n\033[1m\033[34m                                         ;l   ..\033[m\n\033[1m\033[34m                                          .o\033[m\n\033[1m\033[34m                                            c\033[m\n\033[1m\033[34m                                            .'\033[m\n\033[1m\033[34m                                             .\033[m");
    } else if (strcmp(name, "raspbian") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m   \033[32m`.::///+:/-.        --///+//-:`\033[m\n\033[1m\033[32m `+oooooooooooo:   `+oooooooooooo:\033[m\n\033[1m\033[32m  /oooo++//ooooo:  ooooo+//+ooooo.\033[m\n\033[1m\033[32m  `+ooooooo:-:oo-  +o+::/ooooooo:\033[m\n\033[1m\033[32m   `:oooooooo+``    `.oooooooo+-\033[m\n\033[1m\033[32m     `:++ooo/.        :+ooo+/.`\033[31m\033[m\n\033[1m\033[31m        ...`  `.----.` ``..\033[m\n\033[1m\033[31m     .::::-``:::::::::.`-:::-`\033[m\n\033[1m\033[31m    -:::-`   .:::::::-`  `-:::-\033[m\n\033[1m\033[31m   `::.  `.--.`  `` `.---.``.::`\033[m\n\033[1m\033[31m       .::::::::`  -::::::::` `\033[m\n\033[1m\033[31m .::` .:::::::::- `::::::::::``::.\033[m\n\033[1m\033[31m-:::` ::::::::::.  ::::::::::.`:::-\033[m\n\033[1m\033[31m::::  -::::::::.   `-::::::::  ::::\033[m\n\033[1m\033[31m-::-   .-:::-.``....``.-::-.   -::-\033[m\n\033[1m\033[31m .. ``       .::::::::.     `..`..\033[m\n\033[1m\033[31m   -:::-`   -::::::::::`  .:::::`\033[m\n\033[1m\033[31m   :::::::` -::::::::::` :::::::.\033[m\n\033[1m\033[31m   .:::::::  -::::::::. ::::::::\033[m\n\033[1m\033[31m    `-:::::`   ..--.`   ::::::.\033[m\n\033[1m\033[31m      `...`  `...--..`  `...`\033[m\n\033[1m\033[31m            .::::::::::\033[m\n\033[1m\033[31m             `.-::::-`\033[m");
    } else if (strcmp(name, "pop") == 0 || strcmp(name, "pop_os") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[36m             /////////////\033[m\n\033[1m\033[36m         /////////////////////\033[m\n\033[1m\033[36m      ///////\033[37m*767\033[36m////////////////\033[m\n\033[1m\033[36m    //////\033[37m7676767676*\033[36m//////////////\033[m\n\033[1m\033[36m   /////\033[37m76767\033[36m//\033[37m7676767\033[36m//////////////\033[m\n\033[1m\033[36m  /////\033[37m767676\033[36m///\033[37m*76767\033[36m///////////////\033[m\n\033[1m\033[36m ///////\033[37m767676\033[36m///\033[37m76767\033[36m.///\033[37m7676*\033[36m///////\033[m\n\033[1m\033[36m/////////\033[37m767676\033[36m//\033[37m76767\033[36m///\033[37m767676\033[36m////////\033[m\n\033[1m\033[36m//////////\033[37m76767676767\033[36m////\033[37m76767\033[36m/////////\033[m\n\033[1m\033[36m///////////\033[37m76767676\033[36m//////\033[37m7676\033[36m//////////\033[m\n\033[1m\033[36m////////////,\033[37m7676\033[36m,///////\033[37m767\033[36m///////////\033[m\n\033[1m\033[36m/////////////*\033[37m7676\033[36m///////\033[37m76\033[36m////////////\033[m\n\033[1m\033[36m///////////////\033[37m7676\033[36m////////////////////\033[m\n\033[1m\033[36m ///////////////\033[37m7676\033[36m///\033[37m767\033[36m////////////\033[m\n\033[1m\033[36m  //////////////////////\033[37m'\033[36m////////////\033[m\n\033[1m\033[36m   //////\033[37m.7676767676767676767,\033[36m//////\033[m\n\033[1m\033[36m    /////\033[37m767676767676767676767\033[36m/////\033[m\n\033[1m\033[36m      ///////////////////////////\033[m\n\033[1m\033[36m         /////////////////////\033[m\n\033[1m\033[36m             /////////////\033[m");
    } else if (strcmp(name, "deepin") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m                    .............\033[m\n\033[1m\033[34m                .';;;;;;'.       .,;::.\033[m\n\033[1m\033[34m             .,;;;;;;;;;;.      ';;;;;;;;\033[m\n\033[1m\033[34m          .;:::::::::::::::::.   .,::;;,''''',.\033[m\n\033[1m\033[34m         ,'.::::::::::::::::    .;;'.          ';\033[m\n\033[1m\033[34m        ;'   'ccccccc::::::::::,,' :: '..        .:\033[m\n\033[1m\033[34m       ,,       :ccccccc:.  ;;;  .c, '' :.       ,;\033[m\n\033[1m\033[34m      .l.        cllllll' ., .lc  :; .l'       l.\033[m\n\033[1m\033[34m      .c          :llllc  ;cl:  .l' .ll.      :'\033[m\n\033[1m\033[34m      .l           'looc. .   ,o:  'oo'      c,\033[m\n\033[1m\033[34m       .o.          .:ool::coc'  .ooo'      o.\033[m\n\033[1m\033[34m        ::             .....   .;dddo      ;c\033[m\n\033[1m\033[34m         l:...             .';lddddo.     ,o\033[m\n\033[1m\033[34m          lxxxxxdoolllodxxxxxxxxxc      :l\033[m\n\033[1m\033[34m           ,dxxxxxxxxxxxxxxxxxxl.     'o,\033[m\n\033[1m\033[34m             ,dkkkkkkkkkkkkkkkkko;.    .;o;\033[m\n\033[1m\033[34m               .;okkkkkdl;.    .,cl:.\033[m\n\033[1m\033[34m                   .,:cccccccc:,.\033[m");
    } else if (strcmp(name, "garuda") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[31m       .----.\033[m\n\033[1m\033[31m     .'   ,  '.\033[m\n\033[1m\033[31m    .'    '------+\033[m\n\033[1m\033[31m   '.            \\\033[m\n\033[1m\033[31m   '.             \\\033[m\n\033[1m\033[31m    '.             \\\033[m\n\033[1m\033[31m     '.            /\033[m\n\033[1m\033[31m      '._____.    /\033[m\n\033[1m\033[31m    .-'        \\-/\033[m\n\033[1m\033[31m  .'              '.\033[m\n\033[1m\033[31m  |    .--------.  |\033[m\n\033[1m\033[31m  |   /  GARUDA  \\ |\033[m\n\033[1m\033[31m   \\  \\________/  /\033[m\n\033[1m\033[31m    '-..______..-'\033[m");
    } else if (strcmp(name, "elementary") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[39m         eeeeeeeeeeeeeeeee\033[m\n\033[1m\033[39m      eeeeeeeeeeeeeeeeeeeeeee\033[m\n\033[1m\033[39m    eeeee  eeeeeeeeeeee   eeeee\033[m\n\033[1m\033[39m  eeee   eeeee       eee     eeee\033[m\n\033[1m\033[39m eeee   eeee          eee     eeee\033[m\n\033[1m\033[39meee    eee            eee       eee\033[m\n\033[1m\033[39meee   eee            eee        eee\033[m\n\033[1m\033[39mee    eee           eeee       eeee\033[m\n\033[1m\033[39mee    eee         eeeee      eeeeee\033[m\n\033[1m\033[39mee    eee       eeeee      eeeee ee\033[m\n\033[1m\033[39meee   eeee   eeeeee      eeeee  eee\033[m\n\033[1m\033[39meee    eeeeeeeeee     eeeeee    eee\033[m\n\033[1m\033[39m eeeeeeeeeeeeeeeeeeeeeeee    eeeee\033[m\n\033[1m\033[39m  eeeeeeee eeeeeeeeeeee      eeee\033[m\n\033[1m\033[39m    eeeee                 eeeee\033[m\n\033[1m\033[39m      eeeeeee         eeeeeee\033[m\n\033[1m\033[39m         eeeeeeeeeeeeeeeee\033[m");
    } else if (strcmp(name, "zorin") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m        `osssssssssssssssssssso`\033[m\n\033[1m\033[34m       .osssssssssssssssssssssso.\033[m\n\033[1m\033[34m      .+oooooooooooooooooooooooo+.\033[m\n\033[m\n\033[m\n\033[1m\033[34m  `::::::::::::::::::::::.         .:`\033[m\n\033[1m\033[34m `+ssssssssssssssssss+:.`     `.:+ssso`\033[m\n\033[1m\033[34m.ossssssssssssssso/.       `-+ossssssso.\033[m\n\033[1m\033[34mssssssssssssso/-`      `-/osssssssssssss\033[m\n\033[1m\033[34m.ossssssso/-`      .-/ossssssssssssssso.\033[m\n\033[1m\033[34m `+sss+:.      `.:+ssssssssssssssssss+`\033[m\n\033[1m\033[34m  `:.         .::::::::::::::::::::::`\033[m\n\033[m\n\033[m\n\033[1m\033[34m      .+oooooooooooooooooooooooo+.\033[m\n\033[1m\033[34m       -osssssssssssssssssssssso-\033[m\n\033[1m\033[34m        `osssssssssssssssssssso`\033[m");
    } else if (strcmp(name, "android") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[32m         -o          o-\033[m\n\033[1m\033[32m          +hydNNNNdyh+\033[m\n\033[1m\033[32m        +mMMMMMMMMMMMMm+\033[m\n\033[1m\033[32m      `dMM\033[37mm:\033[32mNMMMMMMN\033[37m:m\033[32mMMd`\033[m\n\033[1m\033[32m      hMMMMMMMMMMMMMMMMMMh\033[m\n\033[1m\033[32m  ..  yyyyyyyyyyyyyyyyyyyy  ..\033[m\n\033[1m\033[32m.mMMm`MMMMMMMMMMMMMMMMMMMM`mMMm.\033[m\n\033[1m\033[32m:MMMM-MMMMMMMMMMMMMMMMMMMM-MMMM:\033[m\n\033[1m\033[32m:MMMM-MMMMMMMMMMMMMMMMMMMM-MMMM:\033[m\n\033[1m\033[32m:MMMM-MMMMMMMMMMMMMMMMMMMM-MMMM:\033[m\n\033[1m\033[32m:MMMM-MMMMMMMMMMMMMMMMMMMM-MMMM:\033[m\n\033[1m\033[32m-MMMM-MMMMMMMMMMMMMMMMMMMM-MMMM-\033[m\n\033[1m\033[32m +yy+ MMMMMMMMMMMMMMMMMMMM +yy+\033[m\n\033[1m\033[32m      mMMMMMMMMMMMMMMMMMMm\033[m\n\033[1m\033[32m      `/++MMMMh++hMMMM++/`\033[m\n\033[1m\033[32m          MMMMo  oMMMM\033[m\n\033[1m\033[32m          MMMMo  oMMMM\033[m\n\033[1m\033[32m          oNMm-  -mMNs\033[m");
    } else if (strcmp(name, "mageia") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[36m   *\033[m\n\033[1m\033[36m    *\033[m\n\033[1m\033[36m   **\033[m\n\033[1m\033[36m  ****\033[m\n\033[1m\033[36m   * *        /\\__/\\\033[m\n\033[1m\033[36m  *   *      /      \\\033[m\n\033[1m\033[36m *     *      \\      /\033[m\n\033[1m\033[36m**     **      \\____/\033[m\n\033[1m\033[36m *     *\033[m\n\033[1m\033[36m  *   *\033[m\n\033[1m\033[36m   ***\033[m");
    } else if (strcmp(name, "mx") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[39mMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMNMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMNs..yMMMMMMMMMMMMMm: +NMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMN+    :mMMMMMMMMMNo` -dMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMs.   `oNMMMMMMh- `sNMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMN/    -hMMMN+  :dMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMMMh-    +ms. .sMMMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMMMMN+`   `  +NMMMMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMMMNMMd:    .dMMMMMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMm/-hMd-     `sNMMMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMMNo`   -` :h/    -dMMMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMMMd:       /NMMh-   `+NMMMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMMNo`         :mMMN+`   `-hMMMMMMMM\033[m\n\033[1m\033[39mMMMMMMh.            `oNMMd:    `/mMMMMMM\033[m\n\033[1m\033[39mMMMMm/                -hMd-      `sNMMMM\033[m\n\033[1m\033[39mMMNs`                   -          :dMMM\033[m\n\033[1m\033[39mMm:                                 `oMM\033[m\n\033[1m\033[39mMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM\033[m");
    } else if (strcmp(name, "devuan") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[35m   ..,,;;;::;,..\033[m\n\033[1m\033[35m           `':ddd;:,.\033[m\n\033[1m\033[35m                 `'dPPd:,.\033[m\n\033[1m\033[35m                     `:b\043\043b`.\033[m\n\033[1m\033[35m                        'P\043\043\043d`\033[m\n\033[1m\033[35m                         .\043\043\043\043\043`\033[m\n\033[1m\033[35m                         ;\043\043\043\043\043P\033[m\n\033[1m\033[35m                      .:P\043\043\043\043\043\043`\033[m\n\033[1m\033[35m                  .,:b\043\043\043\043\043\043\043;'\033[m\n\033[1m\033[35m             .,:dP\043\043\043\043\043\043\043\043b:'\033[m\n\033[1m\033[35m      .,:;db\043\043\043\043\043\043\043\043\043\043Pd'`\033[m\n\033[1m\033[35m ,db\043\043\043\043\043\043\043\043\043\043\043\043\043\043b:'`\033[m\n\033[1m\033[35m:\043\043\043\043\043\043\043\043\043\043\043\043b:'`\033[m\n\033[1m\033[35m `\043\043\043\043\043bd:''`\033[m\n\033[1m\033[35m   `'''`\033[m");
    } else if (strcmp(name, "parrot") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[36m  `:oho/-`\033[m\n\033[1m\033[36m`mMMMMMMMMMMMNmmdhy-\033[m\n\033[1m\033[36m dMMMMMMMMMMMMMMMMMMs`\033[m\n\033[1m\033[36m +MMsohNMMMMMMMMMMMMMm/\033[m\n\033[1m\033[36m .My   .+dMMMMMMMMMMMMMh.\033[m\n\033[1m\033[36m  +       :NMMMMMMMMMMMMNo\033[m\n\033[1m\033[36m           `yMMMMMMMMMMMMMm:\033[m\n\033[1m\033[36m             /NMMMMMMMMMMMMMy`\033[m\n\033[1m\033[36m              .hMMMMMMMMMMMMMN+\033[m\n\033[1m\033[36m                  ``-NMMMMMMMMMd-\033[m\n\033[1m\033[36m                     /MMMMMMMMMMMs`\033[m\n\033[1m\033[36m                      mMMMMMMMsyNMN/\033[m\n\033[1m\033[36m                      +MMMMMMMo  :sNh.\033[m\n\033[1m\033[36m                      `NMMMMMMm     -o/\033[m\n\033[1m\033[36m                       oMMMMMMM.\033[m\n\033[1m\033[36m                       `NMMMMMM+\033[m\n\033[1m\033[36m                        +MMd/NMh\033[m\n\033[1m\033[36m                         mMm -mN`\033[m\n\033[1m\033[36m                         /MM  `h:\033[m\n\033[1m\033[36m                          dM`   .\033[m\n\033[1m\033[36m                          :M-\033[m\n\033[1m\033[36m                           d:\033[m\n\033[1m\033[36m                           -+\033[m\n\033[1m\033[36m                            -\033[m");
    } else if (strcmp(name, "solus") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m\033[37m            -```````````\033[m\n\033[1m\033[37m          `-+/------------.`\033[m\n\033[1m\033[37m       .---:mNo---------------.\033[m\n\033[1m\033[37m     .-----yMMMy:---------------.\033[m\n\033[1m\033[37m   `------oMMMMMm/----------------`\033[m\n\033[1m\033[37m  .------/MMMMMMMN+----------------.\033[m\n\033[1m\033[37m .------/NMMMMMMMMm-+/--------------.\033[m\n\033[1m\033[37m`------/NMMMMMMMMMN-:mh/-------------`\033[m\n\033[1m\033[37m.-----/NMMMMMMMMMMM:-+MMd//oso/:-----.\033[m\n\033[1m\033[37m-----/NMMMMMMMMMMMM+--mMMMh::smMmyo:--\033[m\n\033[1m\033[37m----+NMMMMMMMMMMMMMo--yMMMMNo-:yMMMMd/.\033[m\n\033[1m\033[37m.--oMMMMMMMMMMMMMMMy--yMMMMMMh:-yMMMy-`\033[m\n\033[1m\033[37m`-sMMMMMMMMMMMMMMMMh--dMMMMMMMd:/Ny+y.\033[m\n\033[1m\033[37m`-/+osyhhdmmNNMMMMMm-/MMMMMMMmh+/ohm+\033[m\n\033[1m\033[37m  .------------:://+-/++++++\033[34moshddys:\033[m\n\033[1m\033[34m   -hhhhyyyyyyyyyyyhhhhddddhysssso-\033[m\n\033[1m\033[34m    `:ossssssyysssssssssssssssso:`\033[m\n\033[1m\033[34m      `:+ssssssssssssssssssss+-\033[m\n\033[1m\033[34m         `-/+ssssssssssso+/-`\033[m\n\033[1m\033[34m              `.-----..`\033[m");
    } else if (strcmp(name, "arco") == 0 || strcmp(name, "arcolinux") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m                   /-\033[m\n\033[1m\033[34m                  ooo:\033[m\n\033[1m\033[34m                 yoooo/\033[m\n\033[1m\033[34m                yooooooo\033[m\n\033[1m\033[34m               yooooooooo\033[m\n\033[1m\033[34m              yooooooooooo\033[m\n\033[1m\033[34m            .yooooooooooooo\033[m\n\033[1m\033[34m           .oooooooooooooooo\033[m\n\033[1m\033[34m          .oooooooarcoooooooo\033[m\n\033[1m\033[34m         .ooooooooo-oooooooooo\033[m\n\033[1m\033[34m        .ooooooooo-  oooooooooo\033[m\n\033[1m\033[34m       :ooooooooo.    :ooooooooo\033[m\n\033[1m\033[34m      :ooooooooo.      :ooooooooo\033[m\n\033[1m\033[34m     :oooarcooo         .oooarcooo\033[m\n\033[1m\033[34m    :ooooooooy           .ooooooooo\033[m\n\033[1m\033[34m   \033[34m:ooooooooo   \033[37m/ooooooooooooooooooo\033[m\n\033[1m\033[37m  \033[34m:ooooooooo      \033[37m.-ooooooooooooooooo.\033[m\n\033[1m\033[37m  \033[34mooooooooo-            \033[37m-ooooooooooooo.\033[m\n\033[1m\033[37m \033[34mooooooooo-                \033[37m.-oooooooooo.\033[m\n\033[1m\033[37m\033[34mooooooooo.                    \033[37m-ooooooooo\033[m");
    } else if (strcmp(name, "amazon") == 0 || strcmp(name, "amzn") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[33m             `-/oydNNdyo:.`\033[m\n\033[1m\033[33m      `.:+shmMMMMMMMMMMMMMMmhs+:.`\033[m\n\033[1m\033[33m    -+hNNMMMMMMMMMMMMMMMMMMMMMMNNho-\033[m\n\033[1m\033[33m.``      -/+shmNNMMMMMMNNmhs+/-      ``.\033[m\n\033[1m\033[33mdNmhs+:.       `.:/oo/:.`       .:+shmNd\033[m\n\033[1m\033[33mdMMMMMMMNdhs+:..        ..:+shdNMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMNds    odNMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33mdMMMMMMMMMMMMMMMMh    yMMMMMMMMMMMMMMMMd\033[m\n\033[1m\033[33m.:+ydNMMMMMMMMMMMh    yMMMMMMMMMMMNdy+:.\033[m\n\033[1m\033[33m     `.:+shNMMMMMh    yMMMMMNhs+:``\033[m\n\033[1m\033[33m            `-+shy    shs+:`\033[m");
    } else if (strcmp(name, "kubuntu") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m\033[34m           `.:/ossyyyysso/:.\033[m\n\033[1m\033[34m        .:oyyyyyyyyyyyyyyyyyyo:`\033[m\n\033[1m\033[34m      -oyyyyyyyo\033[37mdMMy\033[34myyyyyyysyyyyo-\033[m\n\033[1m\033[34m    -syyyyyyyyyy\033[37mdMMy\033[34moyyyy\033[37mdmMMy\033[34myyyys-\033[m\n\033[1m\033[34m   oyyys\033[37mdMy\033[34msyyyy\033[37mdMMMMMMMMMMMMMy\033[34myyyyyyo\033[m\n\033[1m\033[34m `oyyyy\033[37mdMMMMy\033[34msyysoooooo\033[37mdMMMMy\033[34myyyyyyyyo`\033[m\n\033[1m\033[34m oyyyyyy\033[37mdMMMMy\033[34myyyyyyyyyyys\033[37mdMMy\033[34msssssyyyo\033[m\n\033[1m\033[34m-yyyyyyyy\033[37mdMy\033[34msyyyyyyyyyyyyyys\033[37mdMMMMMy\033[34msyyy-\033[m\n\033[1m\033[34moyyyysoo\033[37mdMy\033[34myyyyyyyyyyyyyyyyyy\033[37mdMMMMy\033[34msyyyo\033[m\n\033[1m\033[34myyys\033[37mdMMMMMy\033[34myyyyyyyyyyyyyyyyyysosyyyyyyyy\033[m\n\033[1m\033[34myyys\033[37mdMMMMMy\033[34myyyyyyyyyyyyyyyyyyyyyyyyyyyyy\033[m\n\033[1m\033[34moyyyyysos\033[37mdy\033[34myyyyyyyyyyyyyyyyyy\033[37mdMMMMy\033[34msyyyo\033[m\n\033[1m\033[34m-yyyyyyyy\033[37mdMy\033[34msyyyyyyyyyyyyyys\033[37mdMMMMMy\033[34msyyy-\033[m\n\033[1m\033[34m oyyyyyy\033[37mdMMMy\033[34msyyyyyyyyyyys\033[37mdMMy\033[34moyyyoyyyo\033[m\n\033[1m\033[34m `oyyyy\033[37mdMMMy\033[34msyyyoooooo\033[37mdMMMMy\033[34moyyyyyyyyo\033[m\n\033[1m\033[34m   oyyysyyoyyyys\033[37mdMMMMMMMMMMMy\033[34myyyyyyyo\033[m\n\033[1m\033[34m    -syyyyyyyyy\033[37mdMMMy\033[34msyyy\033[37mdMMMy\033[34msyyyys-\033[m\n\033[1m\033[34m      -oyyyyyyy\033[37mdMMy\033[34myyyyyysosyyyyo-\033[m\n\033[1m\033[34m        ./oyyyyyyyyyyyyyyyyyyo/.\033[m\n\033[1m\033[34m           `.:/oosyyyysso/:.`\033[m");
    } else if (strcmp(name, "lubuntu") == 0) {
        color[0] = 0;
        return("\033[m\033[1m\033[34m           `.:/ossyyyysso/:.\033[m\n\033[1m\033[34m        `.:yyyyyyyyyyyyyyyyyy:.`\033[m\n\033[1m\033[34m      .:yyyyyyyyyyyyyyyyyyyyyyyy:.\033[m\n\033[1m\033[34m    .:yyyyyyyyyyyyyyyyyyyyyyyyyyyy:.\033[m\n\033[1m\033[34m   -yyyyyyyyyyyyyy\033[37m+hNMMMNh+\033[34myyyyyyyyy-\033[m\n\033[1m\033[34m  :yy\033[37mmNy+\033[34myyyyyyyy\033[37m+Nmso++smMdhyysoo+\033[34myy:\033[m\n\033[1m\033[34m -yy\033[37m+MMMmmy\033[34myyyyyy\033[37mhh\033[34myyyyyyyyyyyyyyyyyyy-\033[m\n\033[1m\033[34m.yyyy\033[37mNMN\033[34myy\033[37mshhs\033[34myyy\033[37m+o\033[34myyyyyyyyyyyyyyyyyyyy.\033[m\n\033[1m\033[34m:yyyy\033[37moNM+\033[34myyyy\033[37m+sso\033[34myyyyyyy\033[37mss\033[34myyyyyyyyyyyyy:\033[m\n\033[1m\033[34m:yyyyy\033[37m+dNs\033[34myyyyyyy\033[37m++\033[34myyyyy\033[37moN+\033[34myyyyyyyyyyyy:\033[m\n\033[1m\033[34m:yyyyy\033[37moMMmhysso\033[34myyyyyyyyyy\033[37mmN+\033[34myyyyyyyyyyy:\033[m\n\033[1m\033[34m:yyyyyy\033[37mhMm\033[34myyyyy\033[37m+++\033[34myyyyyyy\033[37m+MN\033[34myyyyyyyyyyy:\033[m\n\033[1m\033[34m.yyyyyyy\033[37mohmy+\033[34myyyyyyyyyyyyy\033[37mNMh\033[34myyyyyyyyyy.\033[m\n\033[1m\033[34m -yyyyyyyyyy\033[37m++\033[34myyyyyyyyyyyy\033[37mMMh\033[34myyyyyyyyy-\033[m\n\033[1m\033[34m  :yyyyyyyyyyyyyyyyyyyyy\033[37m+mMN+\033[34myyyyyyyy:\033[m\n\033[1m\033[34m   -yyyyyyyyyyyyyyyyy\033[37m+sdMMd+\033[34myyyyyyyy-\033[m\n\033[1m\033[34m    .:yyyyyyyyy\033[37mhmdmmNMNdy+\033[34myyyyyyyy:.\033[m\n\033[1m\033[34m      .:yyyyyyy\033[37mmy\033[34myyyyyyyyyyyyyyy:.\033[m\n\033[1m\033[34m        `.:yyyy\033[37ms\033[34myyyyyyyyyyyyy:.`\033[m\n\033[1m\033[34m           `.:/oosyyyysso/:.`\033[m");
    }
    return(null);
}

fn os_art(Art* a, u8* id, u8* idlike, u8* color, u64 cap, u64 cols) -> u64 {
    u64 cbuf[1];
    cbuf[0] = 0;
    u8* body = logo_body(id, cbuf*adr, cols);
    if (body == null) {
        u8 tok[64];
        u64 pos = 0;
        while (next_token(idlike, pos*adr, tok*adr, 64) == 1) {
            body = logo_body(tok*adr, cbuf*adr, cols);
            if (body != null) {
                break;
            }
        }
    }
    if (body == null) {
        return(0);
    }
    art_body(a, body);
    art_color_escape(color, cap, cbuf[0]);
    return(a->count);
}

fn art_load(Art* a, u8* path) -> u64 {
    u64 n = read_path(path, a->data, 65536);
    if (n == 0) {
        return(0);
    }
    // .ans files may end with an EOF marker (0x1A) and a 128-byte SAUCE
    // record; neither is art. Truncate both so they are not printed.
    if (1) {
        u64 i2 = 0;
        while (i2 < n) {
            if (a->data[i2] == 26) {
                n = i2;
                break;
            }
            i2 = i2 + 1;
        }
    }
    if (n >= 128) {
        u8* sauce = a->data + n - 128;
        if (sauce[0] == 83 && sauce[1] == 65 && sauce[2] == 85 && sauce[3] == 67 && sauce[4] == 69) {
            n = n - 128;
        }
    }
    u64 i = 0;
    u64 count = 0;
    while (i < n && count < 256) {
        u64 start = i;
        while (i < n && a->data[i] != 10) {
            if (a->data[i] == 9) {
                a->data[i] = 32;
            }
            i = i + 1;
        }
        u64 end = i;
        if (i < n) {
            a->data[i] = 0;
            i = i + 1;
        } else {
            a->data[n] = 0;
        }
        while (end > start && (a->data[end - 1] == 32 || a->data[end - 1] == 13)) {
            end = end - 1;
        }
        a->offs[count] = start;
        a->lens[count] = end - start;
        a->data[end] = 0;
        count = count + 1;
    }
    a->count = count;
    while (a->count > 0 && a->lens[a->count - 1] == 0) {
        a->count = a->count - 1;
    }
    art_finish(a);
    return(a->count);
}

fn release_value(u8* key, u8* dst, u64 cap) -> u64 {
    u8 buf[2048];
    buf[0] = 0;
    memset(dst, 0, cap);
    u64 n = read_path("/etc/os-release", buf*adr, 2000);
    if (n == 0) {
        return(0);
    }
    u64 klen = strlen(key);
    u64 i = 0;
    while (i < n) {
        u64 start = i;
        while (i < n && buf[i] != 10) {
            i = i + 1;
        }
        u64 end = i;
        if (i < n) {
            i = i + 1;
        }
        if (end - start >= klen) {
            u64 j = 0;
            u64 ok = 1;
            while (j < klen) {
                if (buf[start + j] != key[j]) {
                    ok = 0;
                    break;
                }
                j = j + 1;
            }
            if (ok == 1) {
                u64 v = start + klen;
                while (v < end && (buf[v] == 32 || buf[v] == 9)) {
                    v = v + 1;
                }
                u64 w = 0;
                while (v < end && w + 1 < cap) {
                    dst[w] = buf[v];
                    w = w + 1;
                    v = v + 1;
                }
                dst[w] = 0;
                u64 len = strlen(dst);
                if (len >= 2 && (dst[0] == 34 || dst[0] == 39) && dst[len - 1] == dst[0]) {
                    u64 a = 1;
                    u64 b = 0;
                    while (a + 1 < len && b + 1 < cap) {
                        dst[b] = dst[a];
                        a = a + 1;
                        b = b + 1;
                    }
                    dst[b] = 0;
                }
                return(strlen(dst));
            }
        }
    }
    return(0);
}

fn next_token(u8* src, u64* at, u8* dst, u64 cap) -> u64 {
    u64 i = at[0];
    while (src[i] == 32 || src[i] == 9 || src[i] == 34 || src[i] == 39) {
        i = i + 1;
    }
    u64 j = 0;
    while (src[i] != 0 && src[i] != 32 && src[i] != 9 && j + 1 < cap) {
        dst[j] = src[i];
        j = j + 1;
        i = i + 1;
    }
    dst[j] = 0;
    at[0] = i;
    if (j > 0) {
        return(1);
    }
    return(0);
}

fn art_try_name(Art* a, u8* dir, u8* name) -> u64 {
    if (name[0] == 0) {
        return(0);
    }
    u8 f[300];
    u64 j = 0;
    u64 i = 0;
    while (name[i] != 0 && j + 5 < 300) {
        f[j] = name[i];
        j = j + 1;
        i = i + 1;
    }
    f[j] = 46;
    f[j + 1] = 116;
    f[j + 2] = 120;
    f[j + 3] = 116;
    f[j + 4] = 0;
    u8 path[700];
    join_path(dir, f*adr, path*adr, 700);
    u64 loaded = art_load(a, path*adr);
    if (loaded > 0) {
        return(loaded);
    }
    // ANSI art: keep the escape sequences, the terminal renders the colors.
    f[j + 1] = 97;
    f[j + 2] = 110;
    f[j + 3] = 115;
    join_path(dir, f*adr, path*adr, 700);
    loaded = art_load(a, path*adr);
    if (loaded > 0) {
        return(loaded);
    }
    join_path(dir, name, path*adr, 700);
    return(art_load(a, path*adr));
}

fn art_find(Art* a, u64 envp) -> u64 {
    u8 id[128];
    u8 like[256];
    id[0] = 0;
    like[0] = 0;
    release_value("ID=", id*adr, 128);
    release_value("ID_LIKE=", like*adr, 256);

    u8 nb0[96];
    u8 nb1[96];
    u8 nb2[96];
    u8 nb3[96];
    u8 nb4[96];
    u8* names[5];
    nb0[0] = 0;
    nb1[0] = 0;
    nb2[0] = 0;
    nb3[0] = 0;
    nb4[0] = 0;
    u64 count = 0;
    if (id[0] != 0) {
        copy_trim(id*adr, strlen(id*adr), nb0*adr, 96);
        names[count] = nb0*adr;
        count = count + 1;
    }
    u64 pos = 0;
    if (next_token(like*adr, pos*adr, nb1*adr, 96) == 1) {
        names[count] = nb1*adr;
        count = count + 1;
    }
    if (next_token(like*adr, pos*adr, nb2*adr, 96) == 1) {
        names[count] = nb2*adr;
        count = count + 1;
    }
    if (next_token(like*adr, pos*adr, nb3*adr, 96) == 1) {
        names[count] = nb3*adr;
        count = count + 1;
    }
    copy_trim("linux", 5, nb4*adr, 96);
    names[count] = nb4*adr;
    count = count + 1;

    u8 r0[512];
    u8 r1[512];
    u8 r2[512];
    u8 r3[512];
    u8 r4[512];
    u8 r5[512];
    u8 r6[512];
    u8 r7[512];
    u8* roots[8];
    u64 rcount = 0;
    u8 b[512];
    u8* xdg = getenv(envp, "XDG_CONFIG_HOME");
    if (xdg != null) {
        if (xdg[0] != 0) {
            join_path(xdg, "fasterfetch/ascii", b*adr, 512);
            copy_trim(b*adr, strlen(b*adr), r0*adr, 512);
            roots[rcount] = r0*adr;
            rcount = rcount + 1;
            join_path(xdg, "fasterfetch", b*adr, 512);
            copy_trim(b*adr, strlen(b*adr), r1*adr, 512);
            roots[rcount] = r1*adr;
            rcount = rcount + 1;
        }
    }
    u8* home = getenv(envp, "HOME");
    if (home != null) {
        if (home[0] != 0) {
            join_path(home, ".config/fasterfetch/ascii", b*adr, 512);
            copy_trim(b*adr, strlen(b*adr), r2*adr, 512);
            roots[rcount] = r2*adr;
            rcount = rcount + 1;
            join_path(home, ".config/fasterfetch", b*adr, 512);
            copy_trim(b*adr, strlen(b*adr), r3*adr, 512);
            roots[rcount] = r3*adr;
            rcount = rcount + 1;
            join_path(home, ".local/share/fasterfetch/ascii", b*adr, 512);
            copy_trim(b*adr, strlen(b*adr), r4*adr, 512);
            roots[rcount] = r4*adr;
            rcount = rcount + 1;
        }
    }
    copy_trim("/etc/fasterfetch/ascii", 22, r5*adr, 512);
    roots[rcount] = r5*adr;
    rcount = rcount + 1;
    copy_trim("/usr/share/fasterfetch/ascii", 28, r6*adr, 512);
    roots[rcount] = r6*adr;
    rcount = rcount + 1;
    copy_trim("/usr/local/share/fasterfetch/ascii", 34, r7*adr, 512);
    roots[rcount] = r7*adr;
    rcount = rcount + 1;

    u64 i = 0;
    while (i < count) {
        u64 j = 0;
        while (j < rcount) {
            u64 loaded = art_try_name(a, roots[j], names[i]);
            if (loaded > 0) {
                return(loaded);
            }
            j = j + 1;
        }
        i = i + 1;
    }
    i = 0;
    while (i < rcount) {
        u64 loaded = art_try_name(a, roots[i], "ascii");
        if (loaded > 0) {
            return(loaded);
        }
        i = i + 1;
    }
    return(0);
}

fn read_path(u8* path, u8* buf, u64 cap) -> u64 {
    u64 fd = sys_open(path, O_RDONLY, 0);
    u64 total = 0;
    u64 r = 0;
    if (syscall_error(fd) == 1) {
        return(0);
    }
    while (total + 1 < cap) {
        r = sys_read(fd, buf + total, cap - 1 - total);
        if (syscall_error(r) == 1) {
            sys_close(fd);
            if (total == 0) {
                return(0);
            }
            break;
        }
        if (r == 0) {
            break;
        }
        total = total + r;
    }
    sys_close(fd);
    buf[total] = 0;
    return(total);
}

fn copy_trim(u8* src, u64 n, u8* dst, u64 cap) {
    u64 i = 0;
    u64 j = 0;
    u64 last = 0;
    while (i < n) {
        u8 c = src[i];
        if (c == 0 || c == 10 || c == 13) {
            break;
        }
        if (c == 9) {
            c = 32;
        }
        if (j + 1 < cap) {
            dst[j] = c;
            j = j + 1;
            if (c != 32) {
                last = j;
            }
        }
        i = i + 1;
    }
    u64 first = 0;
    while (first < last && dst[first] == 32) {
        first = first + 1;
    }
    u64 k = 0;
    while (first < last) {
        dst[k] = dst[first];
        k = k + 1;
        first = first + 1;
    }
    dst[k] = 0;
}

fn read_trim_path(u8* path, u8* dst, u64 cap) {
    u8 tmp[1024];
    u64 n = read_path(path, tmp*adr, 1000);
    copy_trim(tmp*adr, n, dst, cap);
}

fn value_after(u8* text, u8* key) -> u64 {
    u8* p = strstr(text, key);
    if (p == null) {
        return(0);
    }
    p = p + strlen(key);
    while (p[0] == 32 || p[0] == 9) {
        p = p + 1;
    }
    u64 v = 0;
    while (p[0] >= 48 && p[0] <= 57) {
        v = v * 10 + (u64)(p[0] - 48);
        p = p + 1;
    }
    return(v);
}

fn text_after_key(u8* text, u8* key, u8* dst, u64 cap) {
    u8* p = strstr(text, key);
    if (p == null) {
        dst[0] = 0;
        return;
    }
    p = p + strlen(key);
    while (p[0] == 32 || p[0] == 9) {
        p = p + 1;
    }
    if (p[0] == 58) {
        p = p + 1;
        while (p[0] == 32 || p[0] == 9) {
            p = p + 1;
        }
    }
    u64 j = 0;
    while (p[0] != 0 && p[0] != 10 && p[0] != 13 && j + 1 < cap) {
        dst[j] = p[0];
        j = j + 1;
        p = p + 1;
    }
    while (j > 0 && dst[j - 1] == 32) {
        j = j - 1;
    }
    dst[j] = 0;
}

fn env_or(u64 envp, u8* name, u8* def) -> u8* {
    u8* v = getenv(envp, name);
    if (v == null) {
        return(def);
    }
    return(v);
}

fn has_env(u64 envp, u8* name) -> u64 {
    u8* v = getenv(envp, name);
    if (v == null) {
        return(0);
    }
    return(1);
}

fn has_word(u8* s, u8* word) -> u64 {
    if (strstr(s, word) == null) {
        return(0);
    }
    return(1);
}

fn basename(u8* path, u8* dst, u64 cap) {
    u64 start = 0;
    u64 i = 0;
    while (path[i] != 0) {
        if (path[i] == 47) {
            start = i + 1;
        }
        i = i + 1;
    }
    u64 j = 0;
    while (path[start] != 0 && j + 1 < cap) {
        dst[j] = path[start];
        j = j + 1;
        start = start + 1;
    }
    dst[j] = 0;
}

// Minimal getdents64 directory iterator. The installed Wand unistd library
// declares DIR but the checker does not expose it, so keep our own here.
fn ff_u16(u8* p) -> u16 {
    u16 v = 0;
    v = v | ((u16)p[0]);
    v = v | (((u16)p[1]) << 8);
    return(v);
}

fn ff_isatty(u64 fd) -> u64 {
    u8 tbuf[64];
    u64 r = sys_ioctl(fd, 0x5401, tbuf*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn ff_opendir(u8* path) -> DirIter* {
    i64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
    if (syscall_error(fd) == 1) {
        return(null);
    }
    DirIter* d = mloc(0, 2328);
    if (d == null) {
        sys_close(fd);
        return(null);
    }
    d->fd = fd;
    d->pos = 0;
    d->len = 0;
    return(d);
}

fn ff_readdir(DirIter* d) -> u8* {
    while (1) {
        if (d->pos >= d->len) {
            i64 n = sys_getdents64(d->fd, d->buf, 2048);
            if (n <= 0) {
                return(null);
            }
            d->pos = 0;
            d->len = (u64)n;
        }
        u64 off = d->pos;
        u16 reclen = ff_u16(d->buf + off + 16);
        if (reclen == 0) {
            return(null);
        }
        u64 name_len = (u64)reclen - 19;
        if (name_len >= 256) {
            name_len = 255;
        }
        u64 k = 0;
        while (k < name_len) {
            d->name[k] = d->buf[off + 19 + k];
            k = k + 1;
        }
        d->name[name_len] = 0;
        d->pos = d->pos + (u64)reclen;
        if (strcmp(d->name*adr, ".") != 0 && strcmp(d->name*adr, "..") != 0) {
            return(d->name*adr);
        }
    }
    return(null);
}

fn ff_closedir(DirIter* d) {
    if (d != null) {
        sys_close(d->fd);
        mfree_map(d);
    }
}

fn path_exists(u8* path) -> u64 {
    u8 st[256];
    u64 r = sys_stat(path, st*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn count_dir_entries(u8* path) -> u64 {
    u64 n = 0;
    DirIter* d = ff_opendir(path);
    if (d == null) {
        return(0);
    }
    while (ff_readdir(d) != null) {
        n = n + 1;
    }
    ff_closedir(d);
    return(n);
}

fn count_suffix(u8* path, u8* suffix) -> u64 {
    u64 n = 0;
    u64 slen = strlen(suffix);
    DirIter* d = ff_opendir(path);
    if (d == null) {
        return(0);
    }
    while (1) {
        u8* name = ff_readdir(d);
        if (name == null) {
            break;
        }
        u64 len = strlen(name);
        if (len >= slen) {
            u8* tail = name + (len - slen);
            if (strcmp(tail, suffix) == 0) {
                n = n + 1;
            }
        }
    }
    ff_closedir(d);
    return(n);
}

fn count_plist_key(u8* path, u8* key) -> u64 {
    u8* buf = mloc(0, 16777216);
    if (buf == null) {
        return(0);
    }
    u64 n = read_path(path, buf, 16777216);
    u64 c = 0;
    if (n > 0) {
        c = count_marker(buf, n, key);
    }
    mfree_map(buf);
    return(c);
}

fn rd_u32(u8* p) -> u64 {
    u64 v = 0;
    v = v | (u64)p[0];
    v = v | ((u64)p[1] << 8);
    v = v | ((u64)p[2] << 16);
    v = v | ((u64)p[3] << 24);
    return(v);
}

// Run an absolute-path command with up to two args and count output lines.
// Used for package managers whose databases are not plain text (rpm).
fn run_count_lines(u8* exe, u8* a1, u8* a2) -> u64 {
    if (path_exists(exe) == 0) {
        return(0);
    }
    u8 fds[8];
    u64 r = sys_pipe(fds*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    u64 rfd = rd_u32(fds*adr);
    u64 wfd = rd_u32(fds*adr + 4);
    i64 pid = sys_fork();
    if (syscall_error((u64)pid) == 1) {
        sys_close(rfd);
        sys_close(wfd);
        return(0);
    }
    if (pid == 0) {
        sys_dup2(wfd, 1);
        sys_dup2(wfd, 2);
        sys_close(rfd);
        sys_close(wfd);
        u8* argv[4];
        argv[0] = exe;
        argv[1] = a1;
        argv[2] = a2;
        argv[3] = null;
        u8* envp[1];
        envp[0] = null;
        sys_execve(exe, argv*adr, envp*adr);
        sys_exit(127);
    }
    sys_close(wfd);
    u8 buf[4096];
    u64 lines = 0;
    while (1) {
        u64 n = sys_read(rfd, buf*adr, 4096);
        if (syscall_error(n) == 1 || n == 0) {
            break;
        }
        u64 i = 0;
        while (i < n) {
            if (buf[i] == 10) {
                lines = lines + 1;
            }
            i = i + 1;
        }
    }
    sys_close(rfd);
    u8 status[8];
    sys_wait4((u64)pid, status*adr, 0, null);
    return(lines);
}

fn proc_pid_path(u8* dst, u64 cap, u64 pid, u8* suffix) {
    u8 num[24];
    utoa(pid, num*adr);
    u8* prefix = "/proc/";
    u64 j = 0;
    u64 i = 0;
    while (prefix[i] != 0 && j + 1 < cap) {
        dst[j] = prefix[i];
        j = j + 1;
        i = i + 1;
    }
    i = 0;
    while (num[i] != 0 && j + 1 < cap) {
        dst[j] = num[i];
        j = j + 1;
        i = i + 1;
    }
    i = 0;
    while (suffix[i] != 0 && j + 1 < cap) {
        dst[j] = suffix[i];
        j = j + 1;
        i = i + 1;
    }
    dst[j] = 0;
}

// /proc/<pid>/stat is "pid (comm) state ppid ..."; comm may contain spaces
// and parentheses, so the last ')' is the reliable end of the comm field.
fn stat_ppid(u8* s, u64 n) -> u64 {
    u64 i = n;
    while (i > 0) {
        i = i - 1;
        if (s[i] == 41) {
            break;
        }
    }
    i = i + 1;
    while (i < n && s[i] == 32) {
        i = i + 1;
    }
    while (i < n && s[i] != 32) {
        i = i + 1;
    }
    while (i < n && s[i] == 32) {
        i = i + 1;
    }
    u64 v = 0;
    while (i < n && s[i] >= 48 && s[i] <= 57) {
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    return(v);
}

fn is_shell_name(u8* s) -> u64 {
    if (strcmp(s, "fish") == 0 || strcmp(s, "elvish") == 0 || strcmp(s, "nu") == 0 || strcmp(s, "xonsh") == 0) {
        return(1);
    }
    u64 n = strlen(s);
    if (n >= 2 && s[n - 2] == 115 && s[n - 1] == 104) {
        return(1);
    }
    return(0);
}

// $SHELL is the login shell, which stays bash even when fasterfetch runs
// inside sfsh. Walk the parent chain first and fall back to $SHELL.
fn set_shell(u64 envp, u8* dst, u64 cap) {
    u8 name[64];
    u8 path[64];
    u8 st[512];
    u64 pid = sys_getppid();
    u64 depth = 0;
    while (depth < 8 && pid > 1) {
        proc_pid_path(path*adr, 64, pid, "/comm");
        name[0] = 0;
        read_trim_path(path*adr, name*adr, 64);
        if (is_shell_name(name*adr) == 1) {
            copy_trim(name*adr, strlen(name*adr), dst, cap);
            return;
        }
        proc_pid_path(path*adr, 64, pid, "/stat");
        u64 n = read_path(path*adr, st*adr, 500);
        if (n == 0) {
            break;
        }
        pid = stat_ppid(st*adr, n);
        depth = depth + 1;
    }
    u8* shell = env_or(envp, "SHELL", "unknown");
    basename(shell, dst, cap);
}

// Total task count from the fourth /proc/loadavg field (running/total).
fn set_procs(u8* procs, u64 pcap) {
    u8 tmp[256];
    u64 n = read_path("/proc/loadavg", tmp*adr, 200);
    procs[0] = 0;
    if (n == 0) {
        return;
    }
    u64 i = 0;
    u64 spaces = 0;
    while (i < n && spaces < 3) {
        if (tmp[i] == 32) {
            spaces = spaces + 1;
        }
        i = i + 1;
    }
    u8 pb[32];
    u64 k = 0;
    while (i < n && tmp[i] != 32 && k + 1 < 32) {
        pb[k] = tmp[i];
        k = k + 1;
        i = i + 1;
    }
    pb[k] = 0;
    u8* slash = strchr(pb*adr, 47);
    if (slash != null) {
        copy_trim(slash + 1, strlen(slash + 1), procs, pcap);
    }
}

fn set_cores(u8* dst, u64 cap) {
    u8 b[24];
    Out o;
    u64 count = 0;
    DirIter* d = ff_opendir("/sys/devices/system/cpu");
    if (d != null) {
        while (1) {
            u8* name = ff_readdir(d);
            if (name == null) {
                break;
            }
            if (name[0] == 99 && name[1] == 112 && name[2] == 117 && name[3] >= 48 && name[3] <= 57) {
                count = count + 1;
            }
        }
        ff_closedir(d);
    }
    o_init(o*adr, b*adr, 24);
    o_num(o*adr, count);
    copy_trim(b*adr, o.len, dst, cap);
}

fn set_battery(u8* dst, u64 cap) {
    u8 tmp[64];
    u8 st[64];
    u8 b[96];
    Out o;
    dst[0] = 0;
    read_trim_path("/sys/class/power_supply/BAT0/capacity", tmp*adr, 64);
    if (tmp[0] == 0) {
        return;
    }
    read_trim_path("/sys/class/power_supply/BAT0/status", st*adr, 64);
    o_init(o*adr, b*adr, 96);
    o_str(o*adr, tmp*adr);
    o_str(o*adr, "%");
    if (st[0] != 0) {
        o_str(o*adr, " (");
        o_str(o*adr, st*adr);
        o_str(o*adr, ")");
    }
    copy_trim(b*adr, o.len, dst, cap);
}

fn set_init(u8* dst, u64 cap) {
    // Prefer explicit init runtime markers, then the real init binary name.
    u8 probe[128];
    u8 name[64];
    if (path_exists("/run/systemd/system") == 1) {
        copy_trim("systemd", 7, dst, cap);
        return;
    }
    if (path_exists("/run/openrc") == 1) {
        copy_trim("openrc", 6, dst, cap);
        return;
    }
    if (path_exists("/run/runit") == 1) {
        copy_trim("runit", 5, dst, cap);
        return;
    }
    if (path_exists("/run/s6") == 1 || path_exists("/run/service") == 1) {
        copy_trim("s6", 2, dst, cap);
        return;
    }
    if (path_exists("/run/dinit") == 1) {
        copy_trim("dinit", 5, dst, cap);
        return;
    }
    // Fall back to /sbin/init link target, then /proc/1/comm.
    u64 n = sys_readlink("/sbin/init", probe, 127);
    if (syscall_error(n) == 0 && n > 0 && n < 128) {
        probe[n] = 0;
        basename(probe*adr, name*adr, 64);
        if (strlen(name*adr) > 0) {
            copy_trim(name*adr, strlen(name*adr), dst, cap);
            return;
        }
    }
    read_trim_path("/proc/1/comm", name*adr, 64);
    if (strlen(name*adr) > 0) {
        copy_trim(name*adr, strlen(name*adr), dst, cap);
        return;
    }
    copy_trim("unknown", 7, dst, cap);
}

fn set_theme(u64 envp, Theme* t) {
    t->reset = "";
    t->title = "";
    t->sep = "";
    t->label = "";
    t->art = "";

    if (has_env(envp, "NO_COLOR") == 1) {
        return;
    }

    u64 tty = ff_isatty(1);
    u64 force = has_env(envp, "FORCE_COLOR");
    if (tty == 0 && force == 0) {
        return;
    }

    u8* term = env_or(envp, "TERM", "");
    if (strcmp(term, "dumb") == 0) {
        return;
    }

    u8* colorterm = env_or(envp, "COLORTERM", "");
    u8* termprog = env_or(envp, "TERM_PROGRAM", "");
    u64 true_color = 0;
    if (strcmp(colorterm, "truecolor") == 0 || strcmp(colorterm, "24bit") == 0) {
        true_color = 1;
    }
    if (strcmp(termprog, "kitty") == 0 || strcmp(termprog, "WezTerm") == 0) {
        true_color = 1;
    }
    if (has_word(term, "kitty") == 1 || has_word(term, "wezterm") == 1) {
        true_color = 1;
    }

    if (true_color == 1) {
        t->reset = "\033[0m";
        t->title = "\033[1;38;2;166;227;161m";
        t->sep = "\033[38;2;108;112;134m";
        t->label = "\033[38;2;203;166;247m";
        t->art = "\033[38;2;137;180;250m";
        return;
    }

    if (has_word(term, "256") == 1) {
        t->reset = "\033[0m";
        t->title = "\033[1;38;5;114m";
        t->sep = "\033[38;5;245m";
        t->label = "\033[38;5;141m";
        t->art = "\033[38;5;75m";
        return;
    }

    t->reset = "\033[0m";
    t->title = "\033[1;32m";
    t->sep = "\033[1;30m";
    t->label = "\033[1;35m";
    t->art = "\033[1;34m";
}

fn info_line(Out* o, u8* color, u8* label, u8* value, u8* reset) {
    u64 n = strlen(label);
    o_str(o, color);
    o_str(o, label);
    if (n < 7) {
        o_spaces(o, 7 - n);
    }
    o_str(o, reset);
    o_char(o, 32);
    o_str(o, value);
}

fn set_uptime(u8* dst, u64 cap) {
    u8 tmp[256];
    u64 n = read_path("/proc/uptime", tmp*adr, 200);
    u64 secs = 0;
    u64 i = 0;
    while (i < n && tmp[i] >= 48 && tmp[i] <= 57) {
        secs = secs * 10 + (u64)(tmp[i] - 48);
        i = i + 1;
    }
    u8 b[64];
    Out o;
    o_init(o*adr, b*adr, 64);
    u64 days = secs / 86400;
    u64 hrs = (secs % 86400) / 3600;
    u64 mins = (secs % 3600) / 60;
    if (days > 0) {
        o_num(o*adr, days);
        o_str(o*adr, "d ");
        o_num(o*adr, hrs);
        o_str(o*adr, "h ");
        o_num(o*adr, mins);
        o_str(o*adr, "m");
    } else if (hrs > 0) {
        o_num(o*adr, hrs);
        o_str(o*adr, "h ");
        o_num(o*adr, mins);
        o_str(o*adr, "m");
    } else {
        o_num(o*adr, mins);
        o_str(o*adr, "m");
    }
    copy_trim(b*adr, o.len, dst, cap);
}

fn set_cpu(u8* dst, u64 cap) {
    u8 tmp[8192];
    u64 n = read_path("/proc/cpuinfo", tmp*adr, 8000);
    if (n == 0) {
        copy_trim("Generic CPU", 11, dst, cap);
        return;
    }
    tmp[n] = 0;
    text_after_key(tmp*adr, "model name", dst, cap);
    u64 len = strlen(dst);
    if (len == 0) {
        text_after_key(tmp*adr, "Hardware", dst, cap);
    }
    len = strlen(dst);
    if (len == 0) {
        text_after_key(tmp*adr, "cpu model", dst, cap);
    }
    len = strlen(dst);
    if (len == 0) {
        text_after_key(tmp*adr, "Model", dst, cap);
    }
    len = strlen(dst);
    if (len == 0) {
        copy_trim("Generic CPU", 11, dst, cap);
    }
}

fn set_os(u8* dst, u64 cap) {
    u8 tmp[4096];
    u64 n = read_path("/etc/os-release", tmp*adr, 4000);
    if (n == 0) {
        copy_trim("Linux", 5, dst, cap);
        return;
    }
    tmp[n] = 0;
    text_after_key(tmp*adr, "PRETTY_NAME=", dst, cap);
    u64 len = strlen(dst);
    if (len == 0) {
        text_after_key(tmp*adr, "ID=", dst, cap);
    }
    len = strlen(dst);
    if (len > 0 && (dst[0] == 34 || dst[0] == 39)) {
        u64 q = dst[0];
        u64 i = 0;
        u64 j = 0;
        i = 1;
        while (dst[i] != 0 && dst[i] != q) {
            dst[j] = dst[i];
            j = j + 1;
            i = i + 1;
        }
        dst[j] = 0;
    }
    len = strlen(dst);
    if (len == 0) {
        copy_trim("Linux", 5, dst, cap);
    }
}

fn set_host(u8* dst, u64 cap) {
    u8 vendor[256];
    u8 product[256];
    u8 board[256];
    u8 model[256];
    vendor[0] = 0;
    product[0] = 0;
    board[0] = 0;
    model[0] = 0;
    read_trim_path("/sys/class/dmi/id/sys_vendor", vendor*adr, 256);
    if (strlen(vendor*adr) == 0) {
        read_trim_path("/sys/devices/virtual/dmi/id/sys_vendor", vendor*adr, 256);
    }
    read_trim_path("/sys/class/dmi/id/product_name", product*adr, 256);
    if (strlen(product*adr) == 0) {
        read_trim_path("/sys/devices/virtual/dmi/id/product_name", product*adr, 256);
    }
    read_trim_path("/sys/class/dmi/id/board_name", board*adr, 256);
    if (strlen(board*adr) == 0) {
        read_trim_path("/sys/devices/virtual/dmi/id/board_name", board*adr, 256);
    }
    if (strlen(vendor*adr) > 0 && strlen(product*adr) > 0) {
        u64 i = 0;
        u64 j = 0;
        while (vendor[i] != 0 && j + 1 < cap) {
            dst[j] = vendor[i];
            j = j + 1;
            i = i + 1;
        }
        if (j + 1 < cap) {
            dst[j] = 32;
            j = j + 1;
        }
        i = 0;
        while (product[i] != 0 && j + 1 < cap) {
            dst[j] = product[i];
            j = j + 1;
            i = i + 1;
        }
        dst[j] = 0;
        return;
    }
    if (strlen(product*adr) > 0) {
        copy_trim(product*adr, strlen(product*adr), dst, cap);
        return;
    }
    if (strlen(board*adr) > 0) {
        copy_trim(board*adr, strlen(board*adr), dst, cap);
        return;
    }
    read_trim_path("/sys/firmware/devicetree/base/model", model*adr, 256);
    if (strlen(model*adr) > 0) {
        copy_trim(model*adr, strlen(model*adr), dst, cap);
        return;
    }
    copy_trim("Generic PC", 10, dst, cap);
}

fn set_memory(u8* mem, u64 cap, u8* swap, u64 scap) {
    u8 tmp[8192];
    u64 n = read_path("/proc/meminfo", tmp*adr, 8000);
    if (n == 0) {
        copy_trim("Unknown", 7, mem, cap);
        copy_trim("Unknown", 7, swap, scap);
        return;
    }
    tmp[n] = 0;
    u64 total = value_after(tmp*adr, "MemTotal:");
    u64 avail = value_after(tmp*adr, "MemAvailable:");
    u64 free = value_after(tmp*adr, "MemFree:");
    u64 buffers = value_after(tmp*adr, "Buffers:");
    u64 cached = value_after(tmp*adr, "Cached:");
    u64 stotal = value_after(tmp*adr, "SwapTotal:");
    u64 sfree = value_after(tmp*adr, "SwapFree:");
    if (avail == 0) {
        avail = free + buffers + cached;
    }
    u64 used = 0;
    u64 memused = value_after(tmp*adr, "MemUsed:");
    if (memused > 0) {
        used = memused;
    } else if (total > avail) {
        used = total - avail;
    }
    u64 sused = 0;
    if (stotal > sfree) {
        sused = stotal - sfree;
    }

    u8 b[128];
    Out o;
    o_init(o*adr, b*adr, 128);
    o_human(o*adr, used);
    o_str(o*adr, " / ");
    o_human(o*adr, total);
    o_str(o*adr, " (");
    o_percent(o*adr, used, total);
    o_str(o*adr, "%)");
    copy_trim(b*adr, o.len, mem, cap);

    o.len = 0;
    o_human(o*adr, sused);
    o_str(o*adr, " / ");
    o_human(o*adr, stotal);
    o_str(o*adr, " (");
    o_percent(o*adr, sused, stotal);
    o_str(o*adr, "%)");
    copy_trim(b*adr, o.len, swap, scap);
}

fn count_marker(u8* buf, u64 n, u8* marker) -> u64 {
    u64 count = 0;
    u64 i = 0;
    u64 m = strlen(marker);
    while (i + m < n + 1) {
        if (buf[i] == 0) {
            break;
        }
        u64 j = 0;
        u64 ok = 1;
        while (j < m) {
            if (buf[i + j] != marker[j]) {
                ok = 0;
                break;
            }
            j = j + 1;
        }
        if (ok == 1) {
            count = count + 1;
            i = i + m;
        } else {
            i = i + 1;
        }
    }
    return(count);
}

fn count_lines_prefixed(u8* buf, u64 n, u8 prefix) -> u64 {
    u64 count = 0;
    u64 at_start = 1;
    u64 i = 0;
    while (i < n) {
        u8 c = buf[i];
        if (at_start == 1 && c == prefix) {
            count = count + 1;
        }
        at_start = 0;
        if (c == 10) {
            at_start = 1;
        }
        i = i + 1;
    }
    return(count);
}

fn join_path(u8* a, u8* b, u8* dst, u64 cap) {
    u64 i = 0;
    u64 j = 0;
    while (a[i] != 0 && j + 1 < cap) {
        dst[j] = a[i];
        j = j + 1;
        i = i + 1;
    }
    if (j > 0 && dst[j - 1] != 47 && j + 1 < cap) {
        dst[j] = 47;
        j = j + 1;
    }
    i = 0;
    while (b[i] != 0 && j + 1 < cap) {
        dst[j] = b[i];
        j = j + 1;
        i = i + 1;
    }
    dst[j] = 0;
}

fn count_portage() -> u64 {
    u64 total = 0;
    DirIter* cats = ff_opendir("/var/db/pkg");
    if (cats == null) {
        return(0);
    }
    u8* name = ff_readdir(cats);
    while (name != null) {
        u8 path[512];
        join_path("/var/db/pkg", name, path*adr, 512);
        DirIter* pkgs = ff_opendir(path*adr);
        if (pkgs != null) {
            while (ff_readdir(pkgs) != null) {
                total = total + 1;
            }
            ff_closedir(pkgs);
        }
        name = ff_readdir(cats);
    }
    ff_closedir(cats);
    return(total);
}

fn pkg_add(Out* o, u64* parts, u64 count, u8* name) {
    if (count == 0) {
        return;
    }
    if (parts[0] > 0) {
        o_str(o, ", ");
    }
    o_num(o, count);
    o_str(o, " (");
    o_str(o, name);
    o_str(o, ")");
    parts[0] = parts[0] + 1;
}

fn count_pkgdb_plist(u8* dir_path) -> u64 {
    u64 c = 0;
    DirIter* d = ff_opendir(dir_path);
    if (d == null) {
        return(0);
    }
    while (1) {
        u8* name = ff_readdir(d);
        if (name == null) {
            break;
        }
        u64 len = strlen(name);
        if (len > 6 && strncmp(name, "pkgdb-", 6) == 0 && strcmp(name + (len - 6), ".plist") == 0) {
            u8 p[512];
            join_path(dir_path, name, p*adr, 512);
            c = count_plist_key(p*adr, "<key>pkgname</key>");
            break;
        }
    }
    ff_closedir(d);
    return(c);
}

fn set_packages(u64 envp, u8* dst, u64 cap) {
    u8 tmp[65536];
    u8 b[1024];
    Out o;
    o_init(o*adr, b*adr, 1024);
    u64 parts = 0;
    u64 c = 0;
    u64 n = 0;

    u64 portage_count = count_portage();
    pkg_add(o*adr, parts*adr, portage_count, "portage");

    n = read_path("/var/lib/dpkg/status", tmp*adr, 65536);    c = 0;
    if (n > 0) {
        c = count_marker(tmp*adr, n, "Status: install ok installed");
    }
    pkg_add(o*adr, parts*adr, c, "dpkg");

    n = read_path("/lib/apk/db/installed", tmp*adr, 65536);
    c = 0;
    if (n > 0) {
        c = count_lines_prefixed(tmp*adr, n, 80);
    }
    pkg_add(o*adr, parts*adr, c, "apk");

    c = count_dir_entries("/var/lib/pacman/local");
    if (c > 0 && path_exists("/var/lib/pacman/local/ALPM_DB_VERSION") == 1) {
        c = c - 1;
    }
    pkg_add(o*adr, parts*adr, c, "pacman");

    pkg_add(o*adr, parts*adr, count_pkgdb_plist("/var/db/xbps"), "xbps");

    c = count_dir_entries("/var/db/pkg");
    if (portage_count > 0) {
        c = 0;
    }
    pkg_add(o*adr, parts*adr, c, "pkg");

    c = count_suffix("/usr/lib/opkg/info", ".control");
    pkg_add(o*adr, parts*adr, c, "opkg");

    c = count_dir_entries("/run/current-system/sw/bin");
    pkg_add(o*adr, parts*adr, c, "nix");

    c = count_dir_entries("/var/lib/flatpak/app");
    u8* home = getenv(envp, "HOME");
    if (home != null) {
        u8 p[512];
        join_path(home, ".local/share/flatpak/app", p*adr, 512);
        c = c + count_dir_entries(p*adr);
    }
    pkg_add(o*adr, parts*adr, c, "flatpak");

    pkg_add(o*adr, parts*adr, count_suffix("/var/lib/snapd/snaps", ".snap"), "snap");

    c = count_dir_entries("/home/linuxbrew/.linuxbrew/Cellar");
    if (home != null) {
        u8 p[512];
        join_path(home, ".linuxbrew/Cellar", p*adr, 512);
        c = c + count_dir_entries(p*adr);
    }
    pkg_add(o*adr, parts*adr, c, "brew");

    pkg_add(o*adr, parts*adr, count_dir_entries("/var/db/kiss/installed"), "kiss");

    pkg_add(o*adr, parts*adr, count_dir_entries("/var/log/packages"), "pkgtool");

    pkg_add(o*adr, parts*adr, count_dir_entries("/var/lib/eopkg/package"), "eopkg");

    c = 0;
    if (path_exists("/var/lib/rpm") == 1 || path_exists("/usr/lib/sysimage/rpm") == 1) {
        c = run_count_lines("/usr/bin/rpm", "-qa", null);
        if (c == 0) {
            c = run_count_lines("/bin/rpm", "-qa", null);
        }
    }
    pkg_add(o*adr, parts*adr, c, "rpm");

    if (parts == 0) {
        copy_trim("Unknown", 7, dst, cap);
        return;
    }
    copy_trim(b*adr, o.len, dst, cap);
}

fn upper_in_place(u8* s) {
    u64 i = 0;
    while (s[i] != 0) {
        if (s[i] >= 97 && s[i] <= 122) {
            s[i] = s[i] - 32;
        }
        i = i + 1;
    }
}

fn strip_0x(u8* s) -> u8* {
    if (s[0] == 48 && (s[1] == 120 || s[1] == 88)) {
        return(s + 2);
    }
    return(s);
}

fn set_gpu(u8* dst, u64 cap) {
    DirIter* dir = ff_opendir("/sys/bus/pci/devices");
    if (dir != null) {
        u8* name = ff_readdir(dir);
        while (name != null) {
            u8 path[512];
            join_path("/sys/bus/pci/devices", name, path*adr, 512);
            u8 class_path[600];
            join_path(path*adr, "class", class_path*adr, 600);
            u8 cls[64];
            cls[0] = 0;
            read_trim_path(class_path*adr, cls*adr, 64);
            if (strncmp(cls*adr, "0x03", 4) == 0 || strncmp(cls*adr, "03", 2) == 0) {
                u8 vendor_path[600];
                u8 device_path[600];
                u8 vend[64];
                u8 dev[64];
                vend[0] = 0;
                dev[0] = 0;
                join_path(path*adr, "vendor", vendor_path*adr, 600);
                join_path(path*adr, "device", device_path*adr, 600);
                read_trim_path(vendor_path*adr, vend*adr, 64);
                read_trim_path(device_path*adr, dev*adr, 64);
                u8* v = strip_0x(vend*adr);
                u8* d = strip_0x(dev*adr);
                upper_in_place(v);
                upper_in_place(d);

                u8* vname = "Unknown GPU";
                if (strcmp(v, "1002") == 0) {
                    vname = "AMD Radeon";
                } else if (strcmp(v, "10DE") == 0) {
                    vname = "NVIDIA";
                } else if (strcmp(v, "8086") == 0) {
                    vname = "Intel";
                }

                if (strcmp(v, "1002") == 0 && strcmp(d, "67DF") == 0) {
                    copy_trim("AMD Radeon RX 570 Series", 24, dst, cap);
                } else if (strcmp(v, "1002") == 0 && strcmp(d, "731F") == 0) {
                    copy_trim("AMD Radeon RX 5700 Series", 25, dst, cap);
                } else if (strcmp(v, "1002") == 0 && strcmp(d, "743F") == 0) {
                    copy_trim("AMD Radeon RX 6400/6500 XT", 27, dst, cap);
                } else if (strcmp(v, "1002") == 0 && strcmp(d, "73BF") == 0) {
                    copy_trim("AMD Radeon RX 6800/6900 Series", 31, dst, cap);
                } else if (strcmp(v, "1002") == 0 && strcmp(d, "744C") == 0) {
                    copy_trim("AMD Radeon RX 7900 Series", 25, dst, cap);
                } else if (strcmp(v, "10DE") == 0 && strcmp(d, "2204") == 0) {
                    copy_trim("NVIDIA GeForce RTX 3090", 23, dst, cap);
                } else if (strcmp(v, "10DE") == 0 && strcmp(d, "2484") == 0) {
                    copy_trim("NVIDIA GeForce RTX 3070", 23, dst, cap);
                } else if (strcmp(v, "10DE") == 0 && strcmp(d, "2684") == 0) {
                    copy_trim("NVIDIA GeForce RTX 4090", 23, dst, cap);
                } else if (strcmp(v, "10DE") == 0 && strcmp(d, "2784") == 0) {
                    copy_trim("NVIDIA GeForce RTX 4080", 23, dst, cap);
                } else {
                    u8 b[128];
                    Out o;
                    o_init(o*adr, b*adr, 128);
                    o_str(o*adr, vname);
                    o_str(o*adr, " (0x");
                    o_str(o*adr, d);
                    o_char(o*adr, 41);
                    copy_trim(b*adr, o.len, dst, cap);
                }
                ff_closedir(dir);
                return;
            }
            name = ff_readdir(dir);
        }
        ff_closedir(dir);
    }
    copy_trim("Unknown GPU", 11, dst, cap);
}

fn base64_encode(u8* input, u64 len, u8* outbuf) -> u64 {
    u8* table = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    u64 i = 0;
    u64 o = 0;
    while (i + 3 <= len) {
        u64 b0 = (u64)input[i];
        u64 b1 = (u64)input[i + 1];
        u64 b2 = (u64)input[i + 2];
        outbuf[o] = table[b0 >> 2];
        outbuf[o + 1] = table[((b0 & 3) << 4) | (b1 >> 4)];
        outbuf[o + 2] = table[((b1 & 15) << 2) | (b2 >> 6)];
        outbuf[o + 3] = table[b2 & 63];
        o = o + 4;
        i = i + 3;
    }
    u64 rem = len - i;
    if (rem == 1) {
        u64 b0 = (u64)input[i];
        outbuf[o] = table[b0 >> 2];
        outbuf[o + 1] = table[(b0 & 3) << 4];
        outbuf[o + 2] = 61;
        outbuf[o + 3] = 61;
        o = o + 4;
    } else if (rem == 2) {
        u64 b0 = (u64)input[i];
        u64 b1 = (u64)input[i + 1];
        outbuf[o] = table[b0 >> 2];
        outbuf[o + 1] = table[((b0 & 3) << 4) | (b1 >> 4)];
        outbuf[o + 2] = table[(b1 & 15) << 2];
        outbuf[o + 3] = 61;
        o = o + 4;
    }
    return(o);
}

fn stdout_num(u64 n) {
    u8 b[32];
    utoa(n, b*adr);
    out_str(b*adr);
}

fn parse_num(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    u64 any = 0;
    if (s == null) {
        return(0);
    }
    while (s[i] != 0 && s[i] >= 48 && s[i] <= 57) {
        v = v * 10 + (u64)(s[i] - 48);
        any = 1;
        i = i + 1;
    }
    if (any == 0) {
        return(0);
    }
    return(v);
}

fn str_has_prefix(u8* s, u8* prefix) -> u64 {
    u64 i = 0;
    if (s == null) {
        return(0);
    }
    while (prefix[i] != 0) {
        if (s[i] != prefix[i]) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn arg_value(u64 argc, u64 argv, u8* prefix) -> u8* {
    u64 i = 1;
    u8* a = null;
    while (i < argc) {
        a = get_arg(argv, i);
        if (a != null && str_has_prefix(a, prefix) == 1) {
            return(a + strlen(prefix));
        }
        i = i + 1;
    }
    return(null);
}

fn has_arg(u64 argc, u64 argv, u8* name) -> u64 {
    u64 i = 1;
    u8* a = null;
    while (i < argc) {
        a = get_arg(argv, i);
        if (a != null && strcmp(a, name) == 0) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn visible_len_n(u8* s, u64 n) -> u64 {
    u64 len = 0;
    u64 i = 0;
    u8 c = 0;
    while (i < n) {
        c = s[i];
        if (c == 27 && i + 1 < n && s[i + 1] == 91) {
            i = i + 2;
            while (i < n) {
                c = s[i];
                i = i + 1;
                if (c >= 64 && c <= 126) {
                    break;
                }
            }
        } else {
            len = len + 1;
            i = i + 1;
        }
    }
    return(len);
}

fn info_max_width(Lines* info) -> u64 {
    u64 m = 0;
    u64 i = 0;
    u64 v = 0;
    while (i < info->count) {
        v = visible_len_n(info->data + info->offs[i], info->lens[i]);
        if (v > m) {
            m = v;
        }
        i = i + 1;
    }
    return(m);
}

struct TermGeom {
    u64 cols version 1;
    u64 rows version 1;
    u64 xpix version 1;
    u64 ypix version 1;
}

struct ImgOpts {
    u64 exact_cols version 1;
    u64 exact_rows version 1;
    u64 box_cols version 1;
    u64 box_rows version 1;
}

fn term_geometry(TermGeom* g) {
    u8 ws[8];
    u64 fd = 1;
    u64 r = 0;
    u64 ok = 0;
    g->cols = 0;
    g->rows = 0;
    g->xpix = 0;
    g->ypix = 0;
    while (fd <= 2 && ok == 0) {
        r = sys_ioctl(fd, 21523, ws*adr);
        if (syscall_error(r) == 0) {
            g->rows = (u64)ws[0] | ((u64)ws[1] << 8);
            g->cols = (u64)ws[2] | ((u64)ws[3] << 8);
            g->xpix = (u64)ws[4] | ((u64)ws[5] << 8);
            g->ypix = (u64)ws[6] | ((u64)ws[7] << 8);
            if (g->cols > 0) {
                ok = 1;
            }
        }
        fd = fd + 1;
    }
}

fn config_path(u64 envp, u8* dst, u64 cap) -> u64 {
    u8* xdg = getenv(envp, "XDG_CONFIG_HOME");
    u8* home = getenv(envp, "HOME");
    u8 base[512];
    if (xdg != null && xdg[0] != 0) {
        join_path(xdg, "fasterfetch", base*adr, 512);
    } else if (home != null && home[0] != 0) {
        join_path(home, ".config/fasterfetch", base*adr, 512);
    } else {
        return(0);
    }
    join_path(base*adr, "config", dst, cap);
    return(1);
}

fn config_value(u64 envp, u8* key, u8* dst, u64 cap) -> u64 {
    u8 path[600];
    u8 buf[4096];
    u64 n = 0;
    u64 i = 0;
    u64 klen = strlen(key);
    u64 j = 0;
    u64 s = 0;
    u64 e = 0;
    u64 v = 0;
    u64 w = 0;
    dst[0] = 0;
    if (config_path(envp, path*adr, 600) == 0) {
        return(0);
    }
    n = read_path(path*adr, buf*adr, 4096);
    if (n == 0) {
        return(0);
    }
    while (i < n) {
        s = i;
        while (s < n && (buf[s] == 32 || buf[s] == 9)) {
            s = s + 1;
        }
        e = s;
        while (e < n && buf[e] != 10 && buf[e] != 13) {
            e = e + 1;
        }
        if (s < e && buf[s] != 35 && e - s >= klen) {
            j = 0;
            while (j < klen && buf[s + j] == key[j]) {
                j = j + 1;
            }
            if (j == klen) {
                v = s + klen;
                while (v < e && (buf[v] == 32 || buf[v] == 9)) {
                    v = v + 1;
                }
                if (v < e && buf[v] == 61) {
                    v = v + 1;
                    while (v < e && (buf[v] == 32 || buf[v] == 9)) {
                        v = v + 1;
                    }
                    w = 0;
                    while (v < e && w + 1 < cap) {
                        dst[w] = buf[v];
                        w = w + 1;
                        v = v + 1;
                    }
                    while (w > 0 && dst[w - 1] == 32) {
                        w = w - 1;
                    }
                    dst[w] = 0;
                    if (w > 0) {
                        return(1);
                    }
                    return(0);
                }
            }
        }
        i = e + 1;
    }
    return(0);
}

fn opt_num(u64 argc, u64 argv, u64 envp, u8* cli_prefix, u8* envname, u8* cfgkey) -> u64 {
    u8* v = null;
    u8 buf[64];
    u64 num = 0;
    if (cli_prefix != null) {
        v = arg_value(argc, argv, cli_prefix);
        if (v != null) {
            num = parse_num(v);
            if (num > 0) {
                return(num);
            }
        }
    }
    v = getenv(envp, envname);
    if (v != null) {
        num = parse_num(v);
        if (num > 0) {
            return(num);
        }
    }
    if (config_value(envp, cfgkey, buf*adr, 64) == 1) {
        num = parse_num(buf*adr);
        if (num > 0) {
            return(num);
        }
    }
    return(0);
}

fn load_image_opts(u64 argc, u64 argv, u64 envp, ImgOpts* o) {
    u8* box = null;
    u64 bc = 0;
    u64 bi = 0;
    o->exact_cols = opt_num(argc, argv, envp, "--image-cols=", "FASTERFETCH_IMAGE_COLS", "image_cols");
    o->exact_rows = opt_num(argc, argv, envp, "--image-rows=", "FASTERFETCH_IMAGE_ROWS", "image_rows");
    o->box_cols = opt_num(argc, argv, envp, "--image-max-cols=", "FASTERFETCH_IMAGE_MAX_COLS", "image_max_cols");
    o->box_rows = opt_num(argc, argv, envp, "--image-max-rows=", "FASTERFETCH_IMAGE_MAX_ROWS", "image_max_rows");
    box = arg_value(argc, argv, "--image-box=");
    if (box != null && o->box_cols == 0 && o->box_rows == 0) {
        bc = parse_num(box);
        bi = 0;
        while (box[bi] != 0 && box[bi] >= 48 && box[bi] <= 57) {
            bi = bi + 1;
        }
        if (box[bi] == 120 || box[bi] == 88) {
            o->box_cols = bc;
            o->box_rows = parse_num(box + bi + 1);
        }
    }
}

fn png_dims(u8* data, u64 n, u64* w*o, u64* h*o) -> u64 {
    u64 pw = 0;
    u64 ph = 0;
    if (n < 24) {
        return(0);
    }
    if (data[0] != 137 || data[1] != 80 || data[2] != 78 || data[3] != 71) {
        return(0);
    }
    if (data[4] != 13 || data[5] != 10 || data[6] != 26 || data[7] != 10) {
        return(0);
    }
    if (data[12] != 73 || data[13] != 72 || data[14] != 68 || data[15] != 82) {
        return(0);
    }
    pw = ((u64)data[16] << 24) | ((u64)data[17] << 16) | ((u64)data[18] << 8) | (u64)data[19];
    ph = ((u64)data[20] << 24) | ((u64)data[21] << 16) | ((u64)data[22] << 8) | (u64)data[23];
    if (pw == 0 || ph == 0) {
        return(0);
    }
    w = pw;
    h = ph;
    return(1);
}

fn jpeg_dims(u8* data, u64 n, u64* w*o, u64* h*o) -> u64 {
    u64 i = 2;
    u64 seg = 0;
    u64 marker = 0;
    u64 pw = 0;
    u64 ph = 0;
    if (n < 12 || data[0] != 255 || data[1] != 216) {
        return(0);
    }
    while (i + 3 < n) {
        while (i < n && data[i] != 255) {
            i = i + 1;
        }
        while (i < n && data[i] == 255) {
            i = i + 1;
        }
        if (i >= n) {
            break;
        }
        marker = (u64)data[i];
        if (marker >= 208 && marker <= 215) {
            i = i + 1;
            continue;
        }
        if (marker == 216 || marker == 217 || marker == 1) {
            i = i + 1;
            continue;
        }
        if (i + 2 >= n) {
            break;
        }
        seg = ((u64)data[i + 1] << 8) | (u64)data[i + 2];
        if (seg < 2) {
            break;
        }
        if (marker == 192 || marker == 193 || marker == 194 || marker == 195 || marker == 197 || marker == 198 || marker == 199 || marker == 201 || marker == 202 || marker == 203 || marker == 205 || marker == 206 || marker == 207) {
            if (i + 7 >= n) {
                break;
            }
            ph = ((u64)data[i + 4] << 8) | (u64)data[i + 5];
            pw = ((u64)data[i + 6] << 8) | (u64)data[i + 7];
            if (pw > 0 && ph > 0) {
                w = pw;
                h = ph;
                return(1);
            }
            return(0);
        }
        i = i + 1 + seg;
    }
    return(0);
}

fn gif_dims(u8* data, u64 n, u64* w*o, u64* h*o) -> u64 {
    u64 pw = 0;
    u64 ph = 0;
    if (n < 10) {
        return(0);
    }
    if (data[0] != 71 || data[1] != 73 || data[2] != 70 || data[3] != 56) {
        return(0);
    }
    if (data[4] != 55 && data[4] != 57) {
        return(0);
    }
    if (data[5] != 97) {
        return(0);
    }
    pw = (u64)data[6] | ((u64)data[7] << 8);
    ph = (u64)data[8] | ((u64)data[9] << 8);
    if (pw == 0 || ph == 0) {
        return(0);
    }
    w = pw;
    h = ph;
    return(1);
}

// kind: 1 = PNG, 2 = JPEG, 3 = GIF
fn image_dims(u8* data, u64 n, u64* w*o, u64* h*o, u64* kind*o) -> u64 {
    u64 lw = 0;
    u64 lh = 0;
    if (png_dims(data, n, lw*adr, lh*adr) == 1) {
        w = lw;
        h = lh;
        kind = 1;
        return(1);
    }
    if (jpeg_dims(data, n, lw*adr, lh*adr) == 1) {
        w = lw;
        h = lh;
        kind = 2;
        return(1);
    }
    if (gif_dims(data, n, lw*adr, lh*adr) == 1) {
        w = lw;
        h = lh;
        kind = 3;
        return(1);
    }
    return(0);
}

fn rows_for_cols(u64 w, u64 h, TermGeom* g, u64 c) -> u64 {
    u64 num = 0;
    u64 den = 0;
    u64 r = 0;
    if (g->xpix > 0 && g->ypix > 0 && g->cols > 0 && g->rows > 0) {
        num = c * h * g->xpix * g->rows;
        den = w * g->ypix * g->cols;
        r = (num + den / 2) / den;
    } else {
        r = (c * h + w) / (2 * w);
    }
    if (r == 0) {
        r = 1;
    }
    return(r);
}

fn cols_for_rows(u64 w, u64 h, TermGeom* g, u64 r) -> u64 {
    u64 num = 0;
    u64 den = 0;
    u64 c = 0;
    if (g->xpix > 0 && g->ypix > 0 && g->cols > 0 && g->rows > 0) {
        num = r * w * g->ypix * g->cols;
        den = h * g->xpix * g->rows;
        c = (num + den / 2) / den;
    } else {
        c = (2 * r * w + h / 2) / h;
    }
    if (c == 0) {
        c = 1;
    }
    return(c);
}

// Fit image into a box without distorting it. The box defaults come from
// the real terminal geometry (TIOCGWINSZ cols/rows + pixel size): width
// is whatever is left next to the info block (clamped 12..48), height is
// the info line count. Exact cols/rows from config/env/CLI win verbatim.
fn fit_image(u64 w, u64 h, TermGeom* g, u64 info_w, u64 info_rows, ImgOpts* o, u64* cols*o, u64* rows*o) {
    u64 box_c = 0;
    u64 box_r = 0;
    u64 c = 0;
    u64 r = 0;
    if (o->exact_cols > 0 && o->exact_rows > 0) {
        cols = o->exact_cols;
        rows = o->exact_rows;
        return;
    }
    if (o->box_cols > 0) {
        box_c = o->box_cols;
    } else if (g->cols > 0) {
        if (g->cols > info_w + 3) {
            box_c = g->cols - info_w - 3;
        }
        if (box_c < 12) {
            box_c = 12;
        }
        if (box_c > 48) {
            box_c = 48;
        }
        if (box_c > g->cols) {
            box_c = g->cols;
        }
    } else {
        box_c = 28;
    }
    if (o->box_rows > 0) {
        box_r = o->box_rows;
    } else if (info_rows >= 8) {
        box_r = info_rows;
    } else {
        box_r = 14;
    }
    if (g->rows >= 8 && box_r > g->rows) {
        box_r = g->rows;
    }
    if (o->exact_cols > 0) {
        c = o->exact_cols;
        r = rows_for_cols(w, h, g, c);
    } else if (o->exact_rows > 0) {
        r = o->exact_rows;
        c = cols_for_rows(w, h, g, r);
    } else {
        c = box_c;
        r = rows_for_cols(w, h, g, c);
        if (r > box_r) {
            r = box_r;
            c = cols_for_rows(w, h, g, r);
            if (c > box_c) {
                c = box_c;
            }
        }
    }
    if (c == 0) {
        c = 1;
    }
    if (r == 0) {
        r = 1;
    }
    cols = c;
    rows = r;
}

fn write_kitty(u8* data, u64 len, u64 cols, u64 rows, u64 fmt) {
    u64 r = rows;
    u64 total = (len + 3071) / 3072;
    u64 pos = 0;
    u64 idx = 0;
    u64 n = 0;
    u64 enc = 0;
    u8 b64[4096];
    while (r > 0) {
        out_str("\n");
        r = r - 1;
    }
    out_str("\033[");
    stdout_num(rows);
    out_str("A");
    while (pos < len) {
        n = len - pos;
        if (n > 3072) {
            n = 3072;
        }
        enc = base64_encode(data + pos, n, b64*adr);
        if (idx == 0) {
            out_str("\033_Ga=T");
            if (fmt > 0) {
                out_str(",f=");
                stdout_num(fmt);
            }
            out_str(",t=d,c=");
            stdout_num(cols);
            out_str(",r=");
            stdout_num(rows);
            if (total > 1) {
                out_str(",m=1");
            }
        } else {
            out_str("\033_Gm=");
            if (idx + 1 == total) {
                stdout_num(0);
            } else {
                stdout_num(1);
            }
        }
        out_str(";");
        out_write(b64*adr, enc);
        out_str("\033\\");
        pos = pos + n;
        idx = idx + 1;
    }
    out_str("\033[");
    stdout_num(rows);
    out_str("A");
}

fn supports_kitty(u64 envp) -> u64 {
    u8* term = null;
    u8* termprog = null;
    u8* emulator = null;
    if (ff_isatty(1) == 0) {
        return(0);
    }
    if (has_env(envp, "KITTY_WINDOW_ID") == 1) {
        return(1);
    }
    term = env_or(envp, "TERM", "");
    termprog = env_or(envp, "TERM_PROGRAM", "");
    emulator = env_or(envp, "TERMINAL_EMULATOR", "");
    if (has_word(term, "kitty") == 1 || has_word(term, "wezterm") == 1 || has_word(term, "foot") == 1) {
        return(1);
    }
    if (strcmp(termprog, "kitty") == 0 || strcmp(termprog, "WezTerm") == 0) {
        return(1);
    }
    if (strcmp(emulator, "WezTerm") == 0) {
        return(1);
    }
    return(0);
}

// Terminals that decode JPEG/GIF themselves (real kitty/wezterm/foot).
// ewil only has a PNG decoder, so non-PNG images fall back to ASCII there
// instead of emitting undecodable payloads.
fn supports_raster(u64 envp) -> u64 {
    u8* term = null;
    u8* termprog = null;
    u8* emulator = null;
    if (has_env(envp, "KITTY_WINDOW_ID") == 1) {
        return(1);
    }
    term = env_or(envp, "TERM", "");
    termprog = env_or(envp, "TERM_PROGRAM", "");
    emulator = env_or(envp, "TERMINAL_EMULATOR", "");
    // Note: TERM=xterm-kitty alone is not enough - ewil also sets that
    // but only decodes PNG. Real kitty sets KITTY_WINDOW_ID/TERM_PROGRAM.
    if (has_word(term, "wezterm") == 1 || has_word(term, "foot") == 1) {
        return(1);
    }
    if (strcmp(termprog, "kitty") == 0 || strcmp(termprog, "WezTerm") == 0) {
        return(1);
    }
    if (strcmp(emulator, "WezTerm") == 0) {
        return(1);
    }
    return(0);
}

fn find_image_path(u64 argc, u64 argv, u64 envp, u8* dst, u64 cap, u64* explicit*o) {
    u8* v = null;
    u8* a = null;
    u8* home = null;
    u8 base[512];
    u8 full[600];
    u64 i = 1;
    u64 k = 0;
    u8* names[4];
    u8 nb0[16];
    u8 nb1[16];
    u8 nb2[16];
    u8 nb3[16];
    u8 cfgimg[600];
    u8* n0 = null;
    u8* n1 = null;
    u8* n2 = null;
    u8* n3 = null;
    explicit = 0;
    v = arg_value(argc, argv, "--image=");
    if (v != null && v[0] != 0) {
        copy_trim(v, strlen(v), dst, cap);
        explicit = 1;
        return(1);
    }
    while (i < argc) {
        a = get_arg(argv, i);
        if (a != null && a[0] != 45 && path_exists(a) == 1) {
            copy_trim(a, strlen(a), dst, cap);
            explicit = 1;
            return(1);
        }
        i = i + 1;
    }
    v = getenv(envp, "FASTERFETCH_IMAGE");
    if (v != null && v[0] != 0) {
        copy_trim(v, strlen(v), dst, cap);
        explicit = 1;
        return(1);
    }
    if (config_value(envp, "image", cfgimg*adr, 600) == 1) {
        copy_trim(cfgimg*adr, strlen(cfgimg*adr), dst, cap);
        explicit = 1;
        return(1);
    }
    home = getenv(envp, "HOME");
    if (home == null || home[0] == 0) {
        return(0);
    }
    if (config_path(envp, base*adr, 512) == 0) {
        join_path(home, ".config/fasterfetch", base*adr, 512);
    } else {
        // config_path ends in /config; strip it to get the directory
        u64 bl = strlen(base*adr);
        if (bl > 7) {
            base[bl - 7] = 0;
        }
    }
    n0 = "logo.png";
    k = 0;
    while (n0[k] != 0) { nb0[k] = n0[k]; k = k + 1; }
    nb0[k] = 0;
    n1 = "logo.jpg";
    k = 0;
    while (n1[k] != 0) { nb1[k] = n1[k]; k = k + 1; }
    nb1[k] = 0;
    n2 = "logo.jpeg";
    k = 0;
    while (n2[k] != 0) { nb2[k] = n2[k]; k = k + 1; }
    nb2[k] = 0;
    n3 = "logo.gif";
    k = 0;
    while (n3[k] != 0) { nb3[k] = n3[k]; k = k + 1; }
    nb3[k] = 0;
    names[0] = nb0*adr;
    names[1] = nb1*adr;
    names[2] = nb2*adr;
    names[3] = nb3*adr;
    i = 0;
    while (i < 4) {
        join_path(base*adr, names[i], full*adr, 600);
        if (path_exists(full*adr) == 1) {
            copy_trim(full*adr, strlen(full*adr), dst, cap);
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn try_image(u64 argc, u64 argv, u64 envp, Lines* info) -> u64 {
    u64 force_ascii = 0;
    u64 force_image = 0;
    u8 path[600];
    u64 explicit = 0;
    ImgOpts opts;
    TermGeom geom;
    u8* data = null;
    u64 n = 0;
    u64 w = 0;
    u64 h = 0;
    u64 kind = 0;
    u64 cols = 0;
    u64 rows = 0;
    u64 fmt = 0;
    u64 i = 0;
    u64 pad = 0;
    force_ascii = has_env(envp, "FASTERFETCH_FORCE_ASCII");
    force_image = has_env(envp, "FASTERFETCH_FORCE_IMAGE");
    if (force_ascii == 1 || has_env(envp, "FASTERFETCH_NO_IMAGE") == 1) {
        return(0);
    }
    if (has_arg(argc, argv, "--no-image") == 1 || has_arg(argc, argv, "--ascii") == 1) {
        return(0);
    }
    if (force_image == 0 && supports_kitty(envp) == 0) {
        return(0);
    }
    path[0] = 0;
    if (find_image_path(argc, argv, envp, path*adr, 600, explicit*adr) == 0) {
        return(0);
    }
    load_image_opts(argc, argv, envp, opts*adr);
    term_geometry(geom*adr);
    data = mloc(0, 16777216);
    if (data == null) {
        return(0);
    }
    n = read_path(path*adr, data, 16777216);
    if (n == 0) {
        mfree_map(data);
        return(0);
    }
    if (image_dims(data, n, w*adr, h*adr, kind*adr) == 0) {
        mfree_map(data);
        return(0);
    }
    if (kind != 1 && supports_raster(envp) == 0) {
        mfree_map(data);
        return(0);
    }
    if (kind == 1 || kind == 2 || kind == 3) {
        // kitty protocol: f=100 means the payload is a sniffed image
        // format (PNG/JPEG/GIF); f=32 would mean raw RGBA pixels.
        fmt = 100;
    }
    fit_image(w, h, geom*adr, info_max_width(info), info->count, opts*adr, cols*adr, rows*adr);
    write_kitty(data, n, cols, rows, fmt);
    mfree_map(data);
    i = 0;
    while (i < info->count) {
        out_str("\033[");
        stdout_num(cols + 3);
        out_str("G");
        out_write(info->data + info->offs[i], info->lens[i]);
        out_str("\n");
        i = i + 1;
    }
    if (rows > info->count) {
        pad = rows - info->count;
        while (pad > 0) {
            out_str("\n");
            pad = pad - 1;
        }
    }
    out_str("\n");
    out_flush();
    return(1);
}

// 0 = auto (side by side when it fits, stacked when it does not),
// 1 = always stacked, 2 = always side by side.
fn layout_mode(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* v = null;
    u8 buf[64];
    v = arg_value(argc, argv, "--layout=");
    if (v == null) {
        v = getenv(envp, "FASTERFETCH_LAYOUT");
    }
    if (v == null && config_value(envp, "layout", buf*adr, 64) == 1) {
        v = buf*adr;
    }
    if (v != null) {
        if (strcmp(v, "stack") == 0 || strcmp(v, "stacked") == 0 || strcmp(v, "below") == 0) {
            return(1);
        }
        if (strcmp(v, "side") == 0 || strcmp(v, "beside") == 0) {
            return(2);
        }
    }
    return(0);
}


fn pal16_comp(u64 idx, u64 chan) -> i64 {
    i64 pr[16];
    i64 pg[16];
    i64 pb[16];
    pr[0] = 0; pg[0] = 0; pb[0] = 0;
    pr[1] = 205; pg[1] = 0; pb[1] = 0;
    pr[2] = 0; pg[2] = 205; pb[2] = 0;
    pr[3] = 205; pg[3] = 205; pb[3] = 0;
    pr[4] = 0; pg[4] = 0; pb[4] = 238;
    pr[5] = 205; pg[5] = 0; pb[5] = 205;
    pr[6] = 0; pg[6] = 205; pb[6] = 205;
    pr[7] = 229; pg[7] = 229; pb[7] = 229;
    pr[8] = 127; pg[8] = 127; pb[8] = 127;
    pr[9] = 255; pg[9] = 0; pb[9] = 0;
    pr[10] = 0; pg[10] = 255; pb[10] = 0;
    pr[11] = 255; pg[11] = 255; pb[11] = 0;
    pr[12] = 92; pg[12] = 92; pb[12] = 255;
    pr[13] = 255; pg[13] = 0; pb[13] = 255;
    pr[14] = 0; pg[14] = 255; pb[14] = 255;
    pr[15] = 255; pg[15] = 255; pb[15] = 255;
    idx = idx & 15;
    if (chan == 0) {
        return(pr[idx]);
    }
    if (chan == 1) {
        return(pg[idx]);
    }
    return(pb[idx]);
}

fn nearest16(i64 r, i64 g, i64 b) -> u64 {
    i64 best = 0;
    i64 bd = 0;
    i64 have = 0;
    i64 i = 0;
    i64 mx = r;
    i64 mn = r;
    if (g > mx) {
        mx = g;
    }
    if (b > mx) {
        mx = b;
    }
    if (g < mn) {
        mn = g;
    }
    if (b < mn) {
        mn = b;
    }
    while (i < 16) {
        // Saturated pixels keep their hue: only match chromatic palette
        // entries, otherwise purples collapse to white/gray on 16-color
        // terminals (the Linux console).
        if (mx - mn > 48 && (i == 0 || i == 7 || i == 8 || i == 15)) {
            i = i + 1;
            continue;
        }
        i64 dr = r - pal16_comp((u64)i, 0);
        i64 dg = g - pal16_comp((u64)i, 1);
        i64 db = b - pal16_comp((u64)i, 2);
        i64 d = dr * dr + dg * dg + db * db;
        if (have == 0 || d < bd) {
            bd = d;
            best = i;
            have = 1;
        }
        i = i + 1;
    }
    return((u64)best);
}

fn cube_lvl(i64 v) -> i64 {
    if (v < 48) {
        return(0);
    }
    if (v < 115) {
        return(1);
    }
    if (v < 155) {
        return(2);
    }
    if (v < 195) {
        return(3);
    }
    if (v < 235) {
        return(4);
    }
    return(5);
}

fn nearest256(i64 r, i64 g, i64 b) -> u64 {
    i64 lv[6];
    i64 qr = 0;
    i64 qg = 0;
    i64 qb = 0;
    i64 cr = 0;
    i64 cg = 0;
    i64 cb = 0;
    i64 dc = 0;
    i64 avg = 0;
    i64 gi = 0;
    i64 gv = 0;
    i64 dg = 0;
    lv[0] = 0; lv[1] = 95; lv[2] = 135; lv[3] = 175; lv[4] = 215; lv[5] = 255;
    qr = cube_lvl(r);
    qg = cube_lvl(g);
    qb = cube_lvl(b);
    cr = lv[qr];
    cg = lv[qg];
    cb = lv[qb];
    dc = (r - cr) * (r - cr) + (g - cg) * (g - cg) + (b - cb) * (b - cb);
    avg = (r + g + b) / 3;
    gi = (avg - 3) / 10;
    if (gi < 0) {
        gi = 0;
    }
    if (gi > 23) {
        gi = 23;
    }
    gv = 8 + 10 * gi;
    dg = (r - gv) * (r - gv) + (g - gv) * (g - gv) + (b - gv) * (b - gv);
    if (dg < dc) {
        return((u64)(232 + gi));
    }
    return((u64)(16 + 36 * qr + 6 * qg + qb));
}

fn rgb_of_256(u64 n, i64* rout*o, i64* gout*o, i64* bout*o) {
    i64 lv[6];
    lv[0] = 0; lv[1] = 95; lv[2] = 135; lv[3] = 175; lv[4] = 215; lv[5] = 255;
    if (n < 16) {
        rout = pal16_comp(n, 0);
        gout = pal16_comp(n, 1);
        bout = pal16_comp(n, 2);
        return;
    }
    if (n < 232) {
        u64 m = n - 16;
        rout = lv[(m / 36) % 6];
        gout = lv[(m / 6) % 6];
        bout = lv[m % 6];
        return;
    }
    if (1) {
        i64 v = (i64)(8 + 10 * (n - 232));
        rout = v;
        gout = v;
        bout = v;
    }
}

fn basic_code(u64 idx16, u64 is_bg) -> u64 {
    if (is_bg == 1) {
        if (idx16 < 8) {
            return(40 + idx16);
        }
        return(100 + idx16 - 8);
    }
    if (idx16 < 8) {
        return(30 + idx16);
    }
    return(90 + idx16 - 8);
}

fn emit_sgr_conv(Out* o, u64* pv, u64 np, u64 mode) {
    u64 i = 0;
    u64 first = 1;
    u64 v = 0;
    o_str(o, "\033[");
    while (i < np) {
        v = pv[i];
        if ((v == 38 || v == 48) && i + 4 < np && pv[i + 1] == 2) {
            i64 r = (i64)pv[i + 2];
            i64 g = (i64)pv[i + 3];
            i64 b = (i64)pv[i + 4];
            if (first == 0) {
                o_char(o, 59);
            }
            first = 0;
            if (mode == 1) {
                o_num(o, v);
                o_char(o, 59);
                o_char(o, 53);
                o_char(o, 59);
                o_num(o, nearest256(r, g, b));
            } else {
                o_num(o, basic_code(nearest16(r, g, b), v == 48));
            }
            i = i + 5;
            continue;
        }
        if ((v == 38 || v == 48) && i + 2 < np && pv[i + 1] == 5) {
            if (first == 0) {
                o_char(o, 59);
            }
            first = 0;
            if (mode == 1) {
                o_num(o, v);
                o_char(o, 59);
                o_char(o, 53);
                o_char(o, 59);
                o_num(o, pv[i + 2]);
            } else {
                i64 r = 0;
                i64 g = 0;
                i64 b = 0;
                rgb_of_256(pv[i + 2], r*adr, g*adr, b*adr);
                o_num(o, basic_code(nearest16(r, g, b), v == 48));
            }
            i = i + 3;
            continue;
        }
        if (first == 0) {
            o_char(o, 59);
        }
        first = 0;
        o_num(o, v);
        i = i + 1;
    }
    o_char(o, 109);
}

fn emit_art_conv(Out* o, u8* s, u64 len, u64 mode) {
    u64 i = 0;
    u64 pv[16];
    u64 j = 0;
    u64 np = 0;
    u64 cur = 0;
    u64 has = 0;
    u8 fin = 0;
    u8 c = 0;
    while (i < len) {
        if (s[i] == 27 && i + 1 < len && s[i + 1] == 91) {
            j = i + 2;
            np = 0;
            cur = 0;
            has = 0;
            fin = 0;
            while (j < len) {
                c = s[j];
                if (c >= 48 && c <= 57) {
                    cur = cur * 10 + (u64)(c - 48);
                    has = 1;
                } else if (c == 59) {
                    if (np < 16) {
                        pv[np] = cur;
                        np = np + 1;
                    }
                    cur = 0;
                    has = 0;
                } else {
                    fin = c;
                    break;
                }
                j = j + 1;
            }
            if (j >= len) {
                o_mem(o, s + i, len - i);
                break;
            }
            if (np < 16) {
                pv[np] = cur;
                np = np + 1;
            }
            if (fin == 109) {
                emit_sgr_conv(o, pv*adr, np, mode);
            } else {
                o_mem(o, s + i, j - i + 1);
            }
            i = j + 1;
        } else {
            o_char(o, s[i]);
            i = i + 1;
        }
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    Theme theme;
    set_theme(envp, theme*adr);
    u8 ws_buf[8];
    u64 cols = 80;
    if (ff_isatty(1) == 1) {
        u64 ws_rc = sys_ioctl(1, 21523, ws_buf*adr);
        if (syscall_error(ws_rc) == 0) {
            cols = (u64)ws_buf[2] | ((u64)ws_buf[3] << 8);
            if (cols == 0) {
                cols = 80;
            }
        }
    }
    u8* reset = theme.reset;
    u8* title_color = theme.title;
    u8* sep_color = theme.sep;
    u8* label_color = theme.label;
    u8* art_color = theme.art;

    u8 user_buf[256];
    u8 host_buf[256];
    u8 kernel_buf[256];
    u8 os_buf[256];
    u8 hostmodel_buf[256];
    u8 cpu_buf[256];
    u8 uptime_buf[64];
    u8 shell_buf[256];
    u8 wm_buf[256];
    u8 mem_buf[128];
    u8 swap_buf[128];
    u8 pkg_buf[256];
    u8 gpu_buf[256];
    u8 procs_buf[32];
    u8 cores_buf[32];
    u8 bat_buf[96];
    u8 init_buf[64];
    u8 term_buf[64];
    u8 os_id_buf[64];
    u8 os_like_buf[128];
    u8 art_color_buf[32];
    user_buf[0] = 0;
    host_buf[0] = 0;
    kernel_buf[0] = 0;
    os_buf[0] = 0;
    hostmodel_buf[0] = 0;
    cpu_buf[0] = 0;
    uptime_buf[0] = 0;
    shell_buf[0] = 0;
    wm_buf[0] = 0;
    mem_buf[0] = 0;
    swap_buf[0] = 0;
    pkg_buf[0] = 0;
    gpu_buf[0] = 0;
    procs_buf[0] = 0;
    cores_buf[0] = 0;
    bat_buf[0] = 0;
    init_buf[0] = 0;
    term_buf[0] = 0;
    os_id_buf[0] = 0;
    os_like_buf[0] = 0;
    art_color_buf[0] = 0;

    u8* user = env_or(envp, "USER", "user");
    copy_trim(user, strlen(user), user_buf*adr, 256);
    read_trim_path("/proc/sys/kernel/hostname", host_buf*adr, 256);
    read_trim_path("/proc/sys/kernel/osrelease", kernel_buf*adr, 256);
    set_os(os_buf*adr, 256);
    set_host(hostmodel_buf*adr, 256);
    set_uptime(uptime_buf*adr, 64);
    set_cpu(cpu_buf*adr, 256);
    set_memory(mem_buf*adr, 128, swap_buf*adr, 128);
    set_packages(envp, pkg_buf*adr, 256);
    set_gpu(gpu_buf*adr, 256);
    set_procs(procs_buf*adr, 32);
    set_cores(cores_buf*adr, 32);
    set_battery(bat_buf*adr, 96);
    set_init(init_buf*adr, 64);
    release_value("ID=", os_id_buf*adr, 64);
    release_value("ID_LIKE=", os_like_buf*adr, 128);

    u8* term = env_or(envp, "TERM_PROGRAM", "");
    if (term[0] == 0) {
        term = env_or(envp, "TERM", "unknown");
    }
    copy_trim(term, strlen(term), term_buf*adr, 64);

    set_shell(envp, shell_buf*adr, 256);
    u8* wm = env_or(envp, "XDG_CURRENT_DESKTOP", "Unknown");
    copy_trim(wm, strlen(wm), wm_buf*adr, 256);

    Lines info;
    lines_init(info*adr);
    u8 linebuf[1024];
    Out lo;

    o_init(lo*adr, linebuf*adr, 1024);
    o_str(lo*adr, title_color);
    o_str(lo*adr, user_buf*adr);
    o_char(lo*adr, 64);
    o_str(lo*adr, host_buf*adr);
    o_str(lo*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    o_str(lo*adr, sep_color);
    o_dashes(lo*adr, strlen(user_buf*adr) + strlen(host_buf*adr) + 1);
    o_str(lo*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "OS:", os_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Host:", hostmodel_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Kernel:", kernel_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Uptime:", uptime_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Pkgs:", pkg_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Shell:", shell_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "WM:", wm_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "CPU:", cpu_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "GPU:", gpu_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Memory:", mem_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Swap:", swap_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    if (procs_buf[0] != 0) {
        lo.len = 0;
        info_line(lo*adr, label_color, "Procs:", procs_buf*adr, reset);
        lines_add(info*adr, linebuf*adr, lo.len);
    }

    lo.len = 0;
    info_line(lo*adr, label_color, "Cores:", cores_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    if (bat_buf[0] != 0) {
        lo.len = 0;
        info_line(lo*adr, label_color, "Battery:", bat_buf*adr, reset);
        lines_add(info*adr, linebuf*adr, lo.len);
    }

    lo.len = 0;
    info_line(lo*adr, label_color, "Init:", init_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    lo.len = 0;
    info_line(lo*adr, label_color, "Terminal:", term_buf*adr, reset);
    lines_add(info*adr, linebuf*adr, lo.len);

    if (try_image(argc, argv, envp, info*adr) == 1) {
        return(0);
    }

    Art art;
    art_init(art*adr);
    u8* art_file = getenv(envp, "FASTERFETCH_ASCII_FILE");
    u64 loaded = 0;
    u64 file_art = 0;
    if (art_file != null) {
        loaded = art_load(art*adr, art_file);
    }
    if (loaded == 0) {
        loaded = art_find(art*adr, envp);
    }
    if (loaded > 0) {
        file_art = 1;
    }
    if (loaded == 0) {
        loaded = os_art(art*adr, os_id_buf*adr, os_like_buf*adr, art_color_buf*adr, 32, cols);
        art_finish(art*adr);
        if (reset[0] == 0) {
            art_color_buf[0] = 0;
        }
    }
    if (loaded == 0) {
        builtin_art(art*adr);
    }
    u64 color_mode = 0;
    if (1) {
        u8* ctmode = env_or(envp, "COLORTERM", "");
        u8* tpmode = env_or(envp, "TERM_PROGRAM", "");
        u8* tmmode = env_or(envp, "TERM", "");
        if (strcmp(ctmode, "truecolor") == 0 || strcmp(ctmode, "24bit") == 0 || strcmp(tpmode, "kitty") == 0 || strcmp(tpmode, "WezTerm") == 0 || has_word(tmmode, "kitty") == 1 || has_word(tmmode, "wezterm") == 1 || has_word(tmmode, "foot") == 1) {
            color_mode = 2;
        } else if (has_word(tmmode, "256") == 1) {
            color_mode = 1;
        }
    }

    // Art loaded from a file is rendered in the file's own colors (or the
    // default foreground when it has none); only builtin art gets the
    // theme tint. Tinting file art painted UTMS7's plain logo bold blue
    // under TERM=linux ([1;34m theme fallback).
    if (file_art == 1) {
        art_color = "";
    } else if (art_color_buf[0] != 0) {
        art_color = art_color_buf*adr;
    }

    u64 layout = layout_mode(argc, argv, envp);
    u64 info_w = info_max_width(info*adr);
    u64 stack = 0;
    if (art.count > 0 && layout == 1) {
        stack = 1;
    }
    if (art.count > 0 && layout == 0 && ff_isatty(1) == 1 && cols > 0 && art.width + 27 > cols) {
        stack = 1;
    }
    u8 outbuf[131072];
    Out out;
    o_init(out*adr, outbuf*adr, 131072);
    u64 rows = art.count;
    if (stack == 1) {
        rows = art.count + info.count;
    } else if (info.count > rows) {
        rows = info.count;
    }
    u64 i = 0;
    while (i < rows) {
        u64 iidx = i;
        if (stack == 1 && i >= art.count) {
            iidx = i - art.count;
        }
        if (stack == 1 && i < art.count) {
            iidx = info.count;
        }
        if (i < art.count) {
            u8* aline = art.data + art.offs[i];
            u64 has_esc = has_word(aline, "\033");
            if (has_esc == 1 && reset[0] == 0) {
                u64 k = 0;
                u8 cc = 0;
                while (aline[k] != 0) {
                    if (aline[k] == 27 && aline[k + 1] == 91) {
                        k = k + 2;
                        while (aline[k] != 0) {
                            cc = aline[k];
                            k = k + 1;
                            if (cc >= 64 && cc <= 126) {
                                break;
                            }
                        }
                    } else {
                        o_char(out*adr, aline[k]);
                        k = k + 1;
                    }
                }
            } else {
                if (has_esc == 0) {
                    o_str(out*adr, art_color);
                }
                if (has_esc == 1 && color_mode < 2) {
                    emit_art_conv(out*adr, aline, art.lens[i], color_mode);
                } else {
                    o_mem(out*adr, aline, art.lens[i]);
                }
                if (has_esc == 0 && art_color[0] != 0) {
                    o_str(out*adr, reset);
                }
            }
            u64 pad = art.width - visible_len(aline);
            o_spaces(out*adr, pad + 3);
        } else if (stack == 0) {
            o_spaces(out*adr, art.width + 3);
        }
        if (iidx < info.count) {
            o_mem(out*adr, info.data + info.offs[iidx], info.lens[iidx]);
        }
        o_char(out*adr, 10);
        i = i + 1;
    }
    out_write(outbuf*adr, out.len);
    out_flush();
    return(0);
}
