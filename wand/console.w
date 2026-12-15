sc.true
// console: self-written userspace TTY for the raw Linux VT.
//
// Takes over /dev/tty0 in KD_GRAPHICS mode, renders a full VT cell
// buffer directly to /dev/fb0 (per-cell 24-bit fg/bg -- unlike the
// kernel fbcon text mode, colors are never quantized to a palette),
// fetches the kernel console font via KDFONTOP, and runs a shell on
// a PTY slave. Keyboard input from the VT passes through to the PTY
// master; shell output arrives on the master and is parsed as VT100.
//
// Usage: console [--selftest] [--help] [--] [command [args...]]
// Default command: $SHELL, else /bin/sfsh.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

const DEF_FG = 0xC0C0C0;
const DEF_BG = 0x000000;

const AT_BOLD = 1;
const AT_DIM = 2;
const AT_ULINE = 4;
const AT_REV = 8;
const AT_HIDDEN = 16;
const AT_ITALIC = 32;

sect.con
    u64 tty_fd = 0;
    u64 fb_fd = 0;
    u64 master_fd = 0;
    u64 fb_addr = 0;
    u64 fb_len = 0;
    u64 line_length = 0;
    u64 xres = 0;
    u64 yres = 0;
    u64 roff = 16;
    u64 rlen = 8;
    u64 goff = 8;
    u64 glen = 8;
    u64 boff = 0;
    u64 blen = 8;
    u64 font_w = 0;
    u64 font_h = 0;
    u64 font_count = 0;
    u64 font_rowbytes = 1;
    u64 font_slot = 32;
    u64 font_data = 0;
    u64 cols = 80;
    u64 rows = 24;
    u64 cells_ch = 0;
    u64 cells_fg = 0;
    u64 cells_bg = 0;
    u64 cells_at = 0;
    u64 dirty = 0;
    u64 cx = 0;
    u64 cy = 0;
    u64 wrap_pending = 0;
    u64 cursor_visible = 1;
    u64 saved_cx = 0;
    u64 saved_cy = 0;
    u64 saved_fg = DEF_FG;
    u64 saved_bg = 0;
    u64 saved_attr = 0;
    u64 pen_fg = DEF_FG;
    u64 pen_bg = 0;
    u64 pen_attr = 0;
    u64 scroll_top = 0;
    u64 scroll_bottom = 0;
    u64 pstate = 0;
    u64 csi_priv = 0;
    u64 csi_inter = 0;
    u64 params[16];
    u64 nparams = 0;
    u64 cur_param = 0;
    u64 has_param = 0;
    u64 utf_need = 0;
    u64 utf_cp = 0;
    u64 utf_min = 0;
    u8 term_old[36];
    u8 term_raw[36];
    u64 have_term_old = 0;
    u64 graphics_on = 0;
    u64 sig_page = 0;
    u8 slave_path[32];
    u8 numbuf[32];
    u8 opbuf[64];
    u8 fbvar[256];
    u8 fbfix[128];
    u8 pfd[16];
    u8 inbuf[65536];
    u8 kbuf[4096];
    u8 ptnbuf[16];
    u8 wsbuf[8];
    u8 term_str[24];
    u8 ct_str[24];
EOS

fn eqs(u8* a, u8* b) -> u64 {
    u64 i = 0;
    while (a[i] != 0 && a[i] == b[i]) { i = i + 1; }
    if (a[i] != b[i]) { return(0); }
    return(1);
}

fn starts_with(u8* s, u8* p) -> u64 {
    u64 i = 0;
    while (p[i] != 0) {
        if (s[i] != p[i]) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn copy_lit(u8* dst, u8* src) {
    u64 i = 0;
    while (src[i] != 0) {
        dst[i] = src[i];
        i = i + 1;
    }
    dst[i] = 0;
}

fn ld32(u8* base, u64 off) -> u64 {
    return((u64)mem_load_u32((u64)base + off));
}

fn st32(u8* base, u64 off, u64 v) {
    mem_store_u32((u64)base + off, (u32)v);
}

fn elog(u8* s) {
    eprint(s);
}

fn elogn(u8* s, u64 n) {
    eprint(s);
    eprint_number(n);
    eprint("\n");
}

// ---------- colors ----------

fn pal16(u64 i) -> u64 {
    u64 t[16];
    t[0] = 0x000000;
    t[1] = 0xCD0000;
    t[2] = 0x00CD00;
    t[3] = 0xCDCD00;
    t[4] = 0x0000EE;
    t[5] = 0xCD00CD;
    t[6] = 0x00CDCD;
    t[7] = 0xE5E5E5;
    t[8] = 0x7F7F7F;
    t[9] = 0xFF0000;
    t[10] = 0x00FF00;
    t[11] = 0xFFFF00;
    t[12] = 0x5C5CFF;
    t[13] = 0xFF00FF;
    t[14] = 0x00FFFF;
    t[15] = 0xFFFFFF;
    return(t[i & 15]);
}

fn palette256(u64 idx) -> u64 {
    u64 n = 0;
    u64 ri = 0;
    u64 gi = 0;
    u64 bi = 0;
    u64 gray = 0;
    u64 lv[6];
    if (idx < 16) { return(pal16(idx)); }
    if (idx < 232) {
        n = idx - 16;
        ri = n / 36;
        gi = (n % 36) / 6;
        bi = n % 6;
        lv[0] = 0;
        lv[1] = 95;
        lv[2] = 135;
        lv[3] = 175;
        lv[4] = 215;
        lv[5] = 255;
        return((lv[ri] << 16) | (lv[gi] << 8) | lv[bi]);
    }
    gray = 8 + (idx - 232) * 10;
    return((gray << 16) | (gray << 8) | gray);
}

fn pen_reset() {
    con:pen_fg = DEF_FG;
    con:pen_bg = DEF_BG;
    con:pen_attr = 0;
}

fn pen_eff_fg() -> u64 {
    if ((con:pen_attr & AT_REV) != 0) { return(con:pen_bg); }
    return(con:pen_fg);
}

fn pen_eff_bg() -> u64 {
    if ((con:pen_attr & AT_REV) != 0) { return(con:pen_fg); }
    return(con:pen_bg);
}

// ---------- cell grid ----------

fn mark_dirty(u64 y) {
    u8* d = (u8*)con:dirty;
    if (d != null && y < con:rows) { d[y] = 1; }
}

fn put_blank(u64 x, u64 y) {
    u64 i = y * con:cols + x;
    u32* ch = (u32*)con:cells_ch;
    u32* fg = (u32*)con:cells_fg;
    u32* bg = (u32*)con:cells_bg;
    u8* at = (u8*)con:cells_at;
    ch[i] = 32;
    fg[i] = (u32)pen_eff_fg();
    bg[i] = (u32)pen_eff_bg();
    at[i] = 0;
    mark_dirty(y);
}

fn erase_range(u64 y0, u64 y1, u64 x0, u64 x1) {
    u64 y = y0;
    u64 x = 0;
    while (y <= y1) {
        x = x0;
        while (x <= x1) {
            put_blank(x, y);
            x = x + 1;
        }
        y = y + 1;
    }
}

fn grid_blank_all() {
    u64 y = 0;
    while (y < con:rows) {
        erase_range(y, y, 0, con:cols - 1);
        y = y + 1;
    }
}

fn scroll_up(u64 top, u64 bottom, u64 n) {
    u64 span = bottom - top + 1;
    u64 keep = 0;
    u64 rowbytes = 0;
    u64 y = 0;
    u8* chb = null;
    u8* fgb = null;
    u8* bgb = null;
    u8* atb = null;
    if (n == 0 || top > bottom) { return; }
    if (n > span) { n = span; }
    keep = span - n;
    chb = (u8*)con:cells_ch;
    fgb = (u8*)con:cells_fg;
    bgb = (u8*)con:cells_bg;
    atb = (u8*)con:cells_at;
    if (keep > 0) {
        memcpy(chb + top * con:cols * 4, chb + (top + n) * con:cols * 4, keep * con:cols * 4);
        memcpy(fgb + top * con:cols * 4, fgb + (top + n) * con:cols * 4, keep * con:cols * 4);
        memcpy(bgb + top * con:cols * 4, bgb + (top + n) * con:cols * 4, keep * con:cols * 4);
        memcpy(atb + top * con:cols, atb + (top + n) * con:cols, keep * con:cols);
    }
    rowbytes = bottom - n + 1;
    y = rowbytes;
    while (y <= bottom) {
        erase_range(y, y, 0, con:cols - 1);
        y = y + 1;
    }
    y = top;
    while (y <= bottom) {
        mark_dirty(y);
        y = y + 1;
    }
}

fn scroll_down(u64 top, u64 bottom, u64 n) {
    u64 span = bottom - top + 1;
    u64 keep = 0;
    u64 y = 0;
    u8* chb = null;
    u8* fgb = null;
    u8* bgb = null;
    u8* atb = null;
    if (n == 0 || top > bottom) { return; }
    if (n > span) { n = span; }
    keep = span - n;
    chb = (u8*)con:cells_ch;
    fgb = (u8*)con:cells_fg;
    bgb = (u8*)con:cells_bg;
    atb = (u8*)con:cells_at;
    if (keep > 0) {
        memcpy(chb + (top + n) * con:cols * 4, chb + top * con:cols * 4, keep * con:cols * 4);
        memcpy(fgb + (top + n) * con:cols * 4, fgb + top * con:cols * 4, keep * con:cols * 4);
        memcpy(bgb + (top + n) * con:cols * 4, bgb + top * con:cols * 4, keep * con:cols * 4);
        memcpy(atb + (top + n) * con:cols, atb + top * con:cols, keep * con:cols);
    }
    y = top;
    while (y < top + n) {
        erase_range(y, y, 0, con:cols - 1);
        y = y + 1;
    }
    y = top;
    while (y <= bottom) {
        mark_dirty(y);
        y = y + 1;
    }
}

fn do_linefeed() {
    if (con:cy == con:scroll_bottom) {
        scroll_up(con:scroll_top, con:scroll_bottom, 1);
    } else if (con:cy < con:rows - 1) {
        con:cy = con:cy + 1;
    }
    mark_dirty(con:cy);
}

fn print_cp(u64 cp) {
    u64 i = 0;
    u32* ch = null;
    u32* fg = null;
    u32* bg = null;
    u8* at = null;
    if (con:wrap_pending == 1) {
        con:wrap_pending = 0;
        con:cx = 0;
        do_linefeed();
    }
    i = con:cy * con:cols + con:cx;
    ch = (u32*)con:cells_ch;
    fg = (u32*)con:cells_fg;
    bg = (u32*)con:cells_bg;
    at = (u8*)con:cells_at;
    ch[i] = (u32)cp;
    fg[i] = (u32)pen_eff_fg();
    bg[i] = (u32)pen_eff_bg();
    at[i] = (u8)(con:pen_attr & (AT_BOLD | AT_DIM | AT_ULINE | AT_HIDDEN | AT_ITALIC));
    mark_dirty(con:cy);
    if (con:cx == con:cols - 1) {
        con:wrap_pending = 1;
    } else {
        con:cx = con:cx + 1;
    }
}

fn save_cursor() {
    con:saved_cx = con:cx;
    con:saved_cy = con:cy;
    con:saved_fg = con:pen_fg;
    con:saved_bg = con:pen_bg;
    con:saved_attr = con:pen_attr;
}

fn restore_cursor() {
    con:cx = con:saved_cx;
    con:cy = con:saved_cy;
    con:pen_fg = con:saved_fg;
    con:pen_bg = con:saved_bg;
    con:pen_attr = con:saved_attr;
    con:wrap_pending = 0;
    if (con:cx >= con:cols) { con:cx = con:cols - 1; }
    if (con:cy >= con:rows) { con:cy = con:rows - 1; }
    mark_dirty(con:cy);
}

fn reset_all() {
    pen_reset();
    con:cx = 0;
    con:cy = 0;
    con:wrap_pending = 0;
    con:cursor_visible = 1;
    con:scroll_top = 0;
    con:scroll_bottom = con:rows - 1;
    con:pstate = 0;
    con:utf_need = 0;
    grid_blank_all();
}

// ---------- SGR ----------

fn sgr_color(u64 idx) -> u64 {
    u64 mode = 0;
    u64 rgb = 0;
    if (idx + 1 >= con:nparams) { return(0); }
    mode = con:params[idx + 1];
    if (mode == 5 && idx + 2 < con:nparams) {
        return(2 << 56 | palette256(con:params[idx + 2] & 255));
    }
    if (mode == 2 && idx + 4 < con:nparams) {
        rgb = ((con:params[idx + 2] & 255) << 16) | ((con:params[idx + 3] & 255) << 8) | (con:params[idx + 4] & 255);
        return(5 << 56 | rgb);
    }
    return(0);
}

fn do_sgr() {
    u64 i = 0;
    u64 p = 0;
    u64 c = 0;
    u64 skip = 0;
    if (con:nparams == 0) {
        pen_reset();
        return;
    }
    while (i < con:nparams) {
        p = con:params[i];
        if (p == 0) {
            pen_reset();
        } else if (p == 1) {
            con:pen_attr = con:pen_attr | AT_BOLD;
        } else if (p == 2) {
            con:pen_attr = con:pen_attr | AT_DIM;
        } else if (p == 3) {
            con:pen_attr = con:pen_attr | AT_ITALIC;
        } else if (p == 4) {
            con:pen_attr = con:pen_attr | AT_ULINE;
        } else if (p == 7) {
            con:pen_attr = con:pen_attr | AT_REV;
        } else if (p == 8) {
            con:pen_attr = con:pen_attr | AT_HIDDEN;
        } else if (p == 22) {
            con:pen_attr = con:pen_attr & (63 ^ (AT_BOLD | AT_DIM));
        } else if (p == 23) {
            con:pen_attr = con:pen_attr & (63 ^ AT_ITALIC);
        } else if (p == 24) {
            con:pen_attr = con:pen_attr & (63 ^ AT_ULINE);
        } else if (p == 27) {
            con:pen_attr = con:pen_attr & (63 ^ AT_REV);
        } else if (p == 28) {
            con:pen_attr = con:pen_attr & (63 ^ AT_HIDDEN);
        } else if (p >= 30 && p <= 37) {
            con:pen_fg = pal16(p - 30);
        } else if (p >= 40 && p <= 47) {
            con:pen_bg = pal16(p - 40);
        } else if (p >= 90 && p <= 97) {
            con:pen_fg = pal16(p - 90 + 8);
        } else if (p >= 100 && p <= 107) {
            con:pen_bg = pal16(p - 100 + 8);
        } else if (p == 39) {
            con:pen_fg = DEF_FG;
        } else if (p == 49) {
            con:pen_bg = DEF_BG;
        } else if (p == 38 || p == 48 || p == 58) {
            c = sgr_color(i);
            skip = (c >> 56) & 255;
            if (skip != 0) {
                if (p == 38) { con:pen_fg = c & 0xffffff; }
                if (p == 48) { con:pen_bg = c & 0xffffff; }
                i = i + skip;
            }
        }
        i = i + 1;
    }
}

// ---------- CSI dispatch ----------

fn cparam(u64 i, u64 def) -> u64 {
    if (i < con:nparams && con:params[i] != 0) { return(con:params[i]); }
    return(def);
}

fn clamp_u64(u64 v, u64 hi) -> u64 {
    if (v > hi) { return(hi); }
    return(v);
}

fn csi_dispatch(u64 fin) {
    u64 n = 0;
    u64 mode = 0;
    u64 top = 0;
    u64 bot = 0;
    u64 x = 0;
    u64 y = 0;
    u8* chb = null;
    u8* fgb = null;
    u8* bgb = null;
    u8* atb = null;
    if (fin == 109) {
        do_sgr();
        return;
    }
    if (fin == 65) {
        n = cparam(0, 1);
        if (con:cy > n) { con:cy = con:cy - n; } else { con:cy = 0; }
    } else if (fin == 66) {
        con:cy = clamp_u64(con:cy + cparam(0, 1), con:rows - 1);
    } else if (fin == 67 || fin == 97) {
        con:cx = clamp_u64(con:cx + cparam(0, 1), con:cols - 1);
    } else if (fin == 68) {
        n = cparam(0, 1);
        if (con:cx > n) { con:cx = con:cx - n; } else { con:cx = 0; }
    } else if (fin == 69) {
        con:cy = clamp_u64(con:cy + cparam(0, 1), con:rows - 1);
        con:cx = 0;
    } else if (fin == 70) {
        n = cparam(0, 1);
        if (con:cy > n) { con:cy = con:cy - n; } else { con:cy = 0; }
        con:cx = 0;
    } else if (fin == 71 || fin == 96) {
        con:cx = clamp_u64(cparam(0, 1) - 1, con:cols - 1);
    } else if (fin == 72 || fin == 102) {
        con:cy = clamp_u64(cparam(0, 1) - 1, con:rows - 1);
        con:cx = clamp_u64(cparam(1, 1) - 1, con:cols - 1);
    } else if (fin == 100) {
        con:cy = clamp_u64(cparam(0, 1) - 1, con:rows - 1);
    } else if (fin == 101) {
        con:cy = clamp_u64(con:cy + cparam(0, 1), con:rows - 1);
    } else if (fin == 74) {
        mode = cparam(0, 0);
        if (mode == 0) {
            erase_range(con:cy, con:cy, con:cx, con:cols - 1);
            if (con:cy + 1 < con:rows) { erase_range(con:cy + 1, con:rows - 1, 0, con:cols - 1); }
        } else if (mode == 1) {
            if (con:cy > 0) { erase_range(0, con:cy - 1, 0, con:cols - 1); }
            erase_range(con:cy, con:cy, 0, con:cx);
        } else {
            grid_blank_all();
        }
    } else if (fin == 75) {
        mode = cparam(0, 0);
        if (mode == 0) {
            erase_range(con:cy, con:cy, con:cx, con:cols - 1);
        } else if (mode == 1) {
            erase_range(con:cy, con:cy, 0, con:cx);
        } else {
            erase_range(con:cy, con:cy, 0, con:cols - 1);
        }
    } else if (fin == 88) {
        n = cparam(0, 1);
        x = con:cx;
        while (n > 0 && x < con:cols) {
            put_blank(x, con:cy);
            x = x + 1;
            n = n - 1;
        }
    } else if (fin == 76) {
        if (con:cy >= con:scroll_top && con:cy <= con:scroll_bottom) {
            scroll_down(con:cy, con:scroll_bottom, cparam(0, 1));
        }
    } else if (fin == 77) {
        if (con:cy >= con:scroll_top && con:cy <= con:scroll_bottom) {
            scroll_up(con:cy, con:scroll_bottom, cparam(0, 1));
        }
    } else if (fin == 83) {
        scroll_up(con:scroll_top, con:scroll_bottom, cparam(0, 1));
    } else if (fin == 84) {
        scroll_down(con:scroll_top, con:scroll_bottom, cparam(0, 1));
    } else if (fin == 80) {
        n = cparam(0, 1);
        if (n > con:cols - con:cx) { n = con:cols - con:cx; }
        chb = (u8*)con:cells_ch;
        fgb = (u8*)con:cells_fg;
        bgb = (u8*)con:cells_bg;
        atb = (u8*)con:cells_at;
        y = con:cy * con:cols;
        memcpy(chb + (y + con:cx) * 4, chb + (y + con:cx + n) * 4, (con:cols - con:cx - n) * 4);
        memcpy(fgb + (y + con:cx) * 4, fgb + (y + con:cx + n) * 4, (con:cols - con:cx - n) * 4);
        memcpy(bgb + (y + con:cx) * 4, bgb + (y + con:cx + n) * 4, (con:cols - con:cx - n) * 4);
        memcpy(atb + y + con:cx, atb + y + con:cx + n, con:cols - con:cx - n);
        x = con:cols - n;
        while (x < con:cols) {
            put_blank(x, con:cy);
            x = x + 1;
        }
    } else if (fin == 64) {
        n = cparam(0, 1);
        if (n > con:cols - con:cx) { n = con:cols - con:cx; }
        chb = (u8*)con:cells_ch;
        fgb = (u8*)con:cells_fg;
        bgb = (u8*)con:cells_bg;
        atb = (u8*)con:cells_at;
        y = con:cy * con:cols;
        memcpy(chb + (y + con:cx + n) * 4, chb + (y + con:cx) * 4, (con:cols - con:cx - n) * 4);
        memcpy(fgb + (y + con:cx + n) * 4, fgb + (y + con:cx) * 4, (con:cols - con:cx - n) * 4);
        memcpy(bgb + (y + con:cx + n) * 4, bgb + (y + con:cx) * 4, (con:cols - con:cx - n) * 4);
        memcpy(atb + y + con:cx + n, atb + y + con:cx, con:cols - con:cx - n);
        x = con:cx;
        while (x < con:cx + n) {
            put_blank(x, con:cy);
            x = x + 1;
        }
    } else if (fin == 114) {
        top = cparam(0, 1) - 1;
        bot = cparam(1, con:rows) - 1;
        if (top < bot && bot < con:rows) {
            con:scroll_top = top;
            con:scroll_bottom = bot;
        } else {
            con:scroll_top = 0;
            con:scroll_bottom = con:rows - 1;
        }
        con:cx = 0;
        con:cy = 0;
        con:wrap_pending = 0;
    } else if (fin == 115) {
        save_cursor();
    } else if (fin == 117) {
        restore_cursor();
    } else if (fin == 106) {
        if (con:cy > 0) { con:cy = con:cy - 1; }
        mark_dirty(con:cy);
    } else if ((fin == 104 || fin == 108) && con:csi_priv == 1) {
        if (con:nparams > 0 && con:params[0] == 25) {
            if (fin == 104) { con:cursor_visible = 1; } else { con:cursor_visible = 0; }
        }
    }
    if (fin != 109) {
        con:wrap_pending = 0;
        mark_dirty(con:cy);
    }
}

// ---------- byte parser ----------

fn esc_byte(u64 b) {
    if (b == 91) {
        con:pstate = 2;
        con:csi_priv = 0;
        con:csi_inter = 0;
        con:nparams = 0;
        con:cur_param = 0;
        con:has_param = 0;
    } else if (b == 93) {
        con:pstate = 3;
    } else if (b == 80 || b == 88 || b == 94 || b == 95) {
        con:pstate = 4;
    } else if (b == 40 || b == 41 || b == 42) {
        con:pstate = 5;
    } else if (b >= 32 && b <= 47) {
        con:pstate = 9;
    } else if (b == 55) {
        save_cursor();
        con:pstate = 0;
    } else if (b == 56) {
        restore_cursor();
        con:pstate = 0;
    } else if (b == 68) {
        con:wrap_pending = 0;
        do_linefeed();
        con:pstate = 0;
    } else if (b == 69) {
        con:wrap_pending = 0;
        con:cx = 0;
        do_linefeed();
        con:pstate = 0;
    } else if (b == 77) {
        con:wrap_pending = 0;
        if (con:cy == con:scroll_top) {
            scroll_down(con:scroll_top, con:scroll_bottom, 1);
        } else if (con:cy > 0) {
            con:cy = con:cy - 1;
        }
        mark_dirty(con:cy);
        con:pstate = 0;
    } else if (b == 99) {
        reset_all();
    } else if (b == 35) {
        con:pstate = 11;
    } else {
        con:pstate = 0;
    }
}

fn csi_byte(u64 b) {
    if (b == 63 && con:nparams == 0 && con:has_param == 0) {
        con:csi_priv = 1;
    } else if (b >= 48 && b <= 57) {
        con:cur_param = con:cur_param * 10 + (b - 48);
        con:has_param = 1;
    } else if (b == 59 || b == 58) {
        if (con:nparams < 16) {
            if (con:has_param == 1) { con:params[con:nparams] = con:cur_param; }
            else { con:params[con:nparams] = 0; }
            con:nparams = con:nparams + 1;
        }
        con:cur_param = 0;
        con:has_param = 0;
    } else if (b >= 32 && b <= 47) {
        con:csi_inter = b;
    } else if (b >= 64 && b <= 126) {
        if (con:has_param == 1 || con:nparams == 0) {
            if (con:nparams < 16) {
                if (con:has_param == 1) { con:params[con:nparams] = con:cur_param; }
                else { con:params[con:nparams] = 0; }
                con:nparams = con:nparams + 1;
            }
        }
        con:pstate = 0;
        csi_dispatch(b);
    } else if (b == 27) {
        con:pstate = 1;
    }
}

fn grid_mark_all_dirty() {
    u64 y = 0;
    while (y < con:rows) {
        mark_dirty(y);
        y = y + 1;
    }
}

fn feed_byte(u64 b) {
    u64 need = 0;
    u64 di = 0;
    u32* dch = null;
    u32* dfg = null;
    u32* dbg = null;
    u8* dat = null;
    if (con:pstate == 5) {
        con:pstate = 0;
        return;
    }
    if (con:pstate == 11) {
        con:pstate = 0;
        if (b == 56) {
            dch = (u32*)con:cells_ch;
            dfg = (u32*)con:cells_fg;
            dbg = (u32*)con:cells_bg;
            dat = (u8*)con:cells_at;
            di = 0;
            while (di < con:cols * con:rows) {
                dch[di] = 69;
                dfg[di] = (u32)pen_eff_fg();
                dbg[di] = (u32)pen_eff_bg();
                dat[di] = 0;
                di = di + 1;
            }
            grid_mark_all_dirty();
        }
        return;
    }
    if (con:pstate == 9) {
        if (b >= 32 && b <= 47) { return; }
        con:pstate = 1;
        esc_byte(b);
        return;
    }
    if (con:pstate == 3 || con:pstate == 4) {
        if (b == 27) {
            con:pstate = 10;
            return;
        }
        if (b == 7 && con:pstate == 3) {
            con:pstate = 0;
            return;
        }
        return;
    }
    if (con:pstate == 10) {
        con:pstate = 0;
        if (b == 92) { return; }
        esc_byte(b);
        return;
    }
    if (con:pstate == 2) {
        csi_byte(b);
        return;
    }
    if (con:pstate == 1) {
        esc_byte(b);
        return;
    }
    if (con:utf_need > 0) {
        if ((b & 192) == 128) {
            con:utf_cp = (con:utf_cp << 6) | (b & 63);
            con:utf_need = con:utf_need - 1;
            if (con:utf_need == 0) {
                if (con:utf_cp >= con:utf_min && con:utf_cp < 1114112) {
                    print_cp(con:utf_cp);
                } else {
                    print_cp(63);
                }
            }
            return;
        }
        con:utf_need = 0;
    }
    if (b == 27) {
        con:pstate = 1;
        return;
    }
    if (b >= 128) {
        need = 0;
        con:utf_min = 128;
        if (b >= 194 && b <= 223) { need = 1; con:utf_min = 128; con:utf_cp = b & 31; }
        else if (b >= 224 && b <= 239) { need = 2; con:utf_min = 2048; con:utf_cp = b & 15; }
        else if (b >= 240 && b <= 244) { need = 3; con:utf_min = 65536; con:utf_cp = b & 7; }
        if (need == 0) {
            print_cp(b);
        } else {
            con:utf_need = need;
        }
        return;
    }
    if (b == 10 || b == 11 || b == 12) {
        con:wrap_pending = 0;
        do_linefeed();
        return;
    }
    if (b == 13) {
        con:wrap_pending = 0;
        con:cx = 0;
        return;
    }
    if (b == 8) {
        con:wrap_pending = 0;
        if (con:cx > 0) { con:cx = con:cx - 1; }
        return;
    }
    if (b == 9) {
        con:wrap_pending = 0;
        con:cx = (con:cx / 8 + 1) * 8;
        if (con:cx >= con:cols) { con:cx = con:cols - 1; }
        return;
    }
    if (b >= 32) {
        print_cp(b);
    }
}

fn feed_all(u8* s, u64 n) {
    u64 i = 0;
    while (i < n) {
        feed_byte((u64)s[i]);
        i = i + 1;
    }
}

// ---------- renderer ----------

fn pack_chan(u64 v, u64 ln, u64 off) -> u32 {
    u64 scaled = 0;
    if (ln == 0) { return(0); }
    if (ln >= 8) {
        scaled = v << (ln - 8);
    } else {
        scaled = v >> (8 - ln);
    }
    return((u32)(scaled << off));
}

fn pack_rgb(u64 rgb) -> u32 {
    u64 r = (rgb >> 16) & 255;
    u64 g = (rgb >> 8) & 255;
    u64 b = rgb & 255;
    return(pack_chan(r, con:rlen, con:roff) | pack_chan(g, con:glen, con:goff) | pack_chan(b, con:blen, con:boff));
}

fn dim_rgb(u64 rgb) -> u64 {
    u64 r = ((rgb >> 16) & 255) * 3 / 5;
    u64 g = ((rgb >> 8) & 255) * 3 / 5;
    u64 b = (rgb & 255) * 3 / 5;
    return((r << 16) | (g << 8) | b);
}

fn draw_cell(u64 x, u64 y) {
    u64 i = y * con:cols + x;
    u32* ch = (u32*)con:cells_ch;
    u32* fgarr = (u32*)con:cells_fg;
    u32* bgarr = (u32*)con:cells_bg;
    u8* at = (u8*)con:cells_at;
    u8* font = (u8*)con:font_data;
    u64 cp = (u64)ch[i];
    u64 fgrgb = (u64)fgarr[i];
    u64 bgrgb = (u64)bgarr[i];
    u64 atb = (u64)at[i];
    u64 g = cp;
    u64 fgpx = 0;
    u64 bgpx = 0;
    u64 tmp = 0;
    u64 row = 0;
    u64 col = 0;
    u64 bit = 0;
    u64 prevbit = 0;
    u64 on = 0;
    u64 grow = 0;
    u64 byte = 0;
    u64 px = 0;
    u64 py = 0;
    u64 addr = 0;
    if (g >= con:font_count) {
        g = 63;
        if (g >= con:font_count) { g = 0; }
    }
    if ((atb & AT_HIDDEN) != 0) { fgrgb = bgrgb; }
    if ((atb & AT_DIM) != 0) { fgrgb = dim_rgb(fgrgb); }
    fgpx = (u64)pack_rgb(fgrgb);
    bgpx = (u64)pack_rgb(bgrgb);
    if (x == con:cx && y == con:cy && con:cursor_visible == 1) {
        tmp = fgpx;
        fgpx = bgpx;
        bgpx = tmp;
    }
    py = y * con:font_h;
    row = 0;
    while (row < con:font_h) {
        prevbit = 0;
        col = 0;
        while (col < con:font_w) {
            byte = (u64)font[g * con:font_slot + row * con:font_rowbytes + col / 8];
            bit = (byte >> (7 - (col % 8))) & 1;
            on = bit;
            if ((atb & AT_BOLD) != 0 && prevbit == 1) { on = 1; }
            px = on;
            if (px == 1) { grow = fgpx; } else { grow = bgpx; }
            addr = con:fb_addr + (py + row) * con:line_length + (x * con:font_w + col) * 4;
            mem_store_u32(addr, (u32)grow);
            prevbit = bit;
            col = col + 1;
        }
        row = row + 1;
    }
    if ((atb & AT_ULINE) != 0) {
        col = 0;
        while (col < con:font_w) {
            addr = con:fb_addr + (py + con:font_h - 1) * con:line_length + (x * con:font_w + col) * 4;
            mem_store_u32(addr, (u32)fgpx);
            col = col + 1;
        }
    }
}

fn render_dirty() {
    u8* d = (u8*)con:dirty;
    u64 y = 0;
    u64 x = 0;
    while (y < con:rows) {
        if (d[y] == 1) {
            x = 0;
            while (x < con:cols) {
                draw_cell(x, y);
                x = x + 1;
            }
            d[y] = 0;
        }
        y = y + 1;
    }
}

// ---------- kernel font (KDFONTOP) ----------

fn fetch_font() -> u64 {
    u64 r = 0;
    u64 w = 0;
    u64 h = 0;
    u64 cc = 0;
    u64 rowbytes = 0;
    u64 bufsize = 0;
    memset(con:opbuf*adr, 0, 64);
    st32(con:opbuf*adr, 0, 1);
    st32(con:opbuf*adr, 8, 255);
    st32(con:opbuf*adr, 12, 255);
    st32(con:opbuf*adr, 16, 512);
    r = sys_ioctl(con:tty_fd, 0x4B72, (u64)(con:opbuf*adr));
    if (syscall_error(r) == 1) { return(0); }
    w = ld32(con:opbuf*adr, 8);
    h = ld32(con:opbuf*adr, 12);
    cc = ld32(con:opbuf*adr, 16);
    if (w == 0 || h == 0 || h > 32 || cc == 0 || cc > 512) { return(0); }
    rowbytes = (w + 7) / 8;
    bufsize = cc * 32 * rowbytes;
    con:font_data = (u64)malloc(bufsize);
    if (con:font_data == 0) { return(0); }
    memset(con:opbuf*adr, 0, 64);
    st32(con:opbuf*adr, 0, 1);
    st32(con:opbuf*adr, 8, w);
    st32(con:opbuf*adr, 12, h);
    st32(con:opbuf*adr, 16, cc);
    mem_store_u64((u64)(con:opbuf*adr) + 24, con:font_data);
    r = sys_ioctl(con:tty_fd, 0x4B72, (u64)(con:opbuf*adr));
    if (syscall_error(r) == 1) { return(0); }
    con:font_w = w;
    con:font_h = h;
    con:font_count = cc;
    con:font_rowbytes = rowbytes;
    con:font_slot = 32 * rowbytes;
    return(1);
}

// ---------- framebuffer ----------

fn setup_fb() -> u64 {
    u64 r = 0;
    u64 bpp = 0;
    memset(con:fbvar*adr, 0, 256);
    memset(con:fbfix*adr, 0, 128);
    con:fb_fd = sys_open("/dev/fb0", O_RDWR | O_CLOEXEC, 0);
    if (syscall_error(con:fb_fd) == 1) { return(0); }
    r = sys_ioctl(con:fb_fd, 0x4600, (u64)(con:fbvar*adr));
    if (syscall_error(r) == 1) { return(0); }
    con:xres = ld32(con:fbvar*adr, 0);
    con:yres = ld32(con:fbvar*adr, 4);
    bpp = ld32(con:fbvar*adr, 24);
    if (bpp != 32) {
        elog("console: /dev/fb0 is not 32bpp (bpp=");
        eprint_number(bpp);
        eprint(")\n");
        return(0);
    }
    con:roff = ld32(con:fbvar*adr, 32);
    con:rlen = ld32(con:fbvar*adr, 36);
    con:goff = ld32(con:fbvar*adr, 44);
    con:glen = ld32(con:fbvar*adr, 48);
    con:boff = ld32(con:fbvar*adr, 56);
    con:blen = ld32(con:fbvar*adr, 60);
    r = sys_ioctl(con:fb_fd, 0x4602, (u64)(con:fbfix*adr));
    if (syscall_error(r) == 1) { return(0); }
    con:fb_len = ld32(con:fbfix*adr, 24);
    con:line_length = ld32(con:fbfix*adr, 48);
    if (con:fb_len == 0) { con:fb_len = con:line_length * con:yres; }
    if (con:fb_len == 0 || con:line_length == 0) { return(0); }
    con:fb_addr = sys_mmap(0, con:fb_len, 3, 1, con:fb_fd, 0);
    if (syscall_error(con:fb_addr) == 1) { return(0); }
    return(1);
}

// ---------- termios ----------

fn term_setup_raw() -> u64 {
    u64 r = 0;
    u64 iflag = 0;
    u64 oflag = 0;
    u64 lflag = 0;
    u64 cflag = 0;
    r = sys_ioctl(con:tty_fd, 0x5401, (u64)(con:term_old*adr));
    if (syscall_error(r) == 1) { return(0); }
    con:have_term_old = 1;
    memcpy(con:term_raw*adr, con:term_old*adr, 36);
    iflag = ld32(con:term_raw*adr, 0);
    oflag = ld32(con:term_raw*adr, 4);
    cflag = ld32(con:term_raw*adr, 8);
    lflag = ld32(con:term_raw*adr, 12);
    iflag = iflag & (0xFFFFFFFF ^ (1 | 2 | 8 | 32 | 64 | 128 | 256 | 1024));
    oflag = oflag & (0xFFFFFFFF ^ 1);
    lflag = lflag & (0xFFFFFFFF ^ (8 | 64 | 2 | 1 | 32768));
    cflag = (cflag & (0xFFFFFFFF ^ (48 | 256))) | 48;
    st32(con:term_raw*adr, 0, iflag);
    st32(con:term_raw*adr, 4, oflag);
    st32(con:term_raw*adr, 8, cflag);
    st32(con:term_raw*adr, 12, lflag);
    con:term_raw[17 + 6] = 1;
    con:term_raw[17 + 5] = 0;
    r = sys_ioctl(con:tty_fd, 0x5402, (u64)(con:term_raw*adr));
    if (syscall_error(r) == 1) { return(0); }
    return(1);
}

fn term_restore() {
    if (con:have_term_old == 1) {
        sys_ioctl(con:tty_fd, 0x5402, (u64)(con:term_old*adr));
    }
}

// ---------- signals / cleanup ----------

fn con_cleanup() {
    term_restore();
    if (con:graphics_on == 1) {
        sys_ioctl(con:tty_fd, 0x560C, 0);
        sys_ioctl(con:tty_fd, 0x4B3A, 0);
        con:graphics_on = 0;
    }
    if (con:fb_addr != 0) {
        sys_munmap(con:fb_addr, con:fb_len);
        con:fb_addr = 0;
    }
}

fn con_sig_handler(u64 sig) {
    con_cleanup();
    sys_exit_group(0);
}

fn con_sig_install(u64 signum) {
    u8 act[64];
    u64 page = 0;
    u8* pb = null;
    if (con:sig_page == 0) {
        page = sys_mmap(0, 4096, 7, 34, 18446744073709551615, 0);
        if (syscall_error(page) == 1) { return; }
        if (1) {
            pb = (u8*)page;
            pb[0] = 72;
            pb[1] = 199;
            pb[2] = 192;
            pb[3] = 15;
            pb[4] = 0;
            pb[5] = 0;
            pb[6] = 0;
            pb[7] = 15;
            pb[8] = 5;
            pb[9] = 195;
        }
        con:sig_page = page;
    }
    memset(act*adr, 0, 64);
    mem_store_u64((u64)(act*adr) + 0, (u64)con_sig_handler*adr);
    mem_store_u64((u64)(act*adr) + 8, 67108864);
    mem_store_u64((u64)(act*adr) + 16, con:sig_page);
    sys_rt_sigaction(signum, act*adr, 0, 8);
}

// ---------- PTY + shell spawn ----------

fn con_write_all(u64 fd, u8* buf, u64 n) -> u64 {
    u64 done = 0;
    i64 w = 0;
    while (done < n) {
        w = (i64)sys_write(fd, buf + done, n - done);
        if (w < 0) {
            if ((0 - w) == 4) { continue; }
            return(0);
        }
        if (w == 0) { return(0); }
        done = done + (u64)w;
    }
    return(1);
}

fn build_child_env(u64 envp) -> u64 {
    u64 count = 0;
    u64 i = 0;
    u64 n = 0;
    u64 have_term = 0;
    u64 have_ct = 0;
    u64* out = null;
    u64* env_arr = null;
    u8* s = null;
    copy_lit(con:term_str*adr, "TERM=xterm-256color");
    copy_lit(con:ct_str*adr, "COLORTERM=truecolor");
    env_arr = (u64*)envp;
    while (env_arr[count] != 0) { count = count + 1; }
    out = (u64*)malloc((count + 3) * 8);
    if (out == null) { return(envp); }
    n = 0;
    i = 0;
    while (i < count) {
        s = (u8*)(env_arr[i]);
        if (starts_with(s, "TERM=")) {
            out[n] = (u64)(con:term_str*adr);
            have_term = 1;
        } else if (starts_with(s, "COLORTERM=")) {
            out[n] = (u64)(con:ct_str*adr);
            have_ct = 1;
        } else {
            out[n] = (u64)s;
        }
        n = n + 1;
        i = i + 1;
    }
    if (have_term == 0) {
        out[n] = (u64)(con:term_str*adr);
        n = n + 1;
    }
    if (have_ct == 0) {
        out[n] = (u64)(con:ct_str*adr);
        n = n + 1;
    }
    out[n] = 0;
    return((u64)out);
}

fn spawn_shell(u8* shell, u64 child_argv, u64 child_envp) -> u64 {
    u64 master = 0;
    u64 r = 0;
    u64 pid = 0;
    u64 slave = 0;
    u32 zero = 0;
    u32 ptn = 0;
    u64 i = 0;
    u64 j = 0;
    u64 n = 0;
    master = sys_open("/dev/ptmx", O_RDWR | O_NOCTTY | O_CLOEXEC, 0);
    if (syscall_error(master) == 1) { return(0); }
    r = sys_ioctl(master, 0x40045431, (u64)(zero*adr));
    if (syscall_error(r) == 1) { sys_close(master); return(0); }
    r = sys_ioctl(master, 0x80045430, (u64)(ptn*adr));
    if (syscall_error(r) == 1) { sys_close(master); return(0); }
    copy_lit(con:slave_path*adr, "/dev/pts/");
    j = strlen(con:slave_path*adr);
    i = dec_into((u64)ptn, con:ptnbuf*adr);
    n = 0;
    while (n < i) {
        con:slave_path[j] = con:ptnbuf[n];
        j = j + 1;
        n = n + 1;
    }
    con:slave_path[j] = 0;
    mem_store_u16((u64)(con:wsbuf*adr) + 0, (u16)con:rows);
    mem_store_u16((u64)(con:wsbuf*adr) + 2, (u16)con:cols);
    mem_store_u16((u64)(con:wsbuf*adr) + 4, 0);
    mem_store_u16((u64)(con:wsbuf*adr) + 6, 0);
    sys_ioctl(master, 0x5414, (u64)(con:wsbuf*adr));
    pid = sys_fork();
    if (pid == 0) {
        sys_close(master);
        slave = sys_open(con:slave_path*adr, O_RDWR | O_NOCTTY, 0);
        if (syscall_error(slave) == 1) { sys_exit_group(127); }
        sys_setsid();
        sys_ioctl(slave, 0x540E, 0);
        sys_dup2(slave, 0);
        sys_dup2(slave, 1);
        sys_dup2(slave, 2);
        if (slave > 2) { sys_close(slave); }
        if (con:tty_fd > 2) { sys_close(con:tty_fd); }
        if (con:fb_fd > 2) { sys_close(con:fb_fd); }
        sys_execve(shell, (u8*)child_argv, (u8*)child_envp);
        sys_exit_group(127);
    }
    if ((i64)pid < 0) {
        sys_close(master);
        return(0);
    }
    con:master_fd = master;
    return(1);
}

// ---------- selftest (no hardware needed) ----------

fn grid_alloc() -> u64 {
    u64 cells = con:cols * con:rows;
    con:cells_ch = (u64)malloc(cells * 4);
    con:cells_fg = (u64)malloc(cells * 4);
    con:cells_bg = (u64)malloc(cells * 4);
    con:cells_at = (u64)malloc(cells);
    con:dirty = (u64)malloc(con:rows);
    if (con:cells_ch == 0 || con:cells_fg == 0 || con:cells_bg == 0 || con:cells_at == 0 || con:dirty == 0) { return(0); }
    memset((u8*)con:cells_ch, 0, cells * 4);
    memset((u8*)con:cells_fg, 0, cells * 4);
    memset((u8*)con:cells_bg, 0, cells * 4);
    memset((u8*)con:cells_at, 0, cells);
    memset((u8*)con:dirty, 0, con:rows);
    return(1);
}

fn st_reset() {
    pen_reset();
    con:cx = 0;
    con:cy = 0;
    con:wrap_pending = 0;
    con:pstate = 0;
    con:utf_need = 0;
    con:scroll_top = 0;
    con:scroll_bottom = con:rows - 1;
    grid_blank_all();
}

fn st_cell(u64 x, u64 y) -> u64 {
    u32* ch = (u32*)con:cells_ch;
    return((u64)ch[y * con:cols + x]);
}

fn st_fg(u64 x, u64 y) -> u64 {
    u32* fg = (u32*)con:cells_fg;
    return((u64)fg[y * con:cols + x]);
}

fn st_bg(u64 x, u64 y) -> u64 {
    u32* bg = (u32*)con:cells_bg;
    return((u64)bg[y * con:cols + x]);
}

fn st_at(u64 x, u64 y) -> u64 {
    u8* at = (u8*)con:cells_at;
    return((u64)at[y * con:cols + x]);
}

fn con_out_num(u64 n) {
    u64 pos = 0;
    if (n == 0) {
        print_char(48);
        return;
    }
    while (n > 0) {
        con:numbuf[pos] = (u8)(48 + (n % 10));
        pos = pos + 1;
        n = n / 10;
    }
    while (pos > 0) {
        pos = pos - 1;
        print_char(con:numbuf[pos]);
    }
}

fn dec_into(u64 n, u8* dst) -> u64 {
    u64 pos = 0;
    u64 i = 0;
    if (n == 0) {
        dst[0] = 48;
        dst[1] = 0;
        return(1);
    }
    while (n > 0) {
        con:numbuf[pos] = (u8)(48 + (n % 10));
        pos = pos + 1;
        n = n / 10;
    }
    i = 0;
    while (i < pos) {
        dst[i] = con:numbuf[pos - 1 - i];
        i = i + 1;
    }
    dst[pos] = 0;
    return(pos);
}

fn st_report(u64 id, u64 ok) -> u64 {
    print_string("T");
    con_out_num(id);
    if (ok == 1) {
        print_string(" PASS\n");
        return(0);
    }
    print_string(" FAIL\n");
    return(1);
}

fn selftest() -> u64 {
    u64 fails = 0;
    u64 okv = 0;
    u8* s = null;
    con:cols = 16;
    con:rows = 4;
    con:scroll_bottom = 3;
    if (grid_alloc() == 0) {
        print_string("console selftest: alloc failed\n");
        return(1);
    }
    st_reset();
    s = "AB";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_cell(0, 0) == 65 && st_cell(1, 0) == 66 && con:cx == 2) { okv = 1; }
    fails = fails + st_report(1, okv);

    st_reset();
    s = "\033[38;2;10;20;30mR\033[48;2;200;100;50mG";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_cell(0, 0) == 82 && st_fg(0, 0) == 0x0A141E && st_cell(1, 0) == 71 && st_bg(1, 0) == 0xC86432) { okv = 1; }
    fails = fails + st_report(2, okv);

    st_reset();
    s = "\033[38;5;196mX";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_fg(0, 0) == 0xFF0000) { okv = 1; }
    fails = fails + st_report(3, okv);

    st_reset();
    s = "AB\033[2D\033[2;3H";
    feed_all(s, strlen(s));
    okv = 0;
    if (con:cx == 2 && con:cy == 1) { okv = 1; }
    fails = fails + st_report(4, okv);

    st_reset();
    s = "ABC\r\033[K";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_cell(0, 0) == 32 && st_cell(2, 0) == 32) { okv = 1; }
    fails = fails + st_report(5, okv);

    st_reset();
    s = "l1\r\nl2\r\nl3\r\nl4\r\nl5";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_cell(0, 0) == 108 && st_cell(1, 0) == 50 && st_cell(0, 3) == 108 && st_cell(1, 3) == 53) { okv = 1; }
    fails = fails + st_report(6, okv);

    st_reset();
    s = "\033[1;7mZ";
    feed_all(s, strlen(s));
    okv = 0;
    if ((st_at(0, 0) & AT_BOLD) != 0 && st_fg(0, 0) == DEF_BG && st_bg(0, 0) == DEF_FG) { okv = 1; }
    fails = fails + st_report(7, okv);

    st_reset();
    s = "\033[31mA\033[0mB";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_fg(1, 0) == DEF_FG) { okv = 1; }
    fails = fails + st_report(8, okv);

    st_reset();
    s = "hello\r\nworld\033[1A\033[2C!";
    feed_all(s, strlen(s));
    okv = 0;
    if (st_cell(7, 0) == 33) { okv = 1; }
    fails = fails + st_report(9, okv);

    if (fails == 0) {
        print_string("console selftest: ALL PASS\n");
        return(0);
    }
    print_string("console selftest: ");
    con_out_num(fails);
    print_string(" FAILURES\n");
    return(1);
}

// ---------- main ----------

fn print_usage() {
    print_string("usage: console [--selftest] [--help] [--] [command [args...]]\n");
    print_string("  Run command (default $SHELL or /bin/sfsh) on a self-written\n");
    print_string("  framebuffer TTY with full 24-bit color. Takes over /dev/tty0.\n");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(4194304);
    u8* a1 = null;
    u8* shell = null;
    u8* shenv = null;
    u64 start = 1;
    u64 i = 0;
    u64 nchild = 0;
    u64* child_argv = null;
    u64 child_envp = 0;
    i64 r = 0;
    i64 n = 0;
    u64 old_cy = 0;
    u64 cells = 0;
    u64 yy = 0;
    u64 from_args = 0;
    if (argc > 1) {
        a1 = get_arg(argv, 1);
        if (eqs(a1, "--selftest")) { return(selftest()); }
        if (eqs(a1, "--help")) {
            print_usage();
            return(0);
        }
        if (eqs(a1, "-h")) {
            print_usage();
            return(0);
        }
        if (eqs(a1, "--")) { start = 2; }
    }
    if (argc > start) {
        shell = get_arg(argv, start);
        nchild = argc - start;
        from_args = 1;
    } else {
        shenv = getenv(envp, "SHELL");
        if (shenv != null && shenv[0] != 0) {
            shell = shenv;
        } else {
            shell = "/bin/sfsh";
        }
        nchild = 1;
    }
    child_argv = (u64*)malloc((nchild + 1) * 8);
    if (child_argv == null) {
        elog("console: out of memory\n");
        return(1);
    }
    if (from_args == 1) {
        i = 0;
        while (i < nchild) {
            child_argv[i] = (u64)get_arg(argv, start + i);
            i = i + 1;
        }
    } else {
        child_argv[0] = (u64)shell;
    }
    child_argv[nchild] = 0;
    child_envp = build_child_env(envp);

    con:tty_fd = sys_open("/dev/tty0", O_RDWR | O_NOCTTY | O_CLOEXEC, 0);
    if (syscall_error(con:tty_fd) == 1) {
        con:tty_fd = sys_open("/dev/console", O_RDWR | O_NOCTTY | O_CLOEXEC, 0);
    }
    if (syscall_error(con:tty_fd) == 1) {
        elog("console: cannot open /dev/tty0 or /dev/console (must run on a real VT, as root or tty group)\n");
        return(1);
    }
    if (fetch_font() == 0) {
        elog("console: cannot fetch console font via KDFONTOP on /dev/tty0\n");
        return(1);
    }
    if (setup_fb() == 0) {
        elog("console: cannot set up /dev/fb0 (need 32bpp framebuffer)\n");
        return(1);
    }
    con:cols = con:xres / con:font_w;
    con:rows = con:yres / con:font_h;
    if (con:cols < 4 || con:rows < 2) {
        elog("console: framebuffer too small for console font\n");
        return(1);
    }
    cells = con:cols * con:rows;
    if (grid_alloc() == 0) {
        elog("console: out of memory\n");
        return(1);
    }
    pen_reset();
    con:scroll_top = 0;
    con:scroll_bottom = con:rows - 1;
    grid_blank_all();
    if (spawn_shell(shell, (u64)child_argv, child_envp) == 0) {
        elog("console: cannot spawn shell on PTY\n");
        con_cleanup();
        return(1);
    }
    if (term_setup_raw() == 0) {
        elog("console: cannot set raw termios on /dev/tty0\n");
        con_cleanup();
        return(1);
    }
    sys_ioctl(con:tty_fd, 0x4B3A, 1);
    con:graphics_on = 1;
    sys_ioctl(con:tty_fd, 0x560B, 0);
    con_sig_install(1);
    con_sig_install(2);
    con_sig_install(3);
    con_sig_install(15);
    yy = 0;
    while (yy < con:rows) {
        mark_dirty(yy);
        yy = yy + 1;
    }
    render_dirty();

    while (1) {
        memset(con:pfd*adr, 0, 16);
        st32(con:pfd*adr, 0, con:tty_fd);
        mem_store_u16((u64)(con:pfd*adr) + 4, 1);
        st32(con:pfd*adr, 8, con:master_fd);
        mem_store_u16((u64)(con:pfd*adr) + 12, 1);
        r = (i64)sys_poll(con:pfd*adr, 2, -1);
        if (r < 0) {
            if ((0 - r) == 4) { continue; }
            break;
        }
        if (((ld32(con:pfd*adr, 4) >> 16) & 65535) != 0) {
            n = (i64)sys_read(con:tty_fd, con:kbuf*adr, 4096);
            if (n > 0) {
                if (con_write_all(con:master_fd, con:kbuf*adr, (u64)n) == 0) { break; }
            } else if (n == 0) {
                break;
            } else if ((0 - n) != 4) {
                break;
            }
        }
        if (((ld32(con:pfd*adr, 12) >> 16) & 65535) != 0) {
            n = (i64)sys_read(con:master_fd, con:inbuf*adr, 65536);
            if (n > 0) {
                old_cy = con:cy;
                feed_all(con:inbuf*adr, (u64)n);
                mark_dirty(old_cy);
                mark_dirty(con:cy);
                render_dirty();
            } else if ((0 - n) != 4) {
                break;
            }
        }
    }
    con_cleanup();
    return(0);
}
