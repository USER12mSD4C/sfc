sc.true
// sfsh - Bourne-compatible shell (Wand port, mirrors the Rust sfsh).
// Batch 1: lexer + token dump (matches Rust lexer::lex token-for-token).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

// ---------- small helpers ----------
fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn grow_u64arr(u64 base, u64 cap, u64 need) -> u64 {
    u8* nb = null;
    u64 ncap = cap;
    if (need <= cap) { return(base); }
    if (ncap == 0) { ncap = 1024; }
    while (ncap < need) { ncap = ncap * 2; }
    nb = malloc(ncap * 8);
    if (nb == null) { return(base); }
    if (base != 0) {
        memcpy(nb, (u8*)base, cap * 8);
        mfree((u8*)base);
    }
    return((u64)nb);
}

fn dup_bytes(u64 ptr, u64 len) -> u64 {
    u8* c = malloc(len + 1);
    if (c == null) { return(0); }
    if (len > 0) { memcpy(c, (u8*)ptr, len); }
    c[len] = 0;
    return((u64)c);
}

// ---------- dynbuf [ptr,len,cap] ----------
fn sb_new() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(256);
    if (b == null || p == null) { return(0); }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 256);
    return((u64)b);
}

fn sb_putc(u64 base, u8 c) {
    u64 len = load_u64_at((u8*)base, 1);
    u64 cap = load_u64_at((u8*)base, 2);
    u8* p = (u8*)load_u64_at((u8*)base, 0);
    if (len + 1 > cap) {
        u64 ncap = cap * 2;
        u8* nb = malloc(ncap);
        if (nb == null) { return; }
        memcpy(nb, p, len);
        mfree(p);
        p = nb;
        store_u64_at((u8*)base, 0, (u64)p);
        store_u64_at((u8*)base, 2, ncap);
    }
    p[len] = c;
    store_u64_at((u8*)base, 1, len + 1);
}

fn sb_putn(u64 base, u64 ptr, u64 len) {
    u8* sp = (u8*)ptr;
    u64 i = 0;
    while (i < len) {
        sb_putc(base, sp[i]);
        i = i + 1;
    }
}

fn sb_puts(u64 base, u8* s) {
    sb_putn(base, (u64)s, strlen(s));
}

fn sb_ptr(u64 base) -> u64 {
    return(load_u64_at((u8*)base, 0));
}

fn sb_len(u64 base) -> u64 {
    return(load_u64_at((u8*)base, 1));
}

fn sb_byte(u64 base, u64 idx) -> u8 {
    u8* p = (u8*)sb_ptr(base);
    return(p[idx]);
}

// u64 element dynbuf, same [ptr,len,cap] layout but len/cap in elements.
fn ub_new() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(8192);
    if (b == null || p == null) { return(0); }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 1024);
    return((u64)b);
}

fn ub_push(u64 base, u64 v) {
    u64 len = load_u64_at((u8*)base, 1);
    u64 cap = load_u64_at((u8*)base, 2);
    u8* p = (u8*)load_u64_at((u8*)base, 0);
    if (len + 1 > cap) {
        u64 ncap = cap * 2;
        u8* nb = malloc(ncap * 8);
        if (nb == null) { return; }
        memcpy(nb, p, len * 8);
        mfree(p);
        p = nb;
        store_u64_at((u8*)base, 0, (u64)p);
        store_u64_at((u8*)base, 2, ncap);
    }
    store_u64_at(p, len, v);
    store_u64_at((u8*)base, 1, len + 1);
}

fn ub_at(u64 base, u64 idx) -> u64 {
    return(load_u64_at((u8*)load_u64_at((u8*)base, 0), idx));
}

fn ub_len(u64 base) -> u64 {
    return(load_u64_at((u8*)base, 1));
}

// ---------- shell scanner + token/part stores ----------
sect.sh
    u64 in_ptr = 0;
    u64 in_len = 0;
    u64 in_pos = 0;
    u64 tok_kind = 0;
    u64 tok_cap = 0;
    u64 tok_len = 0;
    u64 tok_a = 0;
    u64 tok_b = 0;
    u64 tok_c = 0;
    u64 w_first = 0;
    u64 w_cap = 0;
    u64 w_len = 0;
    u64 w_np = 0;
    u64 p_kind = 0;
    u64 p_cap = 0;
    u64 p_len = 0;
    u64 p_count = 0;
    u64 top_count = 0;
    u64 dq_depth = 0;
    u64 topl_ptr = 0;
    u64 topl_cap = 0;
    u64 topl_len = 0;
    u64 p_ptr = 0;
    u64 p_sub1 = 0;
    u64 p_sub2 = 0;
    u64 p_opk = 0;
    u64 p_s1 = 0;
    u64 p_slen1 = 0;
    u64 p_s2 = 0;
    u64 p_slen2 = 0;
    u64 p_flag = 0;
    u64 p_char = 0;
    u64 ops[25];
    u64 ops_ready = 0;
    u64 hd_strip = 0;
    u64 hd_ptr = 0;
    u64 hd_len = 0;
    u64 hd_cap = 0;
    u64 hd_n = 0;
    u64 cur_word_first = 0;
    u64 hd_tmp_ptr = 0;
    u64 hd_tmp_len = 0;
    u64 pe_name = 0;
    u64 pe_namelen = 0;
    u64 pe_opk = 0;
    u64 pe_s1 = 0;
    u64 pe_slen1 = 0;
    u64 pe_s2 = 0;
    u64 pe_slen2 = 0;
    u64 pe_flag = 0;
    u64 pe_char = 0;
    u64 sr_pat = 0;
    u64 sr_patlen = 0;
    u64 sr_rep = 0;
    u64 sr_replen = 0;
    u64 c_kind = 0;
    u64 c_a = 0;
    u64 c_b = 0;
    u64 c_c = 0;
    u64 c_d = 0;
    u64 c_e = 0;
    u64 c_f = 0;
    u64 c_g = 0;
    u64 c_h = 0;
    u64 c_i = 0;
    u64 c_len = 0;
    u64 c_cap = 0;
    u64 wl_ptr = 0;
    u64 wl_cap = 0;
    u64 wl_len = 0;
    u64 cl_ptr = 0;
    u64 cl_cap = 0;
    u64 cl_len = 0;
    u64 lp_cmd = 0;
    u64 lp_opptr = 0;
    u64 lp_oplen = 0;
    u64 lp_cap = 0;
    u64 lp_len = 0;
    u64 asg_kind = 0;
    u64 asg_np = 0;
    u64 asg_nl = 0;
    u64 asg_w = 0;
    u64 asg_wc = 0;
    u64 asg_cap = 0;
    u64 asg_len = 0;
    u64 r_kind = 0;
    u64 r_fdhas = 0;
    u64 r_fd = 0;
    u64 r_word = 0;
    u64 r_strip = 0;
    u64 r_quoted = 0;
    u64 r_body = 0;
    u64 r_bodylen = 0;
    u64 r_cap = 0;
    u64 r_len = 0;
    u64 arm_pf = 0;
    u64 arm_pc = 0;
    u64 arm_cmd = 0;
    u64 arm_sep = 0;
    u64 arm_cap = 0;
    u64 arm_len = 0;
    u64 ce_kind = 0;
    u64 ce_a = 0;
    u64 ce_b = 0;
    u64 ce_op = 0;
    u64 ce_oplen = 0;
    u64 ce_w1 = 0;
    u64 ce_w2 = 0;
    u64 ce_cap = 0;
    u64 ce_len = 0;
    u64 p_pos = 0;
    u64 p_err = 0;
    u64 p_errptr = 0;
    u64 aw_found = 0;
    u64 aw_kind = 0;
    u64 aw_name = 0;
    u64 aw_namelen = 0;
    u64 aw_value = 0;
    u64 ew_ptr = 0;
    u64 ew_len = 0;
    u64 sl_ptr = 0;
    u64 sl_len = 0;
    u64 sl_cap = 0;
    u64 sl_n = 0;
    u64 dump_sb = 0;
    u64 pa_offset = 0;
    u64 lh_found = 0;
    u64 lh_ptr = 0;
    u64 lh_len = 0;
    u64 as_found = 0;
    u64 as_base = 0;
    u64 as_baselen = 0;
    u64 as_idx = 0;
    u64 as_idxlen = 0;
    u64 ea_ub = 0;
    u64 ea_next = 0;
    u64 an_ok = 0;
    u64 an_val = 0;
    u64 at_kind = 0;
    u64 at_val = 0;
    u64 at_np = 0;
    u64 at_nl = 0;
    u64 at_cap = 0;
    u64 at_len = 0;
    u64 ar_pos = 0;
    u64 av_has = 0;
    u64 av_ptr = 0;
    u64 av_len = 0;
    u64 ae_ok = 0;
    u64 ae_val = 0;
    u8 lt_tab[256];
    u64 lt_ready = 0;
    u64 c_j = 0;
    u64 tk_kind_s = 0;
    u64 tk_a_s = 0;
    u64 tk_b_s = 0;
    u64 tk_c_s = 0;
    u64 m_vars = 0;
    u64 m_exported = 0;
    u64 m_namerefs = 0;
    u64 m_attrs = 0;
    u64 m_assoc = 0;
    u64 m_assoc_names = 0;
    u64 m_arrlen = 0;
    u64 m_shopt = 0;
    u64 m_readonly = 0;
    u64 pos_ptr = 0;
    u64 pos_len = 0;
    u64 pos_n = 0;
    u64 pos_cap = 0;
    u64 loc_maps = 0;
    u64 loc_depth = 0;
    u64 loc_cap = 0;
    u64 fn_ptr = 0;
    u64 fn_len = 0;
    u64 fn_n = 0;
    u64 fn_cap = 0;
    u64 mf_found = 0;
    u64 mf_slot = 0;
    u64 gm_found = 0;
    u64 gm_vptr = 0;
    u64 gm_vlen = 0;
    u64 vg_found = 0;
    u64 vg_ptr = 0;
    u64 vg_len = 0;
    u64 v_status = 0;
    u64 v_lastbg = 0;
    u64 v_pid = 0;
    u64 v_nounset = 0;
    u64 v_globerr = 0;
    u64 v_argv0 = 0;
    u64 v_argv0len = 0;
    u64 opt_e = 0;
    u64 opt_u = 0;
    u64 opt_x = 0;
    u64 opt_f = 0;
    u64 opt_E = 0;
    u64 opt_p = 0;
    u64 tok_base = 0;
    u64 m_alias = 0;
    u64 m_funcs = 0;
    u64 m_traps = 0;
    u64 opt_n = 0;
    u64 opt_C = 0;
    u64 v_noexec = 0;
    u64 v_noexec_stop = 0;
    u64 v_suppress = 0;
    u64 v_funcdepth = 0;
    u64 v_loopdepth = 0;
    u64 flb_ub = 0;
    u64 job_pids = 0;
    u64 job_next = 0;
    u64 ps_ub = 0;
    u64 cs_found = 0;
    u64 cs_data = 0;
    u64 cs_datalen = 0;
    u64 exec_errno = 0;
    u64 exec_cand = 0;
    u64 exec_candlen = 0;
    u64 oe_errno = 0;
    u64 aa_vptr = 0;
    u64 aa_vlen = 0;
    u64 st_found = 0;
    u64 soc_char = 0;
    u64 pipe_simple = 0;
    u64 pf_off = 0;
    u64 pf_left = 0;
    u64 pf_zero = 0;
    u64 pf_isnan = 0;
    u64 pf_isinf = 0;
    u64 jobtab = 0;
    u64 trap_exit_done = 0;
    u64 trap_g_debug = 0;
    u64 trap_g_return = 0;
    u64 trap_g_err = 0;
    u64 trap_cmdp = 0;
    u64 trap_cmdl = 0;
    u64 sig_num = 0;
    u64 signame_p = 0;
    u64 signame_l = 0;
    u64 which_p = 0;
    u64 which_l = 0;
    u64 m_hash = 0;
    u64 m_hash_hits = 0;
    u64 dirstack_ub = 0;
    u64 ds_p = 0;
    u64 ds_l = 0;
    u64 auxv_ptr = 0;
    u64 ext_cmd_err = 0;
    u64 wr_kind = 0;
    u64 wr_code = 0;
    u64 rx_tok = 0;
    u64 rx_text = 0;
    u64 rx_caps_s = 0;
    u64 rx_caps_e = 0;
    u64 rx_caps_has = 0;
    u64 rx_cls_ranges = 0;
    u64 rx_cls_neg = 0;
    u64 rx_cls_next = 0;
    u64 rx_cls_ok = 0;
    u64 sig_pending = 0;
    u64 sig_page = 0;
    u64 lem_errp = 0;
    u64 lem_errl = 0;
    u64 lem_tmpn = 0;
    u64 lv_p = 0;
    u64 lv_l = 0;
    u64 ll_start = 0;
    u64 ll_len = 0;
    u64 tr_off = 0;
    u64 pv_p = 0;
    u64 pv_l = 0;
    u64 lem_overlay = 0;
    u64 lem_backend = 0;
    u64 lem_resolved = 0;
    u64 cap_status = 0;
    u64 cap_out = 0;
    u64 cap_err = 0;
    u64 gb_p = 0;
    u64 gb_l = 0;
    u64 lem_built = 0;
    u64 lem_rm_err = 0;
    u64 lem_resolved_p = 0;
    u64 lem_resolved_l = 0;
    u64 repl_histp = 0;
    u64 repl_histl = 0;
    u64 repl_saved_ok = 0;
    u64 repl_skip_lf = 0;
    u8 repl_saved[64];
    u64 shell_pgid = 0;
    u64 jobctl_on = 0;
EOS

fn sh_init_ops() {
    if (sh:ops_ready == 1) { return; }
    sh:ops_ready = 1;
    sh:ops[0] = (u64)"&&";
    sh:ops[1] = (u64)"||";
    sh:ops[2] = (u64)";;&";
    sh:ops[3] = (u64)";;";
    sh:ops[4] = (u64)";&";
    sh:ops[5] = (u64)"<<<";
    sh:ops[6] = (u64)"<<-";
    sh:ops[7] = (u64)">>";
    sh:ops[8] = (u64)"<<";
    sh:ops[9] = (u64)"<&";
    sh:ops[10] = (u64)">&";
    sh:ops[11] = (u64)"<>";
    sh:ops[12] = (u64)"&>>";
    sh:ops[13] = (u64)"&>";
    sh:ops[14] = (u64)"|&";
    sh:ops[15] = (u64)"&";
    sh:ops[16] = (u64)"|";
    sh:ops[17] = (u64)";";
    sh:ops[18] = (u64)"(";
    sh:ops[19] = (u64)")";
    sh:ops[20] = (u64)"<";
    sh:ops[21] = (u64)">|";
    sh:ops[22] = (u64)">";
    sh:ops[23] = (u64)"=~";
    sh:ops[24] = (u64)"!~";
}

fn peek1() -> i64 {
    u8* ip = (u8*)sh:in_ptr;
    if (sh:in_pos >= sh:in_len) { return(-1); }
    return((i64)ip[sh:in_pos]);
}

fn peek1_at(u64 off) -> i64 {
    u8* ip = (u8*)sh:in_ptr;
    if (sh:in_pos + off >= sh:in_len) { return(-1); }
    return((i64)ip[sh:in_pos + off]);
}

fn advance1() {
    sh:in_pos = sh:in_pos + 1;
}

fn starts_with_lit(u8* lit) -> u64 {
    u64 n = strlen(lit);
    u64 i = 0;
    if (sh:in_pos + n > sh:in_len) { return(0); }
    if (1) {
        u8* ip = (u8*)sh:in_ptr;
        while (i < n) {
            if (ip[sh:in_pos + i] != lit[i]) { return(0); }
            i = i + 1;
        }
    }
    return(1);
}

fn is_ws_byte(i64 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) { return(1); }
    return(0);
}

fn match_op_idx() -> i64 {
    u64 i = 0;
    sh_init_ops();
    while (i < 25) {
        u8* op = (u8*)sh:ops[i];
        if (starts_with_lit(op) == 1) { return((i64)i); }
        i = i + 1;
    }
    return(-1);
}

fn op_len_of(u64 idx) -> u64 {
    return(strlen((u8*)sh:ops[idx]));
}

fn is_redir_op(u8* op) -> u64 {
    if (strcmp(op, "<<<") == 0) { return(1); }
    if (strcmp(op, "<") == 0) { return(1); }
    if (strcmp(op, ">") == 0) { return(1); }
    if (strcmp(op, ">|") == 0) { return(1); }
    if (strcmp(op, ">>") == 0) { return(1); }
    if (strcmp(op, "<<-") == 0) { return(1); }
    if (strcmp(op, "<<") == 0) { return(1); }
    if (strcmp(op, "<&") == 0) { return(1); }
    if (strcmp(op, ">&") == 0) { return(1); }
    if (strcmp(op, "<>") == 0) { return(1); }
    if (strcmp(op, "&>") == 0) { return(1); }
    if (strcmp(op, "&>>") == 0) { return(1); }
    return(0);
}

// ---------- token/part storage ----------
fn tok_reserve(u64 need) {
    if (need <= sh:tok_cap) { return; }
    sh:tok_kind = grow_u64arr(sh:tok_kind, sh:tok_cap, need);
    sh:tok_a = grow_u64arr(sh:tok_a, sh:tok_cap, need);
    sh:tok_b = grow_u64arr(sh:tok_b, sh:tok_cap, need);
    sh:tok_c = grow_u64arr(sh:tok_c, sh:tok_cap, need);
    if (sh:tok_cap == 0) { sh:tok_cap = 1024; }
    while (sh:tok_cap < need) { sh:tok_cap = sh:tok_cap * 2; }
}

fn tok_push(u64 kind, u64 a, u64 b, u64 c) {
    tok_reserve(sh:tok_len + 1);
    store_u64_at((u8*)sh:tok_kind, sh:tok_len, kind);
    store_u64_at((u8*)sh:tok_a, sh:tok_len, a);
    store_u64_at((u8*)sh:tok_b, sh:tok_len, b);
    store_u64_at((u8*)sh:tok_c, sh:tok_len, c);
    sh:tok_len = sh:tok_len + 1;
}

fn word_new() -> u64 {
    u64 id = sh:w_len;
    sh:w_first = grow_u64arr(sh:w_first, sh:w_cap, id + 1);
    sh:w_np = grow_u64arr(sh:w_np, sh:w_cap, id + 1);
    if (sh:w_cap == 0) { sh:w_cap = 1024; }
    while (sh:w_cap < id + 1) { sh:w_cap = sh:w_cap * 2; }
    store_u64_at((u8*)sh:w_first, id, sh:topl_len);
    store_u64_at((u8*)sh:w_np, id, 0);
    sh:w_len = id + 1;
    sh:cur_word_first = sh:p_count;
    sh:top_count = 0;
    return(id);
}

fn word_finish(u64 id) {
    store_u64_at((u8*)sh:w_np, id, sh:top_count);
}

fn part_reserve(u64 need) {
    if (need <= sh:p_cap) { return; }
    sh:p_kind = grow_u64arr(sh:p_kind, sh:p_cap, need);
    sh:p_ptr = grow_u64arr(sh:p_ptr, sh:p_cap, need);
    sh:p_len = grow_u64arr(sh:p_len, sh:p_cap, need);
    sh:p_sub1 = grow_u64arr(sh:p_sub1, sh:p_cap, need);
    sh:p_sub2 = grow_u64arr(sh:p_sub2, sh:p_cap, need);
    sh:p_opk = grow_u64arr(sh:p_opk, sh:p_cap, need);
    sh:p_s1 = grow_u64arr(sh:p_s1, sh:p_cap, need);
    sh:p_slen1 = grow_u64arr(sh:p_slen1, sh:p_cap, need);
    sh:p_s2 = grow_u64arr(sh:p_s2, sh:p_cap, need);
    sh:p_slen2 = grow_u64arr(sh:p_slen2, sh:p_cap, need);
    sh:p_flag = grow_u64arr(sh:p_flag, sh:p_cap, need);
    sh:p_char = grow_u64arr(sh:p_char, sh:p_cap, need);
    if (sh:p_cap == 0) { sh:p_cap = 1024; }
    while (sh:p_cap < need) { sh:p_cap = sh:p_cap * 2; }
}

fn part_new(u64 kind, u64 ptr, u64 len) -> u64 {
    u64 id = sh:p_count;
    part_reserve(id + 1);
    store_u64_at((u8*)sh:p_kind, id, kind);
    store_u64_at((u8*)sh:p_ptr, id, ptr);
    store_u64_at((u8*)sh:p_len, id, len);
    store_u64_at((u8*)sh:p_sub1, id, 0);
    store_u64_at((u8*)sh:p_sub2, id, 0);
    store_u64_at((u8*)sh:p_opk, id, 0);
    store_u64_at((u8*)sh:p_s1, id, 0);
    store_u64_at((u8*)sh:p_slen1, id, 0);
    store_u64_at((u8*)sh:p_s2, id, 0);
    store_u64_at((u8*)sh:p_slen2, id, 0);
    store_u64_at((u8*)sh:p_flag, id, 0);
    store_u64_at((u8*)sh:p_char, id, 0);
    sh:p_count = id + 1;
    if (sh:dq_depth == 0) {
        sh:top_count = sh:top_count + 1;
        sh:topl_ptr = grow_u64arr(sh:topl_ptr, sh:topl_cap, sh:topl_len + 1);
        if (sh:topl_cap == 0) { sh:topl_cap = 1024; }
        while (sh:topl_cap < sh:topl_len + 1) { sh:topl_cap = sh:topl_cap * 2; }
        store_u64_at((u8*)sh:topl_ptr, sh:topl_len, id);
        sh:topl_len = sh:topl_len + 1;
    }
    return(id);
}

fn part_dup_new(u64 kind, u64 sbb) -> u64 {
    u64 ptr = dup_bytes(sb_ptr(sbb), sb_len(sbb));
    return(part_new(kind, ptr, sb_len(sbb)));
}

// ---------- raw readers (append to sbb) ----------
fn rd_backslash_cont(u64 sbb) {
    // After consuming '\\': line continuation drops, else keep both chars.
    i64 x = peek1();
    if (x < 0) { return; }
    if (x == 10) {
        advance1();
        return;
    }
    if (x == 13) {
        advance1();
        if (peek1() == 10) { advance1(); }
        return;
    }
    advance1();
    sb_putc(sbb, 92);
    sb_putc(sbb, (u8)x);
}

fn rd_backtick(u64 sbb) {
    // Current char is '`' (consumed by caller logic in Rust: cs.next() first).
    sb_puts(sbb, "$(");
    while (1) {
        i64 x = peek1();
        if (x < 0) { break; }
        if (x == 92) {
            advance1();
            rd_backslash_cont(sbb);
            continue;
        }
        if (x == 96) {
            advance1();
            break;
        }
        sb_putc(sbb, (u8)x);
        advance1();
    }
    sb_putc(sbb, 41);
}

fn rd_raw_squote(u64 sbb) {
    advance1();
    sb_putc(sbb, 39);
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 39) {
            advance1();
            sb_putc(sbb, 39);
            break;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
}

fn rd_raw_dquote(u64 sbb) {
    advance1();
    sb_putc(sbb, 34);
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 92) {
            advance1();
            rd_backslash_cont(sbb);
            continue;
        }
        if (c == 34) {
            advance1();
            sb_putc(sbb, 34);
            break;
        }
        if (c == 36) {
            advance1();
            sb_putc(sbb, 36);
            if (peek1() == 40) { rd_dollar_paren(sbb); }
            else if (peek1() == 123) { rd_dollar_brace(sbb); }
            continue;
        }
        if (c == 96) {
            advance1();
            rd_backtick(sbb);
            continue;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
}

fn rd_dollar_paren(u64 sbb) {
    advance1();
    sb_putc(sbb, 40);
    if (peek1() == 40) {
        u64 depth = 2;
        advance1();
        sb_putc(sbb, 40);
        while (1) {
            i64 c = peek1();
            if (c < 0) { break; }
            advance1();
            sb_putc(sbb, (u8)c);
            if (c == 40) { depth = depth + 1; }
            if (c == 41) {
                depth = depth - 1;
                if (depth == 0) { break; }
            }
        }
        return;
    }
    if (1) {
        u64 depth = 1;
        while (1) {
            i64 c = peek1();
            if (c < 0) { break; }
            if (c == 39) {
                rd_raw_squote(sbb);
                continue;
            }
            if (c == 34) {
                rd_raw_dquote(sbb);
                continue;
            }
            if (c == 92) {
                advance1();
                sb_putc(sbb, 92);
                if (peek1() >= 0) {
                    sb_putc(sbb, (u8)peek1());
                    advance1();
                }
                continue;
            }
            if (c == 36) {
                advance1();
                sb_putc(sbb, 36);
                if (peek1() == 40) { rd_dollar_paren(sbb); }
                else if (peek1() == 123) { rd_dollar_brace(sbb); }
                continue;
            }
            if (c == 40) {
                advance1();
                sb_putc(sbb, 40);
                depth = depth + 1;
                continue;
            }
            if (c == 41) {
                advance1();
                sb_putc(sbb, 41);
                depth = depth - 1;
                if (depth == 0) { break; }
                continue;
            }
            sb_putc(sbb, (u8)c);
            advance1();
        }
    }
}

fn rd_dollar_brace(u64 sbb) {
    u64 depth = 1;
    advance1();
    sb_putc(sbb, 123);
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 39) {
            rd_raw_squote(sbb);
            continue;
        }
        if (c == 34) {
            rd_raw_dquote(sbb);
            continue;
        }
        if (c == 92) {
            advance1();
            sb_putc(sbb, 92);
            if (peek1() >= 0) {
                sb_putc(sbb, (u8)peek1());
                advance1();
            }
            continue;
        }
        if (c == 36) {
            advance1();
            sb_putc(sbb, 36);
            if (peek1() == 40) { rd_dollar_paren(sbb); }
            else if (peek1() == 123) { rd_dollar_brace(sbb); }
            continue;
        }
        if (c == 123) {
            advance1();
            sb_putc(sbb, 123);
            depth = depth + 1;
            continue;
        }
        if (c == 125) {
            advance1();
            sb_putc(sbb, 125);
            depth = depth - 1;
            if (depth == 0) { break; }
            continue;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
}

fn rd_extglob(u64 sbb) {
    i64 c = peek1();
    if (c >= 0) {
        sb_putc(sbb, (u8)c);
        advance1();
    }
    if (peek1() == 40) {
        u64 depth = 1;
        advance1();
        sb_putc(sbb, 40);
        while (1) {
            i64 x = peek1();
            if (x < 0) { break; }
            advance1();
            sb_putc(sbb, (u8)x);
            if (x == 40) { depth = depth + 1; }
            if (x == 41) {
                depth = depth - 1;
                if (depth == 0) { break; }
            }
        }
    }
}

fn rd_raw_procsub(u64 sbb) {
    i64 first = peek1();
    u64 depth = 1;
    u64 in_s = 0;
    u64 in_d = 0;
    if (first >= 0) {
        sb_putc(sbb, (u8)first);
        advance1();
    }
    if (peek1() >= 0) {
        sb_putc(sbb, (u8)peek1());
        advance1();
    }
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        advance1();
        sb_putc(sbb, (u8)c);
        if (in_s == 1) {
            if (c == 39) { in_s = 0; }
            continue;
        }
        if (in_d == 1) {
            if (c == 34) { in_d = 0; }
            continue;
        }
        if (c == 39) { in_s = 1; }
        else if (c == 34) { in_d = 1; }
        else if (c == 40) { depth = depth + 1; }
        else if (c == 41) {
            depth = depth - 1;
            if (depth == 0) { break; }
        }
    }
}

fn starts_with_procsub() -> u64 {
    if (starts_with_lit("<(") == 1) { return(1); }
    if (starts_with_lit(">(") == 1) { return(1); }
    return(0);
}

fn all_ascii_digits(u64 ptr, u64 len) -> u64 {
    u8* sp = (u8*)ptr;
    u64 i = 0;
    if (len == 0) { return(0); }
    while (i < len) {
        u8 c = sp[i];
        if (c < 48 || c > 57) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn read_word() -> u64 {
    u64 sbb = sb_new();
    while (1) {
        i64 c = peek1();
        u64 cur_len = 0;
        if (c < 0) { break; }
        if (is_ws_byte(c) == 1) { break; }
        cur_len = sb_len(sbb);
        if (cur_len == 0 && c == 35) { break; }
        if (c == 60 || c == 62) {
            if (peek1_at(1) == 40) {
                if (cur_len != 0 && all_ascii_digits(sb_ptr(sbb), cur_len) == 1) { break; }
                rd_raw_procsub(sbb);
                continue;
            }
        }
        if ((c == 64 || c == 33 || c == 43 || c == 63 || c == 42) && peek1_at(1) == 40) {
            rd_extglob(sbb);
            continue;
        }
        if (match_op_idx() >= 0) { break; }
        if (c == 92) {
            advance1();
            rd_backslash_cont(sbb);
            continue;
        }
        if (c == 39) {
            rd_raw_squote(sbb);
            continue;
        }
        if (c == 34) {
            rd_raw_dquote(sbb);
            continue;
        }
        if (c == 96) {
            advance1();
            rd_backtick(sbb);
            continue;
        }
        if (c == 36) {
            advance1();
            sb_putc(sbb, 36);
            if (peek1() == 40) { rd_dollar_paren(sbb); }
            else if (peek1() == 123) { rd_dollar_brace(sbb); }
            continue;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
    return(sbb);
}

fn read_raw_arith_command(u64 sbb) {
    u64 depth = 2;
    advance1();
    sb_putc(sbb, 40);
    advance1();
    sb_putc(sbb, 40);
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        advance1();
        sb_putc(sbb, (u8)c);
        if (c == 40) { depth = depth + 1; }
        if (c == 41) {
            depth = depth - 1;
            if (depth == 0) { break; }
        }
    }
}

// ---------- heredocs ----------
fn parse_heredoc_delim(u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    sh:hd_tmp_ptr = ptr;
    sh:hd_tmp_len = len;
    if (len >= 2 && s[0] == 39 && s[len - 1] == 39) {
        sh:hd_tmp_ptr = ptr + 1;
        sh:hd_tmp_len = len - 2;
    } else if (len >= 2 && s[0] == 34 && s[len - 1] == 34) {
        sh:hd_tmp_ptr = ptr + 1;
        sh:hd_tmp_len = len - 2;
    }
}

fn hd_push(u64 strip, u64 dptr, u64 dlen) {
    u64 id = sh:hd_n;
    sh:hd_strip = grow_u64arr(sh:hd_strip, sh:hd_cap, id + 1);
    sh:hd_ptr = grow_u64arr(sh:hd_ptr, sh:hd_cap, id + 1);
    sh:hd_len = grow_u64arr(sh:hd_len, sh:hd_cap, id + 1);
    if (sh:hd_cap == 0) { sh:hd_cap = 16; }
    while (sh:hd_cap < id + 1) { sh:hd_cap = sh:hd_cap * 2; }
    store_u64_at((u8*)sh:hd_strip, id, strip);
    store_u64_at((u8*)sh:hd_ptr, id, dup_bytes(dptr, dlen));
    store_u64_at((u8*)sh:hd_len, id, dlen);
    sh:hd_n = id + 1;
}

fn read_heredoc_body(u64 dptr, u64 dlen, u64 strip) -> u64 {
    u64 body = sb_new();
    u64 line = sb_new();
    while (1) {
        u64 ended = 0;
        u64 eff_start = 0;
        u64 eff_len = 0;
        store_u64_at((u8*)line, 1, 0);
        while (1) {
            i64 c = peek1();
            if (c < 0) { break; }
            advance1();
            if (c == 10) {
                ended = 1;
                break;
            }
            sb_putc(line, (u8)c);
        }
        if (sb_len(line) > 0 && sb_byte(line, sb_len(line) - 1) == 13) {
            store_u64_at((u8*)line, 1, sb_len(line) - 1);
        }
        eff_start = 0;
        if (strip == 1) {
            while (eff_start < sb_len(line) && sb_byte(line, eff_start) == 9) {
                eff_start = eff_start + 1;
            }
        }
        eff_len = sb_len(line) - eff_start;
        if (eff_len == dlen && memcmp((u8*)sb_ptr(line) + eff_start, (u8*)dptr, dlen) == 0) {
            break;
        }
        sb_putn(body, sb_ptr(line) + eff_start, eff_len);
        sb_putc(body, 10);
        if (ended == 0) { break; }
    }
    return(body);
}

// ---------- word part readers (operate on current scanner range) ----------
fn sb_put_cp(u64 sbb, u64 cp) {
    if (cp < 128) {
        sb_putc(sbb, (u8)cp);
    } else if (cp < 2048) {
        sb_putc(sbb, (u8)(192 | (cp >> 6)));
        sb_putc(sbb, (u8)(128 | (cp & 63)));
    } else if (cp < 65536) {
        sb_putc(sbb, (u8)(224 | (cp >> 12)));
        sb_putc(sbb, (u8)(128 | ((cp >> 6) & 63)));
        sb_putc(sbb, (u8)(128 | (cp & 63)));
    } else {
        sb_putc(sbb, (u8)(240 | (cp >> 18)));
        sb_putc(sbb, (u8)(128 | ((cp >> 12) & 63)));
        sb_putc(sbb, (u8)(128 | ((cp >> 6) & 63)));
        sb_putc(sbb, (u8)(128 | (cp & 63)));
    }
}

fn hex_val(i64 c) -> i64 {
    if (c >= 48 && c <= 57) { return(c - 48); }
    if (c >= 97 && c <= 102) { return(c - 87); }
    if (c >= 65 && c <= 70) { return(c - 55); }
    return(-1);
}

fn pw_lit(u64 cond) {
    u64 sbb = sb_new();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 39 || c == 34 || c == 36 || c == 96) { break; }
        if (c == 92) {
            advance1();
            c = peek1();
            if (c < 0) { break; }
            if (c == 10) {
                advance1();
                continue;
            }
            if (c == 13) {
                advance1();
                if (peek1() == 10) { advance1(); }
                continue;
            }
            advance1();
            if (cond == 1) { sb_putc(sbb, 92); }
            sb_putc(sbb, (u8)c);
            continue;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
    if (sb_len(sbb) == 0 && cond == 0) {
        i64 c = peek1();
        if (c >= 0) {
            sb_putc(sbb, (u8)c);
            advance1();
        }
    }
    part_dup_new(0, sbb);
}

fn pw_squote() {
    u64 sbb = sb_new();
    advance1();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 39) {
            advance1();
            break;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
    part_dup_new(1, sbb);
}

fn pw_ansi_c() {
    u64 sbb = sb_new();
    advance1();
    advance1();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        advance1();
        if (c == 39) { break; }
        if (c != 92) {
            sb_putc(sbb, (u8)c);
            continue;
        }
        c = peek1();
        if (c < 0) { break; }
        advance1();
        if (c == 97) {
            sb_putc(sbb, 7);
        } else if (c == 98) {
            sb_putc(sbb, 8);
        } else if (c == 101 || c == 69) {
            sb_putc(sbb, 27);
        } else if (c == 102) {
            sb_putc(sbb, 12);
        } else if (c == 110) {
            sb_putc(sbb, 10);
        } else if (c == 114) {
            sb_putc(sbb, 13);
        } else if (c == 116) {
            sb_putc(sbb, 9);
        } else if (c == 118) {
            sb_putc(sbb, 11);
        } else if (c == 92 || c == 39 || c == 34) {
            sb_putc(sbb, (u8)c);
        } else if (c == 10) {
            // line continuation: drop
        } else if (c >= 48 && c <= 55) {
            u64 val = (u64)(c - 48);
            u64 ndig = 1;
            while (ndig < 3) {
                i64 d = peek1();
                if (d >= 48 && d <= 55) {
                    val = val * 8 + (u64)(d - 48);
                    advance1();
                    ndig = ndig + 1;
                } else {
                    break;
                }
            }
            if (val <= 255) {
                sb_put_cp(sbb, val);
            }
        } else if (c == 120) {
            u64 val = 0;
            u64 ndig = 0;
            u64 ok = 0;
            while (ndig < 2) {
                i64 hv = hex_val(peek1());
                if (hv < 0) { break; }
                val = val * 16 + (u64)hv;
                advance1();
                ndig = ndig + 1;
                ok = 1;
            }
            if (ok == 1) {
                sb_put_cp(sbb, val);
            }
        } else if (c == 117 || c == 85) {
            u64 want = 4;
            u64 val = 0;
            u64 ndig = 0;
            u64 ok = 0;
            if (c == 85) { want = 8; }
            while (ndig < want) {
                i64 hv = hex_val(peek1());
                if (hv < 0) { break; }
                val = val * 16 + (u64)hv;
                advance1();
                ndig = ndig + 1;
                ok = 1;
            }
            if (ok == 1 && val <= 1114111 && (val < 55296 || val > 57343)) {
                sb_put_cp(sbb, val);
            }
        } else {
            sb_putc(sbb, 92);
            sb_putc(sbb, (u8)c);
        }
    }
    part_dup_new(1, sbb);
}

fn pw_dquote() {
    u64 sbx = 0;
    u64 pid = part_new(2, 0, 0);
    u64 first_child = sh:p_count;
    sh:dq_depth = 1;
    advance1();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 34) {
            advance1();
            break;
        }
        if (c == 92) {
            advance1();
            c = peek1();
            if (c >= 0) {
                advance1();
                if (c == 34 || c == 92 || c == 96 || c == 36) {
                    u64 sbb = sb_new();
                    sb_putc(sbb, (u8)c);
                    part_dup_new(0, sbb);
                } else if (c == 10) {
                    // dropped
                } else {
                    u64 sbb = sb_new();
                    sb_putc(sbb, 92);
                    part_dup_new(0, sbb);
                    u64 sb2 = sb_new();
                    sb_putc(sb2, (u8)c);
                    part_dup_new(0, sb2);
                }
            }
            continue;
        }
        if (c == 36) {
            pw_dollar();
            continue;
        }
        if (c == 96) {
            u64 sbb = sb_new();
            advance1();
            while (1) {
                i64 x = peek1();
                if (x < 0) { break; }
                if (x == 96) {
                    advance1();
                    break;
                }
                sb_putc(sbb, (u8)x);
                advance1();
            }
            part_dup_new(5, sbb);
            continue;
        }
        sbx = sb_new();
        sb_putc(sbx, (u8)c);
        advance1();
        part_dup_new(0, sbx);
    }
    sh:dq_depth = 0;
    store_u64_at((u8*)sh:p_sub1, pid, first_child);
    store_u64_at((u8*)sh:p_sub2, pid, sh:p_count - first_child);
}

fn pw_tilde() {
    u64 sbb = sb_new();
    advance1();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (is_ws_byte(c) == 1 || c == 47 || c == 58) { break; }
        sb_putc(sbb, (u8)c);
        advance1();
    }
    part_dup_new(3, sbb);
}

fn rd_command_substitution() -> u64 {
    u64 sbb = sb_new();
    u64 depth = 1;
    advance1();
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        if (c == 39) {
            rd_raw_squote(sbb);
            continue;
        }
        if (c == 34) {
            rd_raw_dquote(sbb);
            continue;
        }
        if (c == 92) {
            advance1();
            if (peek1() == 10) {
                advance1();
                continue;
            }
            if (peek1() == 13) {
                advance1();
                if (peek1() == 10) { advance1(); }
                continue;
            }
            if (peek1() >= 0) {
                sb_putc(sbb, 92);
                sb_putc(sbb, (u8)peek1());
                advance1();
            }
            continue;
        }
        if (c == 96) {
            advance1();
            rd_backtick(sbb);
            continue;
        }
        if (c == 36) {
            advance1();
            sb_putc(sbb, 36);
            if (peek1() == 40) {
                sb_putc(sbb, 40);
                u64 inner = rd_command_substitution();
                sb_putn(sbb, sb_ptr(inner), sb_len(inner));
                sb_putc(sbb, 41);
            } else if (peek1() == 123) {
                rd_dollar_brace(sbb);
            }
            continue;
        }
        if (c == 40) {
            advance1();
            sb_putc(sbb, 40);
            depth = depth + 1;
            continue;
        }
        if (c == 41) {
            advance1();
            depth = depth - 1;
            if (depth == 0) { break; }
            sb_putc(sbb, 41);
            continue;
        }
        sb_putc(sbb, (u8)c);
        advance1();
    }
    return(sbb);
}

fn rd_braced_param() -> u64 {
    u64 sbb = sb_new();
    u64 brace_depth = 0;
    u64 paren_depth = 0;
    u64 quote = 0;
    u64 escaped = 0;
    while (1) {
        i64 c = peek1();
        if (c < 0) { break; }
        advance1();
        if (quote != 0) {
            sb_putc(sbb, (u8)c);
            if (escaped == 1) {
                escaped = 0;
            } else if (c == 92 && quote == 34) {
                escaped = 1;
            } else if ((u64)c == quote) {
                quote = 0;
            }
            continue;
        }
        if (c == 92) {
            sb_putc(sbb, 92);
            if (peek1() >= 0) {
                sb_putc(sbb, (u8)peek1());
                advance1();
            }
            continue;
        }
        if (c == 39 || c == 34) {
            quote = (u64)c;
            sb_putc(sbb, (u8)c);
            continue;
        }
        if (c == 36) {
            sb_putc(sbb, 36);
            if (peek1() == 123) {
                advance1();
                sb_putc(sbb, 123);
                brace_depth = brace_depth + 1;
            } else if (peek1() == 40) {
                advance1();
                sb_putc(sbb, 40);
                paren_depth = paren_depth + 1;
            }
            continue;
        }
        if (c == 125) {
            if (brace_depth == 0 && paren_depth == 0) { break; }
            sb_putc(sbb, 125);
            if (brace_depth > 0) { brace_depth = brace_depth - 1; }
            continue;
        }
        if (c == 41 && paren_depth > 0) {
            paren_depth = paren_depth - 1;
        }
        sb_putc(sbb, (u8)c);
    }
    return(sbb);
}

// ParamOp kinds: 1 Def 2 Assign 3 Err 4 Alt 5 Len 6 Off 7 OffLen
// 8 RemSF 9 RemLF 10 RemSB 11 RemLB 12 Replace 13 ReplacePrefix
// 14 ReplaceSuffix 15 UpperFirst 16 UpperAll 17 LowerFirst 18 LowerAll
// 19 Indirect 20 Indices 21 PrefixNames 22 Transform
fn pe_set_op(u64 kind, u64 s1, u64 sl1, u64 s2, u64 sl2, u64 flag, u64 ch) {
    sh:pe_opk = kind;
    sh:pe_s1 = s1;
    sh:pe_slen1 = sl1;
    sh:pe_s2 = s2;
    sh:pe_slen2 = sl2;
    sh:pe_flag = flag;
    sh:pe_char = ch;
}

fn split_replace_parts(u64 ptr, u64 len) {
    u64 pat = sb_new();
    u64 rep = sb_new();
    u64 in_rep = 0;
    u64* cur = pat*adr;
    u64 i = 0;
    u8* s = (u8*)ptr;
    while (i < len) {
        u8 c = s[i];
        if (c == 92) {
            if (i + 1 < len) {
                u8 x = s[i + 1];
                sb_putc(cur[0], x);
                i = i + 2;
                continue;
            }
            sb_putc(cur[0], 92);
            i = i + 1;
            continue;
        }
        if (c == 47 && in_rep == 0) {
            in_rep = 1;
            cur = rep*adr;
            i = i + 1;
            continue;
        }
        sb_putc(cur[0], c);
        i = i + 1;
    }
    sh:sr_pat = dup_bytes(sb_ptr(pat), sb_len(pat));
    sh:sr_patlen = sb_len(pat);
    sh:sr_rep = dup_bytes(sb_ptr(rep), sb_len(rep));
    sh:sr_replen = sb_len(rep);
}

fn parse_param_expansion(u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 bracket = 0;
    u64 idx = 0;
    u64 op_char = 0;
    u64 rest_off = 0;
    u64 rest_len = 0;
    sh:pe_name = ptr;
    sh:pe_namelen = len;
    sh:pe_opk = 0;
    sh:pe_s1 = 0;
    sh:pe_slen1 = 0;
    sh:pe_s2 = 0;
    sh:pe_slen2 = 0;
    sh:pe_flag = 0;
    sh:pe_char = 0;
    if (len > 0 && s[0] == 35) {
        sh:pe_name = ptr + 1;
        sh:pe_namelen = len - 1;
        pe_set_op(5, 0, 0, 0, 0, 0, 0);
        return;
    }
    if (len > 0 && s[0] == 33) {
        u64 rlen = len - 1;
        if (rlen >= 3 && ((s[len - 3] == 91 && s[len - 2] == 64 && s[len - 1] == 93) || (s[len - 3] == 91 && s[len - 2] == 42 && s[len - 1] == 93))) {
            sh:pe_name = ptr + 1;
            sh:pe_namelen = rlen - 3;
            pe_set_op(20, 0, 0, 0, 0, 0, 0);
            return;
        }
        if (rlen >= 1 && s[len - 1] == 42) {
            sh:pe_name = ptr + 1;
            sh:pe_namelen = rlen - 1;
            pe_set_op(21, 0, 0, 0, 0, 0, 42);
            return;
        }
        if (rlen >= 1 && s[len - 1] == 64) {
            sh:pe_name = ptr + 1;
            sh:pe_namelen = rlen - 1;
            pe_set_op(21, 0, 0, 0, 0, 0, 64);
            return;
        }
        sh:pe_name = ptr + 1;
        sh:pe_namelen = rlen;
        pe_set_op(19, 0, 0, 0, 0, 0, 0);
        return;
    }
    idx = 0;
    bracket = 0;
    while (idx < len) {
        u8 c = s[idx];
        if (c == 91 && idx > 0) {
            bracket = 1;
            idx = idx + 1;
            continue;
        }
        if (bracket == 1) {
            if (c == 93) { bracket = 0; }
            idx = idx + 1;
            continue;
        }
        if (idx > 0 && (c == 58 || c == 45 || c == 61 || c == 63 || c == 43 || c == 35 || c == 37 || c == 47 || c == 94 || c == 44 || c == 64)) {
            break;
        }
        idx = idx + 1;
    }
    sh:pe_name = ptr;
    sh:pe_namelen = idx;
    if (idx >= len) { return; }
    op_char = (u64)s[idx];
    rest_off = idx + 1;
    rest_len = len - rest_off;
    if (op_char == 58) {
        if (rest_len == 0) {
            pe_set_op(6, dup_bytes(ptr + rest_off, 0), 0, 0, 0, 0, 0);
            return;
        }
        if (1) {
            u8 op2 = s[rest_off];
            u64 tail_off = rest_off + 1;
            u64 tail_len = rest_len - 1;
            if (op2 == 45) {
                pe_set_op(1, dup_bytes(ptr + tail_off, tail_len), tail_len, 0, 0, 1, 0);
                return;
            }
            if (op2 == 61) {
                pe_set_op(2, dup_bytes(ptr + tail_off, tail_len), tail_len, 0, 0, 1, 0);
                return;
            }
            if (op2 == 63) {
                pe_set_op(3, dup_bytes(ptr + tail_off, tail_len), tail_len, 0, 0, 1, 0);
                return;
            }
            if (op2 == 43) {
                pe_set_op(4, dup_bytes(ptr + tail_off, tail_len), tail_len, 0, 0, 1, 0);
                return;
            }
            if (1) {
                u64 j = 0;
                u64 found = 0;
                while (j < rest_len) {
                    if (s[rest_off + j] == 58) {
                        found = 1;
                        break;
                    }
                    j = j + 1;
                }
                if (found == 1) {
                    pe_set_op(7, dup_bytes(ptr + rest_off, j), j, dup_bytes(ptr + rest_off + j + 1, rest_len - j - 1), rest_len - j - 1, 0, 0);
                } else {
                    pe_set_op(6, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
                }
                return;
            }
        }
    }
    if (op_char == 45) {
        pe_set_op(1, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        return;
    }
    if (op_char == 61) {
        pe_set_op(2, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        return;
    }
    if (op_char == 63) {
        pe_set_op(3, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        return;
    }
    if (op_char == 43) {
        pe_set_op(4, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        return;
    }
    if (op_char == 35) {
        if (rest_len > 0 && s[rest_off] == 35) {
            pe_set_op(9, dup_bytes(ptr + rest_off + 1, rest_len - 1), rest_len - 1, 0, 0, 0, 0);
        } else {
            pe_set_op(8, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        }
        return;
    }
    if (op_char == 37) {
        if (rest_len > 0 && s[rest_off] == 37) {
            pe_set_op(11, dup_bytes(ptr + rest_off + 1, rest_len - 1), rest_len - 1, 0, 0, 0, 0);
        } else {
            pe_set_op(10, dup_bytes(ptr + rest_off, rest_len), rest_len, 0, 0, 0, 0);
        }
        return;
    }
    if (op_char == 47) {
        u64 all = 0;
        u64 t_off = rest_off;
        u64 t_len = rest_len;
        if (t_len > 0 && s[t_off] == 47) {
            all = 1;
            t_off = t_off + 1;
            t_len = t_len - 1;
        }
        if (t_len > 0 && s[t_off] == 35) {
            split_replace_parts(ptr + t_off + 1, t_len - 1);
            pe_set_op(13, sh:sr_pat, sh:sr_patlen, sh:sr_rep, sh:sr_replen, 0, 0);
            return;
        }
        if (t_len > 0 && s[t_off] == 37) {
            split_replace_parts(ptr + t_off + 1, t_len - 1);
            pe_set_op(14, sh:sr_pat, sh:sr_patlen, sh:sr_rep, sh:sr_replen, 0, 0);
            return;
        }
        split_replace_parts(ptr + t_off, t_len);
        pe_set_op(12, sh:sr_pat, sh:sr_patlen, sh:sr_rep, sh:sr_replen, all, 0);
        return;
    }
    if (op_char == 94) {
        if (rest_len > 0 && s[rest_off] == 94) {
            pe_set_op(16, 0, 0, 0, 0, 0, 0);
        } else {
            pe_set_op(15, 0, 0, 0, 0, 0, 0);
        }
        return;
    }
    if (op_char == 44) {
        if (rest_len > 0 && s[rest_off] == 44) {
            pe_set_op(18, 0, 0, 0, 0, 0, 0);
        } else {
            pe_set_op(17, 0, 0, 0, 0, 0, 0);
        }
        return;
    }
    if (op_char == 64) {
        u64 ch = 81;
        if (rest_len > 0) { ch = (u64)s[rest_off]; }
        pe_set_op(22, 0, 0, 0, 0, 0, ch);
        return;
    }
    i = i;
}

fn pw_dollar() {
    u64 inner_sb = 0;
    advance1();
    if (peek1() == 40) {
        if (starts_with_lit("((") == 1) {
            u64 sbb = sb_new();
            u64 d = 0;
            advance1();
            advance1();
            while (peek1() >= 0) {
                i64 c = peek1();
                if (c == 40) { d = d + 1; }
                if (c == 41) {
                    if (d == 0) {
                        advance1();
                        break;
                    }
                    d = d - 1;
                }
                sb_putc(sbb, (u8)c);
                advance1();
            }
            if (peek1() == 41) { advance1(); }
            part_dup_new(6, sbb);
            return;
        }
        inner_sb = rd_command_substitution();
        part_dup_new(5, inner_sb);
        return;
    }
    if (peek1() == 123) {
        u64 pid = 0;
        u64 inner = 0;
        advance1();
        inner = rd_braced_param();
        parse_param_expansion(sb_ptr(inner), sb_len(inner));
        pid = part_new(4, dup_bytes(sh:pe_name, sh:pe_namelen), sh:pe_namelen);
        store_u64_at((u8*)sh:p_opk, pid, sh:pe_opk);
        store_u64_at((u8*)sh:p_s1, pid, sh:pe_s1);
        store_u64_at((u8*)sh:p_slen1, pid, sh:pe_slen1);
        store_u64_at((u8*)sh:p_s2, pid, sh:pe_s2);
        store_u64_at((u8*)sh:p_slen2, pid, sh:pe_slen2);
        store_u64_at((u8*)sh:p_flag, pid, sh:pe_flag);
        store_u64_at((u8*)sh:p_char, pid, sh:pe_char);
        return;
    }
    if (peek1() >= 0) {
        i64 c = peek1();
        if (c == 63 || c == 36 || c == 33 || c == 35 || c == 45 || c == 64 || c == 42 || (c >= 48 && c <= 57)) {
            u64 sbb = sb_new();
            sb_putc(sbb, (u8)c);
            advance1();
            part_dup_new(4, sbb);
            return;
        }
    }
    if (1) {
        u64 sbb = sb_new();
        while (peek1() >= 0) {
            i64 c = peek1();
            if ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c >= 128) {
                sb_putc(sbb, (u8)c);
                advance1();
            } else {
                break;
            }
        }
        if (sb_len(sbb) == 0) {
            u64 sb2 = sb_new();
            sb_putc(sb2, 36);
            part_dup_new(0, sb2);
            return;
        }
        part_dup_new(4, sbb);
    }
}

fn pw_procsub() {
    i64 kind = peek1();
    u64 depth = 1;
    u64 in_s = 0;
    u64 in_d = 0;
    u64 sbb = sb_new();
    u64 pkind = 8;
    advance1();
    advance1();
    if (kind == 60) { pkind = 7; }
    while (peek1() >= 0) {
        i64 c = peek1();
        if (in_s == 1) {
            advance1();
            sb_putc(sbb, (u8)c);
            if (c == 39) { in_s = 0; }
            continue;
        }
        if (in_d == 1) {
            if (c == 92) {
                advance1();
                sb_putc(sbb, 92);
                if (peek1() >= 0) {
                    sb_putc(sbb, (u8)peek1());
                    advance1();
                }
                continue;
            }
            advance1();
            sb_putc(sbb, (u8)c);
            if (c == 34) { in_d = 0; }
            continue;
        }
        if (c == 39) {
            advance1();
            sb_putc(sbb, 39);
            in_s = 1;
        } else if (c == 34) {
            advance1();
            sb_putc(sbb, 34);
            in_d = 1;
        } else if (c == 40) {
            advance1();
            sb_putc(sbb, 40);
            depth = depth + 1;
        } else if (c == 41) {
            advance1();
            depth = depth - 1;
            if (depth == 0) { break; }
            sb_putc(sbb, 41);
        } else {
            advance1();
            sb_putc(sbb, (u8)c);
        }
    }
    part_dup_new(pkind, sbb);
}

fn is_procsub_at() -> u64 {
    return(starts_with_procsub());
}

fn parse_word_range(u64 ptr, u64 len, u64 cond) -> u64 {
    u64 save_ptr = sh:in_ptr;
    u64 save_len = sh:in_len;
    u64 save_pos = sh:in_pos;
    u64 wid = 0;
    sh:in_ptr = ptr;
    sh:in_len = len;
    sh:in_pos = 0;
    wid = word_new();
    while (peek1() >= 0) {
        i64 c = peek1();
        if (c == 36 && peek1_at(1) == 39) {
            pw_ansi_c();
        } else if (c == 36 && peek1_at(1) == 34) {
            advance1();
            pw_dquote();
        } else if (c == 39) {
            pw_squote();
        } else if (c == 34) {
            pw_dquote();
        } else if (c == 126 && cond == 0 && sh:p_count == sh:cur_word_first) {
            pw_tilde();
        } else if (c == 36) {
            pw_dollar();
        } else if (is_procsub_at() == 1) {
            pw_procsub();
        } else {
            pw_lit(cond);
        }
    }
    word_finish(wid);
    sh:in_ptr = save_ptr;
    sh:in_len = save_len;
    sh:in_pos = save_pos;
    return(wid);
}

// ---------- lexer main loop ----------
fn hd_reserve(u64 need) {
    if (need <= sh:hd_cap) { return; }
    sh:hd_strip = grow_u64arr(sh:hd_strip, sh:hd_cap, need);
    sh:hd_ptr = grow_u64arr(sh:hd_ptr, sh:hd_cap, need);
    sh:hd_len = grow_u64arr(sh:hd_len, sh:hd_cap, need);
    if (sh:hd_cap == 0) { sh:hd_cap = 16; }
    while (sh:hd_cap < need) { sh:hd_cap = sh:hd_cap * 2; }
}

fn parse_u32_word(u64 ptr, u64 len) -> i64 {
    u8* sp = (u8*)ptr;
    u64 i = 0;
    u64 v = 0;
    if (len == 0) { return(-1); }
    if (sp[0] == 43) {
        if (len == 1) { return(-1); }
        i = 1;
    }
    while (i < len) {
        u8 c = sp[i];
        if (c < 48 || c > 57) { return(-1); }
        v = v * 10 + (u64)(c - 48);
        if (v > 4294967295) { return(-1); }
        i = i + 1;
    }
    return((i64)v);
}

fn lex_all() {
    u64 expect_hd = 0;
    u64 expect_strip = 0;
    u64 in_cond = 0;
    sh_init_ops();
    while (peek1() >= 0) {
        i64 c = peek1();
        if (c == 13) {
            advance1();
            continue;
        }
        if (c == 10) {
            advance1();
            if (sh:hd_n == 0) {
                tok_push(4, 0, 0, 0);
            } else {
                u64 hi = 0;
                while (hi < sh:hd_n) {
                    u64 strip = load_u64_at((u8*)sh:hd_strip, hi);
                    u64 dptr = load_u64_at((u8*)sh:hd_ptr, hi);
                    u64 dlen = load_u64_at((u8*)sh:hd_len, hi);
                    u64 body = read_heredoc_body(dptr, dlen, strip);
                    tok_push(3, 0, dup_bytes(sb_ptr(body), sb_len(body)), sb_len(body));
                    hi = hi + 1;
                }
                sh:hd_n = 0;
                tok_push(4, 0, 0, 0);
            }
            continue;
        }
        if (is_ws_byte(c) == 1) {
            advance1();
            continue;
        }
        if (c == 35) {
            while (peek1() >= 0 && peek1() != 10) {
                advance1();
            }
            continue;
        }
        if (starts_with_lit("((") == 1) {
            u64 sbb = sb_new();
            read_raw_arith_command(sbb);
            if (1) {
                u64 wid = word_new();
                u64 pid = part_dup_new(1, sbb);
                pid = pid;
                word_finish(wid);
                tok_push(0, wid, 0, 0);
            }
            continue;
        }
        if (starts_with_procsub() == 1) {
            u64 raw = read_word();
            if (sb_len(raw) != 0) {
                u64 wid = 0;
                if (expect_hd == 1) {
                    parse_heredoc_delim(sb_ptr(raw), sb_len(raw));
                    hd_push(expect_strip, sh:hd_tmp_ptr, sh:hd_tmp_len);
                    expect_hd = 0;
                }
                wid = parse_word_range(sb_ptr(raw), sb_len(raw), in_cond);
                if (sb_len(raw) == 2 && sb_byte(raw, 0) == 91 && sb_byte(raw, 1) == 91) { in_cond = 1; }
                if (sb_len(raw) == 2 && sb_byte(raw, 0) == 93 && sb_byte(raw, 1) == 93) { in_cond = 0; }
                tok_push(0, wid, 0, 0);
            }
            continue;
        }
        if (1) {
            i64 oi = match_op_idx();
            if (oi >= 0) {
                u8* op = (u8*)sh:ops[oi];
                u64 oplen = op_len_of((u64)oi);
                u64 j = 0;
                if (strcmp(op, "<<") == 0) {
                    expect_hd = 1;
                    expect_strip = 0;
                } else if (strcmp(op, "<<-") == 0) {
                    expect_hd = 1;
                    expect_strip = 1;
                }
                while (j < oplen) {
                    advance1();
                    j = j + 1;
                }
                tok_push(2, 0, dup_bytes((u64)op, oplen), oplen);
                continue;
            }
        }
        if (1) {
            u64 raw = read_word();
            if (sb_len(raw) != 0) {
                i64 num = -1;
                u64 wid = 0;
                if (expect_hd == 1) {
                    parse_heredoc_delim(sb_ptr(raw), sb_len(raw));
                    hd_push(expect_strip, sh:hd_tmp_ptr, sh:hd_tmp_len);
                    expect_hd = 0;
                }
                num = parse_u32_word(sb_ptr(raw), sb_len(raw));
                if (num >= 0) {
                    if (starts_with_procsub() == 1) {
                        i64 oc = peek1();
                        tok_push(1, (u64)num, 0, 0);
                        tok_push(2, 0, dup_bytes(sh:in_ptr + sh:in_pos, 1), 1);
                        oc = oc;
                        continue;
                    }
                    if (1) {
                        i64 oi2 = match_op_idx();
                        if (oi2 >= 0 && is_redir_op((u8*)sh:ops[oi2]) == 1) {
                            tok_push(1, (u64)num, 0, 0);
                            continue;
                        }
                    }
                }
                wid = parse_word_range(sb_ptr(raw), sb_len(raw), in_cond);
                if (sb_len(raw) == 2 && sb_byte(raw, 0) == 91 && sb_byte(raw, 1) == 91) { in_cond = 1; }
                if (sb_len(raw) == 2 && sb_byte(raw, 0) == 93 && sb_byte(raw, 1) == 93) { in_cond = 0; }
                tok_push(0, wid, 0, 0);
            }
        }
    }
    tok_push(5, 0, 0, 0);
}

// ---------- Rust-Debug dump ----------
fn dump_putc(u8 c) {
    if (sh:dump_sb != 0) {
        sb_putc(sh:dump_sb, c);
        return;
    }
    print_char(c);
}

fn dump_puts(u8* s) {
    if (sh:dump_sb != 0) {
        sb_puts(sh:dump_sb, s);
        return;
    }
    print_string(s);
}

fn dump_str(u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u8* hd = "0123456789abcdef";
    dump_putc(34);
    while (i < len) {
        u8 c = s[i];
        if (c == 34) {
            dump_putc(92);
            dump_putc(34);
        } else if (c == 92) {
            dump_putc(92);
            dump_putc(92);
        } else if (c == 10) {
            dump_putc(92);
            dump_putc(110);
        } else if (c == 13) {
            dump_putc(92);
            dump_putc(114);
        } else if (c == 9) {
            dump_putc(92);
            dump_putc(116);
        } else if (c < 32 || c == 127) {
            u8 hx[16];
            u64 n = 0;
            u64 v = (u64)c;
            dump_putc(92);
            dump_putc(117);
            dump_putc(123);
            if (v == 0) {
                dump_putc(48);
            } else {
                while (v != 0) {
                    hx[n] = hd[v & 15];
                    n = n + 1;
                    v = v >> 4;
                }
                while (n > 0) {
                    n = n - 1;
                    dump_putc(hx[n]);
                }
            }
            dump_putc(125);
        } else {
            dump_putc(c);
        }
        i = i + 1;
    }
    dump_putc(34);
}

fn dump_flag12(u64 flag) {
    if (flag == 1) {
        dump_puts(", true)");
    } else {
        dump_puts(", false)");
    }
}

fn dump_op(u64 pid) {
    u64 kind = load_u64_at((u8*)sh:p_opk, pid);
    u64 s1 = load_u64_at((u8*)sh:p_s1, pid);
    u64 sl1 = load_u64_at((u8*)sh:p_slen1, pid);
    u64 s2 = load_u64_at((u8*)sh:p_s2, pid);
    u64 sl2 = load_u64_at((u8*)sh:p_slen2, pid);
    u64 flag = load_u64_at((u8*)sh:p_flag, pid);
    u64 ch = load_u64_at((u8*)sh:p_char, pid);
    if (kind == 0) {
        dump_puts("None");
        return;
    }
    dump_puts("Some(");
    if (kind == 1) {
        dump_puts("Def(");
        dump_str(s1, sl1);
        dump_flag12(flag);
    } else if (kind == 2) {
        dump_puts("Assign(");
        dump_str(s1, sl1);
        dump_flag12(flag);
    } else if (kind == 3) {
        dump_puts("Err(");
        dump_str(s1, sl1);
        dump_flag12(flag);
    } else if (kind == 4) {
        dump_puts("Alt(");
        dump_str(s1, sl1);
        dump_flag12(flag);
    } else if (kind == 5) {
        dump_puts("Len");
    } else if (kind == 6) {
        dump_puts("Off(");
        dump_str(s1, sl1);
        dump_putc(41);
    } else if (kind == 7) {
        dump_puts("OffLen(");
        dump_str(s1, sl1);
        dump_puts(", ");
        dump_str(s2, sl2);
        dump_putc(41);
    } else if (kind == 8) {
        dump_puts("RemSF(");
        dump_str(s1, sl1);
        dump_putc(41);
    } else if (kind == 9) {
        dump_puts("RemLF(");
        dump_str(s1, sl1);
        dump_putc(41);
    } else if (kind == 10) {
        dump_puts("RemSB(");
        dump_str(s1, sl1);
        dump_putc(41);
    } else if (kind == 11) {
        dump_puts("RemLB(");
        dump_str(s1, sl1);
        dump_putc(41);
    } else if (kind == 12) {
        dump_puts("Replace(");
        dump_str(s1, sl1);
        dump_puts(", ");
        dump_str(s2, sl2);
        dump_flag12(flag);
    } else if (kind == 13) {
        dump_puts("ReplacePrefix(");
        dump_str(s1, sl1);
        dump_puts(", ");
        dump_str(s2, sl2);
        dump_putc(41);
    } else if (kind == 14) {
        dump_puts("ReplaceSuffix(");
        dump_str(s1, sl1);
        dump_puts(", ");
        dump_str(s2, sl2);
        dump_putc(41);
    } else if (kind == 15) {
        dump_puts("UpperFirst");
    } else if (kind == 16) {
        dump_puts("UpperAll");
    } else if (kind == 17) {
        dump_puts("LowerFirst");
    } else if (kind == 18) {
        dump_puts("LowerAll");
    } else if (kind == 19) {
        dump_puts("Indirect");
    } else if (kind == 20) {
        dump_puts("Indices");
    } else if (kind == 21) {
        dump_puts("PrefixNames(");
        dump_putc(39);
        dump_putc((u8)ch);
        dump_putc(39);
        dump_putc(41);
    } else if (kind == 22) {
        dump_puts("Transform(");
        dump_putc(39);
        dump_putc((u8)ch);
        dump_putc(39);
        dump_putc(41);
    }
    dump_putc(41);
}

fn dump_part(u64 pid) {
    u64 kind = load_u64_at((u8*)sh:p_kind, pid);
    u64 ptr = load_u64_at((u8*)sh:p_ptr, pid);
    u64 len = load_u64_at((u8*)sh:p_len, pid);
    if (kind == 0) {
        dump_puts("Lit(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 1) {
        dump_puts("SQuote(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 2) {
        u64 first = load_u64_at((u8*)sh:p_sub1, pid);
        u64 cnt = load_u64_at((u8*)sh:p_sub2, pid);
        u64 i = 0;
        dump_puts("DQuote([");
        while (i < cnt) {
            if (i > 0) { dump_puts(", "); }
            dump_part(first + i);
            i = i + 1;
        }
        dump_puts("])");
        return;
    }
    if (kind == 3) {
        dump_puts("Tilde(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 4) {
        dump_puts("Param(");
        dump_str(ptr, len);
        dump_puts(", ");
        dump_op(pid);
        dump_putc(41);
        return;
    }
    if (kind == 5) {
        dump_puts("Cmd(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 6) {
        dump_puts("Arith(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 7) {
        dump_puts("ProcSubIn(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
    if (kind == 8) {
        dump_puts("ProcSubOut(");
        dump_str(ptr, len);
        dump_putc(41);
        return;
    }
}

fn dump_word(u64 wid) {
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    dump_puts("Word([");
    while (i < cnt) {
        if (i > 0) { dump_puts(", "); }
        dump_part(load_u64_at((u8*)sh:topl_ptr, first + i));
        i = i + 1;
    }
    dump_puts("])");
}

fn dump_one_token(u64 i) {
        u64 kind = load_u64_at((u8*)sh:tok_kind, i);
        u64 a = load_u64_at((u8*)sh:tok_a, i);
        u64 b = load_u64_at((u8*)sh:tok_b, i);
        u64 c = load_u64_at((u8*)sh:tok_c, i);
        if (kind == 0) {
            dump_puts("Word(");
            dump_word(a);
            dump_putc(41);
        } else if (kind == 1) {
            u8 nb[24];
            dump_puts("IoNumber(");
            utoa(a, nb*adr);
            dump_puts(nb*adr);
            dump_putc(41);
        } else if (kind == 2) {
            dump_puts("Op(");
            dump_str(b, c);
            dump_putc(41);
        } else if (kind == 3) {
            dump_puts("HereBody(");
            dump_str(b, c);
            dump_putc(41);
        } else if (kind == 4) {
            dump_puts("Newline");
        } else {
            dump_puts("Eof");
        }
}

fn dump_tokens() {
    u64 i = 0;
    while (i < sh:tok_len) {
        dump_one_token(i);
        dump_putc(10);
        i = i + 1;
    }
}

fn token_debug_sb(u64 idx) -> u64 {
    u64 sb = sb_new();
    sh:dump_sb = sb;
    dump_one_token(idx);
    sh:dump_sb = 0;
    return(sb);
}

// ---------- parser ----------
fn str_eq_lit(u64 ptr, u64 len, u8* lit) -> u64 {
    u64 n = strlen(lit);
    if (len != n) { return(0); }
    if (len == 0) { return(1); }
    return(memcmp((u8*)ptr, lit, len) == 0);
}

fn tk_kind_at(u64 i) -> u64 {
    if (i >= sh:tok_len) { return(5); }
    return(load_u64_at((u8*)sh:tok_kind, i));
}

fn tk_a_at(u64 i) -> u64 {
    if (i >= sh:tok_len) { return(0); }
    return(load_u64_at((u8*)sh:tok_a, i));
}

fn pk_kind() -> u64 {
    return(tk_kind_at(sh:p_pos));
}

fn p_next_tok() {
    sh:tk_kind_s = tk_kind_at(sh:p_pos);
    if (sh:p_pos < sh:tok_len) {
        sh:tk_a_s = load_u64_at((u8*)sh:tok_a, sh:p_pos);
        sh:tk_b_s = load_u64_at((u8*)sh:tok_b, sh:p_pos);
        sh:tk_c_s = load_u64_at((u8*)sh:tok_c, sh:p_pos);
    } else {
        sh:tk_a_s = 0;
        sh:tk_b_s = 0;
        sh:tk_c_s = 0;
    }
    sh:p_pos = sh:p_pos + 1;
}

fn syntax_error_sb(u64 sb) {
    if (sh:p_err == 0) {
        sh:p_err = 1;
        sh:p_errptr = dup_bytes(sb_ptr(sb), sb_len(sb));
    }
    sh:p_pos = sh:tok_len;
}

fn syntax_error_lit(u8* s) {
    u64 sb = sb_new();
    sb_puts(sb, s);
    syntax_error_sb(sb);
}

fn ws_part(u64 sb, u64 pid) {
    u64 kind = load_u64_at((u8*)sh:p_kind, pid);
    u64 ptr = load_u64_at((u8*)sh:p_ptr, pid);
    u64 len = load_u64_at((u8*)sh:p_len, pid);
    if (kind == 0 || kind == 1) {
        sb_putn(sb, ptr, len);
        return;
    }
    if (kind == 3) {
        sb_putc(sb, 126);
        sb_putn(sb, ptr, len);
        return;
    }
    if (kind == 4) {
        sb_putc(sb, 36);
        sb_putn(sb, ptr, len);
        return;
    }
    if (kind == 5) {
        sb_puts(sb, "$(");
        sb_putn(sb, ptr, len);
        sb_putc(sb, 41);
        return;
    }
    if (kind == 6) {
        sb_puts(sb, "$((");
        sb_putn(sb, ptr, len);
        sb_puts(sb, "))");
        return;
    }
    if (kind == 7) {
        sb_puts(sb, "<(");
        sb_putn(sb, ptr, len);
        sb_putc(sb, 41);
        return;
    }
    if (kind == 8) {
        sb_puts(sb, ">(");
        sb_putn(sb, ptr, len);
        sb_putc(sb, 41);
        return;
    }
    if (kind == 2) {
        u64 first = load_u64_at((u8*)sh:p_sub1, pid);
        u64 cnt = load_u64_at((u8*)sh:p_sub2, pid);
        u64 i = 0;
        sb_putc(sb, 34);
        while (i < cnt) {
            ws_part(sb, first + i);
            i = i + 1;
        }
        sb_putc(sb, 34);
        return;
    }
}

fn word_str_sb(u64 wid) -> u64 {
    u64 sb = sb_new();
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    while (i < cnt) {
        ws_part(sb, load_u64_at((u8*)sh:topl_ptr, first + i));
        i = i + 1;
    }
    return(sb);
}

fn word_str_eq(u64 wid, u8* lit) -> u64 {
    u64 sb = word_str_sb(wid);
    return(str_eq_lit(sb_ptr(sb), sb_len(sb), lit));
}

fn word_top_pid(u64 wid, u64 idx) -> u64 {
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    return(load_u64_at((u8*)sh:topl_ptr, first + idx));
}

fn at_str(u8* lit) -> u64 {
    u64 k = pk_kind();
    if (k == 2) {
        u64 b = load_u64_at((u8*)sh:tok_b, sh:p_pos);
        u64 c = load_u64_at((u8*)sh:tok_c, sh:p_pos);
        return(str_eq_lit(b, c, lit));
    }
    if (k == 0) {
        u64 wid = tk_a_at(sh:p_pos);
        if (load_u64_at((u8*)sh:w_np, wid) != 1) { return(0); }
        if (1) {
            u64 pid = word_top_pid(wid, 0);
            if (load_u64_at((u8*)sh:p_kind, pid) != 0) { return(0); }
            return(str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid), load_u64_at((u8*)sh:p_len, pid), lit));
        }
    }
    return(0);
}

fn consume_str(u8* lit) -> u64 {
    if (at_str(lit) == 1) {
        p_next_tok();
        return(1);
    }
    return(0);
}

fn at_word_str(u8* lit) -> u64 {
    if (pk_kind() != 0) { return(0); }
    return(word_str_eq(tk_a_at(sh:p_pos), lit));
}

fn consume_word_str(u8* lit) -> u64 {
    if (at_word_str(lit) == 1) {
        p_next_tok();
        return(1);
    }
    return(0);
}

fn consume_newline() -> u64 {
    if (pk_kind() == 4) {
        p_next_tok();
        return(1);
    }
    return(0);
}

fn consume_newlines() {
    while (consume_newline() == 1) {
    }
}

fn expect_str(u8* lit) {
    if (consume_str(lit) == 0) {
        u64 sb = sb_new();
        u64 tb = 0;
        sb_puts(sb, "expected '");
        sb_puts(sb, lit);
        sb_puts(sb, "' but found ");
        tb = token_debug_sb(sh:p_pos);
        sb_putn(sb, sb_ptr(tb), sb_len(tb));
        syntax_error_sb(sb);
    }
}

fn empty_word_new() -> u64 {
    u64 wid = word_new();
    word_finish(wid);
    return(wid);
}

fn expect_word_obj() -> u64 {
    p_next_tok();
    if (sh:tk_kind_s == 0) {
        return(sh:tk_a_s);
    }
    syntax_error_lit("expected word");
    return(empty_word_new());
}

fn expect_word() {
    p_next_tok();
    if (sh:tk_kind_s == 0) {
        u64 sb = word_str_sb(sh:tk_a_s);
        sh:ew_ptr = dup_bytes(sb_ptr(sb), sb_len(sb));
        sh:ew_len = sb_len(sb);
        return;
    }
    syntax_error_lit("expected word");
    sh:ew_ptr = dup_bytes((u64)"", 0);
    sh:ew_len = 0;
}

// ---------- AST stores ----------
fn cmd_new(u64 kind) -> u64 {
    u64 id = sh:c_len;
    sh:c_kind = grow_u64arr(sh:c_kind, sh:c_cap, id + 1);
    sh:c_a = grow_u64arr(sh:c_a, sh:c_cap, id + 1);
    sh:c_b = grow_u64arr(sh:c_b, sh:c_cap, id + 1);
    sh:c_c = grow_u64arr(sh:c_c, sh:c_cap, id + 1);
    sh:c_d = grow_u64arr(sh:c_d, sh:c_cap, id + 1);
    sh:c_e = grow_u64arr(sh:c_e, sh:c_cap, id + 1);
    sh:c_f = grow_u64arr(sh:c_f, sh:c_cap, id + 1);
    sh:c_g = grow_u64arr(sh:c_g, sh:c_cap, id + 1);
    sh:c_h = grow_u64arr(sh:c_h, sh:c_cap, id + 1);
    sh:c_i = grow_u64arr(sh:c_i, sh:c_cap, id + 1);
    sh:c_j = grow_u64arr(sh:c_j, sh:c_cap, id + 1);
    if (sh:c_cap == 0) { sh:c_cap = 1024; }
    while (sh:c_cap < id + 1) { sh:c_cap = sh:c_cap * 2; }
    store_u64_at((u8*)sh:c_kind, id, kind);
    store_u64_at((u8*)sh:c_a, id, 0);
    store_u64_at((u8*)sh:c_b, id, 0);
    store_u64_at((u8*)sh:c_c, id, 0);
    store_u64_at((u8*)sh:c_d, id, 0);
    store_u64_at((u8*)sh:c_e, id, 0);
    store_u64_at((u8*)sh:c_f, id, 0);
    store_u64_at((u8*)sh:c_g, id, 0);
    store_u64_at((u8*)sh:c_h, id, 0);
    store_u64_at((u8*)sh:c_i, id, 0);
    store_u64_at((u8*)sh:c_j, id, 0);
    sh:c_len = id + 1;
    return(id);
}

fn cmd_kind_of(u64 id) -> u64 {
    return(load_u64_at((u8*)sh:c_kind, id));
}

fn wl_push(u64 wid) {
    sh:wl_ptr = grow_u64arr(sh:wl_ptr, sh:wl_cap, sh:wl_len + 1);
    if (sh:wl_cap == 0) { sh:wl_cap = 1024; }
    while (sh:wl_cap < sh:wl_len + 1) { sh:wl_cap = sh:wl_cap * 2; }
    store_u64_at((u8*)sh:wl_ptr, sh:wl_len, wid);
    sh:wl_len = sh:wl_len + 1;
}

fn cl_push(u64 cid) {
    sh:cl_ptr = grow_u64arr(sh:cl_ptr, sh:cl_cap, sh:cl_len + 1);
    if (sh:cl_cap == 0) { sh:cl_cap = 1024; }
    while (sh:cl_cap < sh:cl_len + 1) { sh:cl_cap = sh:cl_cap * 2; }
    store_u64_at((u8*)sh:cl_ptr, sh:cl_len, cid);
    sh:cl_len = sh:cl_len + 1;
}

fn lp_push(u64 cid, u64 opptr, u64 oplen) {
    sh:lp_cmd = grow_u64arr(sh:lp_cmd, sh:lp_cap, sh:lp_len + 1);
    sh:lp_opptr = grow_u64arr(sh:lp_opptr, sh:lp_cap, sh:lp_len + 1);
    sh:lp_oplen = grow_u64arr(sh:lp_oplen, sh:lp_cap, sh:lp_len + 1);
    if (sh:lp_cap == 0) { sh:lp_cap = 1024; }
    while (sh:lp_cap < sh:lp_len + 1) { sh:lp_cap = sh:lp_cap * 2; }
    store_u64_at((u8*)sh:lp_cmd, sh:lp_len, cid);
    store_u64_at((u8*)sh:lp_opptr, sh:lp_len, opptr);
    store_u64_at((u8*)sh:lp_oplen, sh:lp_len, oplen);
    sh:lp_len = sh:lp_len + 1;
}

fn asg_push(u64 kind, u64 nptr, u64 nlen, u64 w, u64 wc) {
    sh:asg_kind = grow_u64arr(sh:asg_kind, sh:asg_cap, sh:asg_len + 1);
    sh:asg_np = grow_u64arr(sh:asg_np, sh:asg_cap, sh:asg_len + 1);
    sh:asg_nl = grow_u64arr(sh:asg_nl, sh:asg_cap, sh:asg_len + 1);
    sh:asg_w = grow_u64arr(sh:asg_w, sh:asg_cap, sh:asg_len + 1);
    sh:asg_wc = grow_u64arr(sh:asg_wc, sh:asg_cap, sh:asg_len + 1);
    if (sh:asg_cap == 0) { sh:asg_cap = 1024; }
    while (sh:asg_cap < sh:asg_len + 1) { sh:asg_cap = sh:asg_cap * 2; }
    store_u64_at((u8*)sh:asg_kind, sh:asg_len, kind);
    store_u64_at((u8*)sh:asg_np, sh:asg_len, nptr);
    store_u64_at((u8*)sh:asg_nl, sh:asg_len, nlen);
    store_u64_at((u8*)sh:asg_w, sh:asg_len, w);
    store_u64_at((u8*)sh:asg_wc, sh:asg_len, wc);
    sh:asg_len = sh:asg_len + 1;
}

fn redir_new(u64 kind, u64 fdhas, u64 fd, u64 word, u64 strip, u64 quoted) -> u64 {
    u64 id = sh:r_len;
    sh:r_kind = grow_u64arr(sh:r_kind, sh:r_cap, id + 1);
    sh:r_fdhas = grow_u64arr(sh:r_fdhas, sh:r_cap, id + 1);
    sh:r_fd = grow_u64arr(sh:r_fd, sh:r_cap, id + 1);
    sh:r_word = grow_u64arr(sh:r_word, sh:r_cap, id + 1);
    sh:r_strip = grow_u64arr(sh:r_strip, sh:r_cap, id + 1);
    sh:r_quoted = grow_u64arr(sh:r_quoted, sh:r_cap, id + 1);
    sh:r_body = grow_u64arr(sh:r_body, sh:r_cap, id + 1);
    sh:r_bodylen = grow_u64arr(sh:r_bodylen, sh:r_cap, id + 1);
    if (sh:r_cap == 0) { sh:r_cap = 1024; }
    while (sh:r_cap < id + 1) { sh:r_cap = sh:r_cap * 2; }
    store_u64_at((u8*)sh:r_kind, id, kind);
    store_u64_at((u8*)sh:r_fdhas, id, fdhas);
    store_u64_at((u8*)sh:r_fd, id, fd);
    store_u64_at((u8*)sh:r_word, id, word);
    store_u64_at((u8*)sh:r_strip, id, strip);
    store_u64_at((u8*)sh:r_quoted, id, quoted);
    store_u64_at((u8*)sh:r_body, id, 0);
    store_u64_at((u8*)sh:r_bodylen, id, 0);
    sh:r_len = id + 1;
    return(id);
}

fn arm_push(u64 pf, u64 pc, u64 cmd, u64 sep) {
    sh:arm_pf = grow_u64arr(sh:arm_pf, sh:arm_cap, sh:arm_len + 1);
    sh:arm_pc = grow_u64arr(sh:arm_pc, sh:arm_cap, sh:arm_len + 1);
    sh:arm_cmd = grow_u64arr(sh:arm_cmd, sh:arm_cap, sh:arm_len + 1);
    sh:arm_sep = grow_u64arr(sh:arm_sep, sh:arm_cap, sh:arm_len + 1);
    if (sh:arm_cap == 0) { sh:arm_cap = 1024; }
    while (sh:arm_cap < sh:arm_len + 1) { sh:arm_cap = sh:arm_cap * 2; }
    store_u64_at((u8*)sh:arm_pf, sh:arm_len, pf);
    store_u64_at((u8*)sh:arm_pc, sh:arm_len, pc);
    store_u64_at((u8*)sh:arm_cmd, sh:arm_len, cmd);
    store_u64_at((u8*)sh:arm_sep, sh:arm_len, sep);
    sh:arm_len = sh:arm_len + 1;
}

fn ce_new(u64 kind) -> u64 {
    u64 id = sh:ce_len;
    sh:ce_kind = grow_u64arr(sh:ce_kind, sh:ce_cap, id + 1);
    sh:ce_a = grow_u64arr(sh:ce_a, sh:ce_cap, id + 1);
    sh:ce_b = grow_u64arr(sh:ce_b, sh:ce_cap, id + 1);
    sh:ce_op = grow_u64arr(sh:ce_op, sh:ce_cap, id + 1);
    sh:ce_oplen = grow_u64arr(sh:ce_oplen, sh:ce_cap, id + 1);
    sh:ce_w1 = grow_u64arr(sh:ce_w1, sh:ce_cap, id + 1);
    sh:ce_w2 = grow_u64arr(sh:ce_w2, sh:ce_cap, id + 1);
    if (sh:ce_cap == 0) { sh:ce_cap = 1024; }
    while (sh:ce_cap < id + 1) { sh:ce_cap = sh:ce_cap * 2; }
    store_u64_at((u8*)sh:ce_kind, id, kind);
    store_u64_at((u8*)sh:ce_a, id, 0);
    store_u64_at((u8*)sh:ce_b, id, 0);
    store_u64_at((u8*)sh:ce_op, id, 0);
    store_u64_at((u8*)sh:ce_oplen, id, 0);
    store_u64_at((u8*)sh:ce_w1, id, 0);
    store_u64_at((u8*)sh:ce_w2, id, 0);
    sh:ce_len = id + 1;
    return(id);
}

fn sl_push(u64 ptr, u64 len) {
    sh:sl_ptr = grow_u64arr(sh:sl_ptr, sh:sl_cap, sh:sl_n + 1);
    sh:sl_len = grow_u64arr(sh:sl_len, sh:sl_cap, sh:sl_n + 1);
    if (sh:sl_cap == 0) { sh:sl_cap = 1024; }
    while (sh:sl_cap < sh:sl_n + 1) { sh:sl_cap = sh:sl_cap * 2; }
    store_u64_at((u8*)sh:sl_ptr, sh:sl_n, dup_bytes(ptr, len));
    store_u64_at((u8*)sh:sl_len, sh:sl_n, len);
    sh:sl_n = sh:sl_n + 1;
}

fn split_top_level_semicolons(u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 cur = sb_new();
    i64 depth = 0;
    u64 quote = 0;
    u64 i = 0;
    sh:sl_n = 0;
    while (i < len) {
        u8 c = s[i];
        if (quote != 0) {
            sb_putc(cur, c);
            if ((u64)c == quote) { quote = 0; }
            i = i + 1;
            continue;
        }
        if (c == 39 || c == 34 || c == 96) {
            quote = (u64)c;
            sb_putc(cur, c);
            i = i + 1;
            continue;
        }
        if (c == 40 || c == 91 || c == 123) {
            depth = depth + 1;
            sb_putc(cur, c);
            i = i + 1;
            continue;
        }
        if (c == 41 || c == 93 || c == 125) {
            depth = depth - 1;
            sb_putc(cur, c);
            i = i + 1;
            continue;
        }
        if (c == 59 && depth == 0) {
            sl_push(sb_ptr(cur), sb_len(cur));
            store_u64_at((u8*)cur, 1, 0);
            i = i + 1;
            continue;
        }
        sb_putc(cur, c);
        i = i + 1;
    }
    sl_push(sb_ptr(cur), sb_len(cur));
}

fn is_valid_var_name(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    if (len == 0) { return(0); }
    if ((s[0] >= 65 && s[0] <= 90) || (s[0] >= 97 && s[0] <= 122) || s[0] == 95) {
    } else {
        return(0);
    }
    while (i < len) {
        u8 c = s[i];
        if ((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95) {
        } else {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn is_valid_assign_name(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 br = 18446744073709551615;
    while (i < len) {
        if (s[i] == 91) {
            br = i;
            break;
        }
        i = i + 1;
    }
    if (br != 18446744073709551615) {
        if (len == 0 || s[len - 1] != 93) { return(0); }
        if (is_valid_var_name(ptr, br) == 0) { return(0); }
        if (len - br - 2 == 0) { return(0); }
        return(1);
    }
    return(is_valid_var_name(ptr, len));
}

fn word_is_quoted(u64 wid) -> u64 {
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    while (i < cnt) {
        u64 pid = word_top_pid(wid, i);
        u64 k = load_u64_at((u8*)sh:p_kind, pid);
        if (k == 1 || k == 2) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn copy_part_recursive(u64 pid) -> u64 {
    u64 kind = load_u64_at((u8*)sh:p_kind, pid);
    u64 ptr = load_u64_at((u8*)sh:p_ptr, pid);
    u64 len = load_u64_at((u8*)sh:p_len, pid);
    if (kind == 2) {
        u64 np = part_new(2, 0, 0);
        u64 first = load_u64_at((u8*)sh:p_sub1, pid);
        u64 cnt = load_u64_at((u8*)sh:p_sub2, pid);
        u64 new_first = sh:p_count;
        u64 i = 0;
        sh:dq_depth = 1;
        while (i < cnt) {
            copy_part_recursive(first + i);
            i = i + 1;
        }
        sh:dq_depth = 0;
        store_u64_at((u8*)sh:p_sub1, np, new_first);
        store_u64_at((u8*)sh:p_sub2, np, sh:p_count - new_first);
        return(np);
    }
    if (1) {
        u64 np = part_new(kind, dup_bytes(ptr, len), len);
        store_u64_at((u8*)sh:p_opk, np, load_u64_at((u8*)sh:p_opk, pid));
        store_u64_at((u8*)sh:p_s1, np, dup_bytes(load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid)));
        store_u64_at((u8*)sh:p_slen1, np, load_u64_at((u8*)sh:p_slen1, pid));
        store_u64_at((u8*)sh:p_s2, np, dup_bytes(load_u64_at((u8*)sh:p_s2, pid), load_u64_at((u8*)sh:p_slen2, pid)));
        store_u64_at((u8*)sh:p_slen2, np, load_u64_at((u8*)sh:p_slen2, pid));
        store_u64_at((u8*)sh:p_flag, np, load_u64_at((u8*)sh:p_flag, pid));
        store_u64_at((u8*)sh:p_char, np, load_u64_at((u8*)sh:p_char, pid));
        return(np);
    }
}

fn assignment_word(u64 wid) -> u64 {
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 pid0 = 0;
    u8* s = null;
    u64 flen = 0;
    u64 eq = 18446744073709551615;
    u64 i = 0;
    u64 base_len = 0;
    u64 append = 0;
    u64 vw = 0;
    sh:aw_found = 0;
    if (cnt == 0) { return(0); }
    pid0 = word_top_pid(wid, 0);
    if (load_u64_at((u8*)sh:p_kind, pid0) != 0) { return(0); }
    s = (u8*)load_u64_at((u8*)sh:p_ptr, pid0);
    flen = load_u64_at((u8*)sh:p_len, pid0);
    while (i < flen) {
        if (s[i] == 61) {
            eq = i;
            break;
        }
        i = i + 1;
    }
    if (eq == 18446744073709551615) { return(0); }
    base_len = eq;
    if (base_len > 0 && s[base_len - 1] == 43) {
        append = 1;
        base_len = base_len - 1;
    }
    if (is_valid_assign_name((u64)s, base_len) == 0) { return(0); }
    vw = word_new();
    if (flen - eq - 1 > 0) {
        part_new(0, dup_bytes((u64)s + eq + 1, flen - eq - 1), flen - eq - 1);
    }
    i = 1;
    while (i < cnt) {
        copy_part_recursive(word_top_pid(wid, i));
        i = i + 1;
    }
    word_finish(vw);
    sh:aw_found = 1;
    sh:aw_kind = append;
    sh:aw_name = dup_bytes((u64)s, base_len);
    sh:aw_namelen = base_len;
    sh:aw_value = vw;
    return(1);
}

fn is_declaration_prefix_ub(u64 words) -> u64 {
    u64 count = ub_len(words);
    u64 i = 0;
    u64 wid0 = 0;
    u64 pid0 = 0;
    if (count == 0) { return(0); }
    wid0 = ub_at(words, 0);
    if (load_u64_at((u8*)sh:w_np, wid0) != 1) { return(0); }
    pid0 = word_top_pid(wid0, 0);
    if (load_u64_at((u8*)sh:p_kind, pid0) != 0) { return(0); }
    if (str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid0), load_u64_at((u8*)sh:p_len, pid0), "local") == 0 &&
        str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid0), load_u64_at((u8*)sh:p_len, pid0), "declare") == 0 &&
        str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid0), load_u64_at((u8*)sh:p_len, pid0), "typeset") == 0 &&
        str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid0), load_u64_at((u8*)sh:p_len, pid0), "export") == 0 &&
        str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid0), load_u64_at((u8*)sh:p_len, pid0), "readonly") == 0) {
        return(0);
    }
    i = 1;
    while (i < count) {
        u64 wid = ub_at(words, i);
        u64 pid = 0;
        u8* sp = null;
        u64 len = 0;
        u64 j = 0;
        u64 has_eq = 0;
        if (load_u64_at((u8*)sh:w_np, wid) != 1) { return(0); }
        pid = word_top_pid(wid, 0);
        if (load_u64_at((u8*)sh:p_kind, pid) != 0) { return(0); }
        sp = (u8*)load_u64_at((u8*)sh:p_ptr, pid);
        len = load_u64_at((u8*)sh:p_len, pid);
        if (len == 0 || sp[0] != 45) { return(0); }
        while (j < len) {
            if (sp[j] == 61) { has_eq = 1; }
            j = j + 1;
        }
        if (has_eq == 1) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn parse_redir(u64 fdhas, u64 fd) -> u64 {
    u64 none = 18446744073709551615;
    u8* op = null;
    u64 oplen = 0;
    if (pk_kind() != 2) { return(none); }
    op = (u8*)load_u64_at((u8*)sh:tok_b, sh:p_pos);
    oplen = load_u64_at((u8*)sh:tok_c, sh:p_pos);
    if (str_eq_lit((u64)op, oplen, "<") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(1, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, ">") == 1 || str_eq_lit((u64)op, oplen, ">|") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(0, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, ">>") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(2, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, "<<") == 1) {
        u64 w = 0;
        u64 q = 0;
        p_next_tok();
        w = expect_word_obj();
        q = word_is_quoted(w);
        return(redir_new(3, fdhas, fd, w, 0, q));
    }
    if (str_eq_lit((u64)op, oplen, "<<-") == 1) {
        u64 w = 0;
        u64 q = 0;
        p_next_tok();
        w = expect_word_obj();
        q = word_is_quoted(w);
        return(redir_new(3, fdhas, fd, w, 1, q));
    }
    if (str_eq_lit((u64)op, oplen, "<<<") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(9, 0, 0, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, "<&") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(5, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, ">&") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(4, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, "<>") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(6, fdhas, fd, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, "&>>") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(8, 0, 0, w, 0, 0));
    }
    if (str_eq_lit((u64)op, oplen, "&>") == 1) {
        u64 w = 0;
        p_next_tok();
        w = expect_word_obj();
        return(redir_new(7, 0, 0, w, 0, 0));
    }
    return(none);
}

fn assign_heredoc_body(u64 r_first) {
    u64 idx = sh:r_len;
    while (idx > r_first) {
        idx = idx - 1;
        if (load_u64_at((u8*)sh:r_kind, idx) == 3 && load_u64_at((u8*)sh:r_body, idx) == 0) {
            store_u64_at((u8*)sh:r_body, idx, sh:tk_b_s);
            store_u64_at((u8*)sh:r_bodylen, idx, sh:tk_c_s);
            return;
        }
    }
}

fn parse_simple() -> u64 {
    u64 words = ub_new();
    u64 asg_first = sh:asg_len;
    u64 r_first = sh:r_len;
    u64 none = 18446744073709551615;
    while (1) {
        u64 k = pk_kind();
        if (k == 0) {
            u64 wid = tk_a_at(sh:p_pos);
            p_next_tok();
            if (is_declaration_prefix_ub(words) == 1 && at_str("(") == 1) {
                u64 text = sb_new();
                u64 name_sb = word_str_sb(wid);
                u64 nlen = sb_trim_trailing_eq(name_sb);
                u64 first_elem = 1;
                p_next_tok();
                consume_newlines();
                sb_putn(text, sb_ptr(name_sb), nlen);
                sb_puts(text, "=(");
                while (at_str(")") == 0 && pk_kind() != 5) {
                    if (pk_kind() == 0) {
                        u64 esb = word_str_sb(tk_a_at(sh:p_pos));
                        if (first_elem == 0) { sb_putc(text, 32); }
                        first_elem = 0;
                        sb_putn(text, sb_ptr(esb), sb_len(esb));
                    }
                    p_next_tok();
                }
                expect_str(")");
                sb_putc(text, 41);
                if (1) {
                    u64 nwid = word_new();
                    part_new(0, dup_bytes(sb_ptr(text), sb_len(text)), sb_len(text));
                    word_finish(nwid);
                    ub_push(words, nwid);
                }
                continue;
            }
            if (ub_len(words) == 0 && assignment_word(wid) == 1) {
                if (sh:aw_kind == 0 && load_u64_at((u8*)sh:w_np, sh:aw_value) == 0 && at_str("(") == 1) {
                    u64 elems = ub_new();
                    p_next_tok();
                    consume_newlines();
                    while (at_str(")") == 0 && pk_kind() != 5) {
                        ub_push(elems, expect_word_obj());
                        consume_newlines();
                    }
                    expect_str(")");
                    if (1) {
                        u64 efirst = sh:wl_len;
                        u64 ei = 0;
                        while (ei < ub_len(elems)) {
                            wl_push(ub_at(elems, ei));
                            ei = ei + 1;
                        }
                        asg_push(2, sh:aw_name, sh:aw_namelen, efirst, ub_len(elems));
                    }
                    continue;
                }
                if (sh:aw_kind == 1 && load_u64_at((u8*)sh:w_np, sh:aw_value) == 0 && at_str("(") == 1) {
                    u64 elems = ub_new();
                    p_next_tok();
                    consume_newlines();
                    while (at_str(")") == 0 && pk_kind() != 5) {
                        ub_push(elems, expect_word_obj());
                        consume_newlines();
                    }
                    expect_str(")");
                    if (1) {
                        u64 efirst = sh:wl_len;
                        u64 ei = 0;
                        while (ei < ub_len(elems)) {
                            wl_push(ub_at(elems, ei));
                            ei = ei + 1;
                        }
                        asg_push(3, sh:aw_name, sh:aw_namelen, efirst, ub_len(elems));
                    }
                    continue;
                }
                if (sh:aw_kind == 1) {
                    asg_push(1, sh:aw_name, sh:aw_namelen, sh:aw_value, 0);
                } else {
                    asg_push(0, sh:aw_name, sh:aw_namelen, sh:aw_value, 0);
                }
                continue;
            }
            ub_push(words, wid);
            continue;
        }
        if (k == 1) {
            u64 n = tk_a_at(sh:p_pos);
            u64 rid = 0;
            p_next_tok();
            rid = parse_redir(1, n);
            rid = rid;
            continue;
        }
        if (k == 2) {
            u8* op = (u8*)load_u64_at((u8*)sh:tok_b, sh:p_pos);
            u64 oplen = load_u64_at((u8*)sh:tok_c, sh:p_pos);
            if (is_redir_op_str(op, oplen) == 1) {
                u64 rid = parse_redir(0, 0);
                if (rid == none) { p_next_tok(); }
                continue;
            }
            break;
        }
        if (k == 3) {
            p_next_tok();
            assign_heredoc_body(r_first);
            continue;
        }
        break;
    }
    if (ub_len(words) == 0 && sh:asg_len == asg_first && sh:r_len == r_first) {
        return(cmd_new(17));
    }
    if (1) {
        u64 node = cmd_new(0);
        u64 wl_first = sh:wl_len;
        u64 wi = 0;
        while (wi < ub_len(words)) {
            wl_push(ub_at(words, wi));
            wi = wi + 1;
        }
        store_u64_at((u8*)sh:c_a, node, asg_first);
        store_u64_at((u8*)sh:c_b, node, sh:asg_len - asg_first);
        store_u64_at((u8*)sh:c_c, node, wl_first);
        store_u64_at((u8*)sh:c_d, node, ub_len(words));
        store_u64_at((u8*)sh:c_e, node, r_first);
        store_u64_at((u8*)sh:c_f, node, sh:r_len - r_first);
        return(node);
    }
}

fn sb_trim_trailing_eq(u64 sb) -> u64 {
    u64 len = sb_len(sb);
    u8* s = (u8*)sb_ptr(sb);
    while (len > 0 && s[len - 1] == 61) {
        len = len - 1;
    }
    return(len);
}

fn is_redir_op_str(u8* op, u64 len) -> u64 {
    if (str_eq_lit((u64)op, len, "<<<") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "<") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, ">") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, ">|") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, ">>") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "<<") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "<<-") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "<&") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, ">&") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "<>") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "&>") == 1) { return(1); }
    if (str_eq_lit((u64)op, len, "&>>") == 1) { return(1); }
    return(0);
}

fn attach_compound_redirs(u64 cmd) -> u64 {
    u64 r_first = sh:r_len;
    u64 none = 18446744073709551615;
    while (1) {
        u64 k = pk_kind();
        if (k == 1) {
            u64 n = tk_a_at(sh:p_pos);
            u64 rid = 0;
            p_next_tok();
            rid = parse_redir(1, n);
            rid = rid;
            continue;
        }
        if (k == 2) {
            u8* op = (u8*)load_u64_at((u8*)sh:tok_b, sh:p_pos);
            u64 oplen = load_u64_at((u8*)sh:tok_c, sh:p_pos);
            if (is_redir_op_str(op, oplen) == 1) {
                u64 rid = parse_redir(0, 0);
                if (rid == none) { p_next_tok(); }
                continue;
            }
            break;
        }
        if (k == 3) {
            p_next_tok();
            assign_heredoc_body(r_first);
            continue;
        }
        break;
    }
    if (sh:r_len == r_first) { return(cmd); }
    if (1) {
        u64 node = cmd_new(16);
        store_u64_at((u8*)sh:c_a, node, cmd);
        store_u64_at((u8*)sh:c_b, node, r_first);
        store_u64_at((u8*)sh:c_c, node, sh:r_len - r_first);
        return(node);
    }
}


fn at_list_terminator() -> u64 {
    if (at_str(")") == 1) { return(1); }
    if (at_str("}") == 1) { return(1); }
    if (at_str("fi") == 1) { return(1); }
    if (at_str("done") == 1) { return(1); }
    if (at_str("esac") == 1) { return(1); }
    if (at_str("else") == 1) { return(1); }
    if (at_str("elif") == 1) { return(1); }
    if (at_str("then") == 1) { return(1); }
    if (at_str("do") == 1) { return(1); }
    if (pk_kind() == 5) { return(1); }
    return(0);
}

fn parse_list() -> u64 {
    u64 pairs = ub_new();
    u64 count = 0;
    while (1) {
        u64 p = 0;
        u64 opptr = 0;
        u64 oplen = 0;
        consume_newlines();
        if (at_list_terminator() == 1) { break; }
        p = parse_pipeline();
        if (cmd_kind_of(p) == 17) { break; }
        if (consume_str("&&") == 1) {
            opptr = (u64)"&&";
            oplen = 2;
        } else if (consume_str("||") == 1) {
            opptr = (u64)"||";
            oplen = 2;
        } else if (consume_str("&") == 1) {
            opptr = (u64)"&";
            oplen = 1;
        } else if (consume_str(";") == 1) {
            opptr = (u64)";";
            oplen = 1;
        } else if (consume_newline() == 1) {
            opptr = (u64)";";
            oplen = 1;
        }
        ub_push(pairs, p);
        ub_push(pairs, opptr);
        ub_push(pairs, oplen);
        count = count + 1;
        if (oplen == 0) { break; }
    }
    if (count == 0) {
        return(cmd_new(17));
    }
    if (1) {
        u64 node = cmd_new(2);
        u64 start = sh:lp_len;
        u64 i = 0;
        while (i < ub_len(pairs)) {
            lp_push(ub_at(pairs, i), ub_at(pairs, i + 1), ub_at(pairs, i + 2));
            i = i + 3;
        }
        store_u64_at((u8*)sh:c_a, node, start);
        store_u64_at((u8*)sh:c_b, node, count);
        return(node);
    }
}

fn parse_pipeline() -> u64 {
    u64 negated = consume_word_str("!");
    u64 cmds = ub_new();
    u64 result = 0;
    u64 c = parse_command();
    if (cmd_kind_of(c) == 17) {
        if (negated == 1) {
            syntax_error_lit("expected command after '!'");
        }
        return(c);
    }
    ub_push(cmds, c);
    while (consume_str("|") == 1) {
        u64 c2 = 0;
        consume_newlines();
        c2 = parse_command();
        if (cmd_kind_of(c2) == 17) { break; }
        ub_push(cmds, c2);
    }
    if (ub_len(cmds) == 1) {
        result = ub_at(cmds, 0);
    } else {
        u64 node = cmd_new(1);
        u64 start = sh:cl_len;
        u64 i = 0;
        while (i < ub_len(cmds)) {
            cl_push(ub_at(cmds, i));
            i = i + 1;
        }
        store_u64_at((u8*)sh:c_a, node, start);
        store_u64_at((u8*)sh:c_b, node, ub_len(cmds));
        result = node;
    }
    if (negated == 1) {
        u64 nn = cmd_new(13);
        store_u64_at((u8*)sh:c_a, nn, result);
        return(nn);
    }
    return(result);
}

fn parse_command() -> u64 {
    u64 cmd = parse_command_inner();
    u64 k = cmd_kind_of(cmd);
    if (k == 0 || k == 17) { return(cmd); }
    return(attach_compound_redirs(cmd));
}


fn parse_command_inner() -> u64 {
    if (consume_str("(") == 1) {
        u64 c = parse_list();
        u64 node = 0;
        expect_str(")");
        node = cmd_new(11);
        store_u64_at((u8*)sh:c_a, node, c);
        return(node);
    }
    if (at_str("{") == 1) {
        u64 c = 0;
        u64 node = 0;
        p_next_tok();
        c = parse_list();
        expect_str("}");
        node = cmd_new(12);
        store_u64_at((u8*)sh:c_a, node, c);
        return(node);
    }
    if (pk_kind() == 0) {
        u64 wid = tk_a_at(sh:p_pos);
        u64 sb = word_str_sb(wid);
        u64 sptr = sb_ptr(sb);
        u64 slen = sb_len(sb);
        if (str_eq_lit(sptr, slen, "if") == 1) { return(parse_if()); }
        if (str_eq_lit(sptr, slen, "for") == 1) { return(parse_for()); }
        if (str_eq_lit(sptr, slen, "select") == 1) { return(parse_select()); }
        if (str_eq_lit(sptr, slen, "while") == 1) { return(parse_while_like(0)); }
        if (str_eq_lit(sptr, slen, "until") == 1) { return(parse_while_like(1)); }
        if (str_eq_lit(sptr, slen, "case") == 1) { return(parse_case()); }
        if (str_eq_lit(sptr, slen, "coproc") == 1) { return(parse_coproc()); }
        if (str_eq_lit(sptr, slen, "function") == 1) { return(parse_function_keyword()); }
        if (str_eq_lit(sptr, slen, "[[") == 1) { return(parse_double_bracket()); }
        if (tk_kind_at(sh:p_pos + 1) == 2 && tk_kind_at(sh:p_pos + 2) == 2) {
            u64 b1 = load_u64_at((u8*)sh:tok_b, sh:p_pos + 1);
            u64 c1 = load_u64_at((u8*)sh:tok_c, sh:p_pos + 1);
            u64 b2 = load_u64_at((u8*)sh:tok_b, sh:p_pos + 2);
            u64 c2 = load_u64_at((u8*)sh:tok_c, sh:p_pos + 2);
            if (str_eq_lit(b1, c1, "(") == 1 && str_eq_lit(b2, c2, ")") == 1) {
                return(parse_function_named(dup_bytes(sptr, slen), slen));
            }
        }
        if (tk_kind_at(sh:p_pos + 1) == 0) {
            u64 wid2 = tk_a_at(sh:p_pos + 1);
            if (load_u64_at((u8*)sh:w_np, wid2) == 1) {
                u64 pid = word_top_pid(wid2, 0);
                if (load_u64_at((u8*)sh:p_kind, pid) == 0 && str_eq_lit(load_u64_at((u8*)sh:p_ptr, pid), load_u64_at((u8*)sh:p_len, pid), "{") == 1) {
                    return(parse_function_no_paren(dup_bytes(sptr, slen), slen));
                }
            }
        }
    }
    return(parse_simple());
}

fn parse_if() -> u64 {
    u64 cond = 0;
    u64 then_c = 0;
    u64 else_c = 0;
    u64 has_else = 0;
    u64 node = 0;
    p_next_tok();
    cond = parse_list();
    expect_str("then");
    consume_newlines();
    then_c = parse_list();
    else_c = parse_else();
    if (else_c != 18446744073709551615) { has_else = 1; }
    expect_str("fi");
    node = cmd_new(3);
    store_u64_at((u8*)sh:c_a, node, cond);
    store_u64_at((u8*)sh:c_b, node, then_c);
    store_u64_at((u8*)sh:c_c, node, else_c);
    store_u64_at((u8*)sh:c_d, node, has_else);
    return(node);
}

fn parse_else() -> u64 {
    u64 none = 18446744073709551615;
    if (consume_str("elif") == 1) {
        u64 cond = parse_list();
        u64 then_c = 0;
        u64 else_c = 0;
        u64 has_else = 0;
        u64 node = 0;
        expect_str("then");
        consume_newlines();
        then_c = parse_list();
        else_c = parse_else();
        if (else_c != none) { has_else = 1; }
        node = cmd_new(3);
        store_u64_at((u8*)sh:c_a, node, cond);
        store_u64_at((u8*)sh:c_b, node, then_c);
        store_u64_at((u8*)sh:c_c, node, else_c);
        store_u64_at((u8*)sh:c_d, node, has_else);
        return(node);
    }
    if (consume_str("else") == 1) {
        consume_newlines();
        return(parse_list());
    }
    return(none);
}

fn parse_coproc() -> u64 {
    u64 has_name = 0;
    u64 nptr = 0;
    u64 nlen = 0;
    u64 node = 0;
    p_next_tok();
    if (pk_kind() == 0 && at_word_str("{") == 0) {
        expect_word();
        has_name = 1;
        nptr = sh:ew_ptr;
        nlen = sh:ew_len;
    }
    if (at_str("{") == 1) {
        u64 body = 0;
        p_next_tok();
        consume_newlines();
        body = parse_list();
        expect_str("}");
        node = cmd_new(15);
        store_u64_at((u8*)sh:c_a, node, nptr);
        store_u64_at((u8*)sh:c_b, node, nlen);
        store_u64_at((u8*)sh:c_c, node, has_name);
        store_u64_at((u8*)sh:c_d, node, body);
        return(node);
    }
    if (1) {
        u64 wf = sh:wl_len;
        u64 body = 0;
        while (pk_kind() == 0) {
            wl_push(tk_a_at(sh:p_pos));
            p_next_tok();
        }
        body = cmd_new(0);
        store_u64_at((u8*)sh:c_a, body, sh:asg_len);
        store_u64_at((u8*)sh:c_b, body, 0);
        store_u64_at((u8*)sh:c_c, body, wf);
        store_u64_at((u8*)sh:c_d, body, sh:wl_len - wf);
        store_u64_at((u8*)sh:c_e, body, sh:r_len);
        store_u64_at((u8*)sh:c_f, body, 0);
        node = cmd_new(15);
        store_u64_at((u8*)sh:c_a, node, nptr);
        store_u64_at((u8*)sh:c_b, node, nlen);
        store_u64_at((u8*)sh:c_c, node, has_name);
        store_u64_at((u8*)sh:c_d, node, body);
        return(node);
    }
}

fn parse_cfor_check() -> u64 {
    // Returns 1 if current word is ((...)) C-style for header; sets sl_* parts.
    u64 sb = 0;
    u64 slen = 0;
    if (pk_kind() != 0) { return(0); }
    sb = word_str_sb(tk_a_at(sh:p_pos));
    slen = sb_len(sb);
    if (slen < 4) { return(0); }
    if (sb_byte(sb, 0) != 40 || sb_byte(sb, 1) != 40) { return(0); }
    if (sb_byte(sb, slen - 1) != 41 || sb_byte(sb, slen - 2) != 41) { return(0); }
    split_top_level_semicolons(sb_ptr(sb) + 2, slen - 4);
    return(1);
}

fn parse_for() -> u64 {
    u64 node = 0;
    u64 body = 0;
    p_next_tok();
    if (parse_cfor_check() == 1) {
        p_next_tok();
        consume_str(";");
        consume_newlines();
        expect_str("do");
        body = parse_list();
        expect_str("done");
        node = cmd_new(6);
        if (sh:sl_n > 0) {
            store_u64_at((u8*)sh:c_a, node, load_u64_at((u8*)sh:sl_ptr, 0));
            store_u64_at((u8*)sh:c_b, node, load_u64_at((u8*)sh:sl_len, 0));
            store_u64_at((u8*)sh:c_c, node, 1);
        }
        if (sh:sl_n > 1) {
            store_u64_at((u8*)sh:c_d, node, load_u64_at((u8*)sh:sl_ptr, 1));
            store_u64_at((u8*)sh:c_e, node, load_u64_at((u8*)sh:sl_len, 1));
            store_u64_at((u8*)sh:c_f, node, 1);
        }
        if (sh:sl_n > 2) {
            store_u64_at((u8*)sh:c_g, node, load_u64_at((u8*)sh:sl_ptr, 2));
            store_u64_at((u8*)sh:c_h, node, load_u64_at((u8*)sh:sl_len, 2));
            store_u64_at((u8*)sh:c_i, node, 1);
        }
        store_u64_at((u8*)sh:c_j, node, body);
        return(node);
    }
    if (1) {
        u64 wf = 0;
        u64 wcount = 0;
        u64 var_ptr = 0;
        u64 var_len = 0;
        expect_word();
        var_ptr = sh:ew_ptr;
        var_len = sh:ew_len;
        wf = sh:wl_len;
        consume_newlines();
        if (consume_str("in") == 1) {
            while (pk_kind() == 0 && at_str("do") == 0) {
                wl_push(expect_word_obj());
            }
            consume_str(";");
            consume_newlines();
        }
        expect_str("do");
        wcount = sh:wl_len - wf;
        body = parse_list();
        expect_str("done");
        node = cmd_new(4);
        store_u64_at((u8*)sh:c_a, node, var_ptr);
        store_u64_at((u8*)sh:c_b, node, var_len);
        store_u64_at((u8*)sh:c_c, node, wf);
        store_u64_at((u8*)sh:c_d, node, wcount);
        store_u64_at((u8*)sh:c_e, node, body);
        return(node);
    }
}

fn parse_select() -> u64 {
    u64 node = 0;
    u64 body = 0;
    u64 wf = 0;
    u64 wcount = 0;
    u64 var_ptr = 0;
    u64 var_len = 0;
    p_next_tok();
    expect_word();
    var_ptr = sh:ew_ptr;
    var_len = sh:ew_len;
    wf = sh:wl_len;
    consume_newlines();
    if (consume_str("in") == 1) {
        while (pk_kind() == 0 && at_str("do") == 0) {
            wl_push(expect_word_obj());
        }
        consume_str(";");
        consume_newlines();
    }
    expect_str("do");
    wcount = sh:wl_len - wf;
    body = parse_list();
    expect_str("done");
    node = cmd_new(5);
    store_u64_at((u8*)sh:c_a, node, var_ptr);
    store_u64_at((u8*)sh:c_b, node, var_len);
    store_u64_at((u8*)sh:c_c, node, wf);
    store_u64_at((u8*)sh:c_d, node, wcount);
    store_u64_at((u8*)sh:c_e, node, body);
    return(node);
}

fn parse_while_like(u64 is_until) -> u64 {
    u64 cond = 0;
    u64 body = 0;
    u64 node = 0;
    p_next_tok();
    cond = parse_list();
    expect_str("do");
    body = parse_list();
    expect_str("done");
    if (is_until == 1) {
        node = cmd_new(8);
    } else {
        node = cmd_new(7);
    }
    store_u64_at((u8*)sh:c_a, node, cond);
    store_u64_at((u8*)sh:c_b, node, body);
    return(node);
}

fn parse_case() -> u64 {
    u64 word = 0;
    u64 arms_first = sh:arm_len;
    u64 node = 0;
    p_next_tok();
    word = expect_word_obj();
    consume_newlines();
    expect_str("in");
    consume_newlines();
    while (at_str("esac") == 0 && pk_kind() != 5) {
        u64 pats = ub_new();
        u64 cmd = 0;
        u64 sep = 0;
        u64 pf = 0;
        u64 pi = 0;
        consume_str("(");
        ub_push(pats, expect_word_obj());
        while (consume_str("|") == 1) {
            ub_push(pats, expect_word_obj());
        }
        expect_str(")");
        consume_newlines();
        cmd = parse_list();
        if (consume_str(";;&") == 1) {
            sep = 2;
        } else if (consume_str(";&") == 1) {
            sep = 1;
        } else {
            consume_str(";;");
            sep = 0;
        }
        consume_newlines();
        pf = sh:wl_len;
        while (pi < ub_len(pats)) {
            wl_push(ub_at(pats, pi));
            pi = pi + 1;
        }
        arm_push(pf, ub_len(pats), cmd, sep);
    }
    p_next_tok();
    node = cmd_new(9);
    store_u64_at((u8*)sh:c_a, node, word);
    store_u64_at((u8*)sh:c_b, node, arms_first);
    store_u64_at((u8*)sh:c_c, node, sh:arm_len - arms_first);
    return(node);
}

fn parse_function_named(u64 name_ptr, u64 name_len) -> u64 {
    u64 body = 0;
    u64 node = 0;
    p_next_tok();
    p_next_tok();
    p_next_tok();
    consume_newlines();
    body = parse_command();
    node = cmd_new(10);
    store_u64_at((u8*)sh:c_a, node, name_ptr);
    store_u64_at((u8*)sh:c_b, node, name_len);
    store_u64_at((u8*)sh:c_c, node, body);
    return(node);
}

fn parse_function_no_paren(u64 name_ptr, u64 name_len) -> u64 {
    u64 body = 0;
    u64 node = 0;
    p_next_tok();
    body = parse_command();
    node = cmd_new(10);
    store_u64_at((u8*)sh:c_a, node, name_ptr);
    store_u64_at((u8*)sh:c_b, node, name_len);
    store_u64_at((u8*)sh:c_c, node, body);
    return(node);
}

fn parse_function_keyword() -> u64 {
    u64 body = 0;
    u64 node = 0;
    u64 nptr = 0;
    u64 nlen = 0;
    p_next_tok();
    expect_word();
    nptr = sh:ew_ptr;
    nlen = sh:ew_len;
    if (consume_str("(") == 1) {
        expect_str(")");
    }
    consume_newlines();
    body = parse_command();
    node = cmd_new(10);
    store_u64_at((u8*)sh:c_a, node, nptr);
    store_u64_at((u8*)sh:c_b, node, nlen);
    store_u64_at((u8*)sh:c_c, node, body);
    return(node);
}

fn is_cond_unary_op_str(u64 ptr, u64 len) -> u64 {
    if (str_eq_lit(ptr, len, "-z") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-n") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-e") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-f") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-d") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-h") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-L") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-s") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-r") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-w") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-x") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-b") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-c") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-p") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-S") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-t") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-u") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-g") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-k") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-G") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-N") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-O") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-v") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-R") == 1) { return(1); }
    if (str_eq_lit(ptr, len, "-o") == 1) { return(1); }
    return(0);
}


fn parse_cond_or() -> u64 {
    u64 left = parse_cond_and();
    while (1) {
        u64 right = 0;
        u64 node = 0;
        consume_newlines();
        if (consume_str("||") == 0) { break; }
        consume_newlines();
        right = parse_cond_and();
        node = ce_new(0);
        store_u64_at((u8*)sh:ce_a, node, left);
        store_u64_at((u8*)sh:ce_b, node, right);
        left = node;
    }
    return(left);
}

fn parse_cond_and() -> u64 {
    u64 left = parse_cond_primary();
    while (1) {
        u64 right = 0;
        u64 node = 0;
        consume_newlines();
        if (consume_str("&&") == 0) { break; }
        consume_newlines();
        right = parse_cond_primary();
        node = ce_new(1);
        store_u64_at((u8*)sh:ce_a, node, left);
        store_u64_at((u8*)sh:ce_b, node, right);
        left = node;
    }
    return(left);
}

fn parse_cond_primary() -> u64 {
    if (consume_word_str("!") == 1) {
        u64 expr = 0;
        u64 node = 0;
        consume_newlines();
        expr = parse_cond_primary();
        node = ce_new(2);
        store_u64_at((u8*)sh:ce_a, node, expr);
        return(node);
    }
    consume_newlines();
    if (consume_str("(") == 1) {
        u64 expr = 0;
        u64 node = 0;
        consume_newlines();
        expr = parse_cond_or();
        consume_newlines();
        if (consume_str(")") == 0) {
            syntax_error_lit("expected ')' inside [[ condition");
        }
        node = ce_new(3);
        store_u64_at((u8*)sh:ce_a, node, expr);
        return(node);
    }
    return(parse_cond_test());
}

fn cond_op_try(u8* lit) -> u64 {
    if (consume_str("<") == 1) { return(1); }
    return(0);
}

fn parse_cond_test() -> u64 {
    u64 lhs = 0;
    u64 node = 0;
    consume_newlines();
    lhs = expect_word_obj();
    while (1) {
        if (at_word_str("]]") == 1) { break; }
        if (at_str("&&") == 1) { break; }
        if (at_str("||") == 1) { break; }
        if (at_str(")") == 1) { break; }
        if (consume_newline() == 1) { continue; }
        break;
    }
    if (at_word_str("]]") == 1 || at_str("&&") == 1 || at_str("||") == 1 || at_str(")") == 1) {
        node = ce_new(4);
        store_u64_at((u8*)sh:ce_op, node, dup_bytes((u64)"-n", 2));
        store_u64_at((u8*)sh:ce_oplen, node, 2);
        store_u64_at((u8*)sh:ce_w1, node, lhs);
        return(node);
    }
    if (1) {
        u64 lsb = word_str_sb(lhs);
        if (is_cond_unary_op_str(sb_ptr(lsb), sb_len(lsb)) == 1) {
            u64 rhs = 0;
            consume_newlines();
            rhs = expect_word_obj();
            node = ce_new(4);
            store_u64_at((u8*)sh:ce_op, node, dup_bytes(sb_ptr(lsb), sb_len(lsb)));
            store_u64_at((u8*)sh:ce_oplen, node, sb_len(lsb));
            store_u64_at((u8*)sh:ce_w1, node, rhs);
            return(node);
        }
    }
    if (1) {
        u64 optr = 0;
        u64 olen = 0;
        u64 rhs = 0;
        if (consume_str("<") == 1) {
            optr = dup_bytes((u64)"<", 1);
            olen = 1;
        } else if (consume_str(">") == 1) {
            optr = dup_bytes((u64)">", 1);
            olen = 1;
        } else if (consume_word_str("==") == 1) {
            optr = dup_bytes((u64)"==", 2);
            olen = 2;
        } else if (consume_word_str("=") == 1) {
            optr = dup_bytes((u64)"=", 1);
            olen = 1;
        } else if (consume_word_str("!=") == 1) {
            optr = dup_bytes((u64)"!=", 2);
            olen = 2;
        } else if (consume_word_str("=~") == 1 || consume_str("=~") == 1) {
            optr = dup_bytes((u64)"=~", 2);
            olen = 2;
        } else if (consume_word_str("-eq") == 1) {
            optr = dup_bytes((u64)"-eq", 3);
            olen = 3;
        } else if (consume_word_str("-ne") == 1) {
            optr = dup_bytes((u64)"-ne", 3);
            olen = 3;
        } else if (consume_word_str("-lt") == 1) {
            optr = dup_bytes((u64)"-lt", 3);
            olen = 3;
        } else if (consume_word_str("-le") == 1) {
            optr = dup_bytes((u64)"-le", 3);
            olen = 3;
        } else if (consume_word_str("-gt") == 1) {
            optr = dup_bytes((u64)"-gt", 3);
            olen = 3;
        } else if (consume_word_str("-ge") == 1) {
            optr = dup_bytes((u64)"-ge", 3);
            olen = 3;
        } else if (consume_word_str("-nt") == 1) {
            optr = dup_bytes((u64)"-nt", 3);
            olen = 3;
        } else if (consume_word_str("-ot") == 1) {
            optr = dup_bytes((u64)"-ot", 3);
            olen = 3;
        } else if (consume_word_str("-ef") == 1) {
            optr = dup_bytes((u64)"-ef", 3);
            olen = 3;
        } else {
            syntax_error_lit("expected operator inside [[ condition");
            node = ce_new(4);
            store_u64_at((u8*)sh:ce_op, node, dup_bytes((u64)"-n", 2));
            store_u64_at((u8*)sh:ce_oplen, node, 2);
            store_u64_at((u8*)sh:ce_w1, node, lhs);
            return(node);
        }
        consume_newlines();
        if (str_eq_lit(optr, olen, "=~") == 1) {
            u64 text = sb_new();
            u64 wid = 0;
            while (1) {
                u64 k = pk_kind();
                if (k == 0) {
                    if (at_word_str("]]") == 1) { break; }
                    if (1) {
                        u64 wsb = word_str_sb(tk_a_at(sh:p_pos));
                        sb_putn(text, sb_ptr(wsb), sb_len(wsb));
                    }
                    p_next_tok();
                    continue;
                }
                if (k == 2) {
                    u64 b = load_u64_at((u8*)sh:tok_b, sh:p_pos);
                    u64 c = load_u64_at((u8*)sh:tok_c, sh:p_pos);
                    if (str_eq_lit(b, c, "&&") == 1 || str_eq_lit(b, c, "||") == 1 || str_eq_lit(b, c, ";") == 1) { break; }
                    sb_putn(text, b, c);
                    p_next_tok();
                    continue;
                }
                break;
            }
            wid = word_new();
            part_new(0, dup_bytes(sb_ptr(text), sb_len(text)), sb_len(text));
            word_finish(wid);
            rhs = wid;
        } else {
            rhs = expect_word_obj();
        }
        consume_newlines();
        node = ce_new(5);
        store_u64_at((u8*)sh:ce_op, node, optr);
        store_u64_at((u8*)sh:ce_oplen, node, olen);
        store_u64_at((u8*)sh:ce_w1, node, lhs);
        store_u64_at((u8*)sh:ce_w2, node, rhs);
        return(node);
    }
}

fn parse_double_bracket() -> u64 {
    u64 expr = 0;
    u64 node = 0;
    p_next_tok();
    consume_newlines();
    expr = parse_cond_or();
    consume_newlines();
    if (consume_word_str("]]") == 0) {
        syntax_error_lit("expected ']]'");
    }
    node = cmd_new(14);
    store_u64_at((u8*)sh:c_a, node, expr);
    return(node);
}

// ---------- AST dump (Rust Debug format) ----------
fn dump_wl_range(u64 first, u64 cnt) {
    u64 i = 0;
    dump_putc(91);
    while (i < cnt) {
        if (i > 0) { dump_puts(", "); }
        dump_word(load_u64_at((u8*)sh:wl_ptr, first + i));
        i = i + 1;
    }
    dump_putc(93);
}

fn dump_asg(u64 aid) {
    u64 kind = load_u64_at((u8*)sh:asg_kind, aid);
    u64 np = load_u64_at((u8*)sh:asg_np, aid);
    u64 nl = load_u64_at((u8*)sh:asg_nl, aid);
    u64 w = load_u64_at((u8*)sh:asg_w, aid);
    u64 wc = load_u64_at((u8*)sh:asg_wc, aid);
    if (kind == 0) {
        dump_puts("Scalar(");
        dump_str(np, nl);
        dump_puts(", ");
        dump_word(w);
        dump_putc(41);
        return;
    }
    if (kind == 1) {
        dump_puts("ScalarAppend(");
        dump_str(np, nl);
        dump_puts(", ");
        dump_word(w);
        dump_putc(41);
        return;
    }
    if (kind == 2) {
        dump_puts("Array(");
        dump_str(np, nl);
        dump_puts(", ");
        dump_wl_range(w, wc);
        dump_putc(41);
        return;
    }
    dump_puts("ArrayAppend(");
    dump_str(np, nl);
    dump_puts(", ");
    dump_wl_range(w, wc);
    dump_putc(41);
}

fn dump_redir(u64 rid) {
    u64 kind = load_u64_at((u8*)sh:r_kind, rid);
    u64 fdhas = load_u64_at((u8*)sh:r_fdhas, rid);
    u64 fd = load_u64_at((u8*)sh:r_fd, rid);
    u64 word = load_u64_at((u8*)sh:r_word, rid);
    u64 strip = load_u64_at((u8*)sh:r_strip, rid);
    u64 quoted = load_u64_at((u8*)sh:r_quoted, rid);
    u64 body = load_u64_at((u8*)sh:r_body, rid);
    u64 bodylen = load_u64_at((u8*)sh:r_bodylen, rid);
    if (kind == 7) {
        dump_puts("OutErr(");
        dump_word(word);
        dump_putc(41);
        return;
    }
    if (kind == 8) {
        dump_puts("OutErrAppend(");
        dump_word(word);
        dump_putc(41);
        return;
    }
    if (kind == 9) {
        dump_puts("HereString(");
        dump_word(word);
        dump_putc(41);
        return;
    }
    if (kind == 0) { dump_puts("Out("); }
    else if (kind == 1) { dump_puts("In("); }
    else if (kind == 2) { dump_puts("Append("); }
    else if (kind == 3) { dump_puts("Here("); }
    else if (kind == 4) { dump_puts("DupOut("); }
    else if (kind == 5) { dump_puts("DupIn("); }
    else if (kind == 6) { dump_puts("ReadWrite("); }
    if (fdhas == 1) {
        u8 nb[24];
        dump_puts("Some(");
        utoa(fd, nb*adr);
        dump_puts(nb*adr);
        dump_putc(41);
    } else {
        dump_puts("None");
    }
    dump_puts(", ");
    dump_word(word);
    if (kind == 3) {
        dump_puts(", ");
        if (strip == 1) { dump_puts("true"); } else { dump_puts("false"); }
        dump_puts(", ");
        if (quoted == 1) { dump_puts("true"); } else { dump_puts("false"); }
        dump_puts(", ");
        if (body != 0) {
            dump_puts("Some(");
            dump_str(body, bodylen);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
    }
    dump_putc(41);
}

fn dump_redir_list(u64 first, u64 cnt) {
    u64 i = 0;
    dump_putc(91);
    while (i < cnt) {
        if (i > 0) { dump_puts(", "); }
        dump_redir(first + i);
        i = i + 1;
    }
    dump_putc(93);
}

fn dump_ce(u64 eid) {
    u64 kind = load_u64_at((u8*)sh:ce_kind, eid);
    u64 a = load_u64_at((u8*)sh:ce_a, eid);
    u64 b = load_u64_at((u8*)sh:ce_b, eid);
    if (kind == 0) {
        dump_puts("Or(");
        dump_ce(a);
        dump_puts(", ");
        dump_ce(b);
        dump_putc(41);
        return;
    }
    if (kind == 1) {
        dump_puts("And(");
        dump_ce(a);
        dump_puts(", ");
        dump_ce(b);
        dump_putc(41);
        return;
    }
    if (kind == 2) {
        dump_puts("Not(");
        dump_ce(a);
        dump_putc(41);
        return;
    }
    if (kind == 3) {
        dump_puts("Paren(");
        dump_ce(a);
        dump_putc(41);
        return;
    }
    if (kind == 4) {
        dump_puts("Unary(");
        dump_str(load_u64_at((u8*)sh:ce_op, eid), load_u64_at((u8*)sh:ce_oplen, eid));
        dump_puts(", ");
        dump_word(load_u64_at((u8*)sh:ce_w1, eid));
        dump_putc(41);
        return;
    }
    dump_puts("Binary(");
    dump_str(load_u64_at((u8*)sh:ce_op, eid), load_u64_at((u8*)sh:ce_oplen, eid));
    dump_puts(", ");
    dump_word(load_u64_at((u8*)sh:ce_w1, eid));
    dump_puts(", ");
    dump_word(load_u64_at((u8*)sh:ce_w2, eid));
    dump_putc(41);
}

fn dump_cmd(u64 cid) {
    u64 kind = load_u64_at((u8*)sh:c_kind, cid);
    u64 a = load_u64_at((u8*)sh:c_a, cid);
    u64 b = load_u64_at((u8*)sh:c_b, cid);
    u64 c = load_u64_at((u8*)sh:c_c, cid);
    u64 d = load_u64_at((u8*)sh:c_d, cid);
    if (kind == 17) {
        dump_puts("Empty");
        return;
    }
    if (kind == 0) {
        u64 e = load_u64_at((u8*)sh:c_e, cid);
        u64 f = load_u64_at((u8*)sh:c_f, cid);
        u64 i = 0;
        dump_puts("Simple([");
        while (i < b) {
            if (i > 0) { dump_puts(", "); }
            dump_asg(a + i);
            i = i + 1;
        }
        dump_puts("], ");
        dump_wl_range(c, d);
        dump_puts(", ");
        dump_redir_list(e, f);
        dump_putc(41);
        return;
    }
    if (kind == 1) {
        u64 i = 0;
        dump_puts("Pipeline([");
        while (i < b) {
            if (i > 0) { dump_puts(", "); }
            dump_cmd(load_u64_at((u8*)sh:cl_ptr, a + i));
            i = i + 1;
        }
        dump_puts("])");
        return;
    }
    if (kind == 2) {
        u64 i = 0;
        dump_puts("List([");
        while (i < b) {
            u64 opptr = load_u64_at((u8*)sh:lp_opptr, a + i);
            u64 oplen = load_u64_at((u8*)sh:lp_oplen, a + i);
            if (i > 0) { dump_puts(", "); }
            dump_putc(40);
            dump_cmd(load_u64_at((u8*)sh:lp_cmd, a + i));
            dump_puts(", ");
            if (oplen != 0) {
                dump_puts("Some(");
                dump_str(opptr, oplen);
                dump_putc(41);
            } else {
                dump_puts("None");
            }
            dump_putc(41);
            i = i + 1;
        }
        dump_puts("])");
        return;
    }
    if (kind == 3) {
        dump_puts("If(");
        dump_cmd(a);
        dump_puts(", ");
        dump_cmd(b);
        dump_puts(", ");
        if (d == 1) {
            dump_puts("Some(");
            dump_cmd(c);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
        dump_putc(41);
        return;
    }
    if (kind == 4 || kind == 5) {
        u64 body = load_u64_at((u8*)sh:c_e, cid);
        if (kind == 4) { dump_puts("For("); } else { dump_puts("Select("); }
        dump_str(a, b);
        dump_puts(", ");
        dump_wl_range(c, d);
        dump_puts(", ");
        dump_cmd(body);
        dump_putc(41);
        return;
    }
    if (kind == 6) {
        u64 e2 = load_u64_at((u8*)sh:c_e, cid);
        u64 f = load_u64_at((u8*)sh:c_f, cid);
        u64 g = load_u64_at((u8*)sh:c_g, cid);
        u64 h = load_u64_at((u8*)sh:c_h, cid);
        u64 ii = load_u64_at((u8*)sh:c_i, cid);
        u64 j = load_u64_at((u8*)sh:c_j, cid);
        dump_puts("CFor(");
        if (c == 1) {
            dump_puts("Some(");
            dump_str(a, b);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
        dump_puts(", ");
        if (f == 1) {
            dump_puts("Some(");
            dump_str(d, e2);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
        dump_puts(", ");
        if (ii == 1) {
            dump_puts("Some(");
            dump_str(g, h);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
        dump_puts(", ");
        dump_cmd(j);
        dump_putc(41);
        return;
    }
    if (kind == 7 || kind == 8) {
        if (kind == 7) { dump_puts("While("); } else { dump_puts("Until("); }
        dump_cmd(a);
        dump_puts(", ");
        dump_cmd(b);
        dump_putc(41);
        return;
    }
    if (kind == 9) {
        u64 i = 0;
        dump_puts("Case(");
        dump_word(a);
        dump_puts(", [");
        while (i < c) {
            u64 arm = b + i;
            if (i > 0) { dump_puts(", "); }
            dump_putc(40);
            dump_wl_range(load_u64_at((u8*)sh:arm_pf, arm), load_u64_at((u8*)sh:arm_pc, arm));
            dump_puts(", ");
            dump_cmd(load_u64_at((u8*)sh:arm_cmd, arm));
            dump_puts(", ");
            if (load_u64_at((u8*)sh:arm_sep, arm) == 1) {
                dump_puts("Fallthrough");
            } else if (load_u64_at((u8*)sh:arm_sep, arm) == 2) {
                dump_puts("TestNext");
            } else {
                dump_puts("Break");
            }
            dump_putc(41);
            i = i + 1;
        }
        dump_puts("])");
        return;
    }
    if (kind == 10) {
        dump_puts("Function(");
        dump_str(a, b);
        dump_puts(", ");
        dump_cmd(c);
        dump_putc(41);
        return;
    }
    if (kind == 11) {
        dump_puts("Subshell(");
        dump_cmd(a);
        dump_putc(41);
        return;
    }
    if (kind == 12) {
        dump_puts("Brace(");
        dump_cmd(a);
        dump_putc(41);
        return;
    }
    if (kind == 13) {
        dump_puts("Not(");
        dump_cmd(a);
        dump_putc(41);
        return;
    }
    if (kind == 14) {
        dump_puts("Cond(");
        dump_ce(a);
        dump_putc(41);
        return;
    }
    if (kind == 15) {
        dump_puts("Coproc(");
        if (c == 1) {
            dump_puts("Some(");
            dump_str(a, b);
            dump_putc(41);
        } else {
            dump_puts("None");
        }
        dump_puts(", ");
        dump_cmd(d);
        dump_putc(41);
        return;
    }
    if (kind == 16) {
        dump_puts("Redirect(");
        dump_cmd(a);
        dump_puts(", ");
        dump_redir_list(b, c);
        dump_putc(41);
        return;
    }
}

fn parse_all() -> u64 {
    sh:p_pos = sh:tok_base;
    sh:p_err = 0;
    sh:p_errptr = 0;
    return(parse_list());
}

// ---------- string map (open addressing, FNV-1a) ----------
// Header: [buckets_ptr, cap, len]; bucket stride 5: [kptr,klen,vptr,vlen,state]
fn map_new() -> u64 {
    u8* h = malloc(24);
    u8* b = malloc(64 * 40);
    if (h == null || b == null) { return(0); }
    memset(b, 0, 64 * 40);
    store_u64_at(h, 0, (u64)b);
    store_u64_at(h, 1, 64);
    store_u64_at(h, 2, 0);
    return((u64)h);
}

fn byte_at(u64 ptr, u64 idx) -> u8 {
    u8* p = (u8*)ptr;
    return(p[idx]);
}

fn map_hash(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 h = 14695981039346656037;
    u64 i = 0;
    while (i < len) {
        h = h ^ (u64)s[i];
        h = h * 1099511628211;
        i = i + 1;
    }
    return(h);
}

fn map_find_slot(u64 base, u64 kptr, u64 klen) {
    u8* buckets = (u8*)load_u64_at((u8*)base, 0);
    u64 cap = load_u64_at((u8*)base, 1);
    u64 mask = cap - 1;
    u64 idx = map_hash(kptr, klen) & mask;
    sh:mf_found = 0;
    sh:mf_slot = idx;
    while (1) {
        u64 state = load_u64_at(buckets, idx * 5 + 4);
        if (state == 0) {
            sh:mf_slot = idx;
            return;
        }
        if (state == 1) {
            u64 ek = load_u64_at(buckets, idx * 5);
            u64 ekl = load_u64_at(buckets, idx * 5 + 1);
            if (ekl == klen && (klen == 0 || memcmp((u8*)ek, (u8*)kptr, klen) == 0)) {
                sh:mf_found = 1;
                sh:mf_slot = idx;
                return;
            }
        }
        idx = (idx + 1) & mask;
    }
}

fn map_get(u64 base, u64 kptr, u64 klen) -> u64 {
    u8* buckets = (u8*)load_u64_at((u8*)base, 0);
    sh:gm_found = 0;
    sh:gm_vptr = 0;
    sh:gm_vlen = 0;
    if (base == 0) { return(0); }
    map_find_slot(base, kptr, klen);
    if (sh:mf_found == 1) {
        sh:gm_found = 1;
        sh:gm_vptr = load_u64_at(buckets, sh:mf_slot * 5 + 2);
        sh:gm_vlen = load_u64_at(buckets, sh:mf_slot * 5 + 3);
        return(1);
    }
    return(0);
}

fn map_rehash(u64 base, u64 ncap) {
    u8* oldb = (u8*)load_u64_at((u8*)base, 0);
    u64 oldcap = load_u64_at((u8*)base, 1);
    u8* nb = malloc(ncap * 40);
    u64 i = 0;
    u64 mask = ncap - 1;
    if (nb == null) { return; }
    memset(nb, 0, ncap * 40);
    while (i < oldcap) {
        if (load_u64_at(oldb, i * 5 + 4) == 1) {
            u64 kptr = load_u64_at(oldb, i * 5);
            u64 klen = load_u64_at(oldb, i * 5 + 1);
            u64 idx = map_hash(kptr, klen) & mask;
            while (load_u64_at(nb, idx * 5 + 4) == 1) {
                idx = (idx + 1) & mask;
            }
            store_u64_at(nb, idx * 5, kptr);
            store_u64_at(nb, idx * 5 + 1, klen);
            store_u64_at(nb, idx * 5 + 2, load_u64_at(oldb, i * 5 + 2));
            store_u64_at(nb, idx * 5 + 3, load_u64_at(oldb, i * 5 + 3));
            store_u64_at(nb, idx * 5 + 4, 1);
        }
        i = i + 1;
    }
    store_u64_at((u8*)base, 0, (u64)nb);
    store_u64_at((u8*)base, 1, ncap);
    mfree(oldb);
}

fn map_set(u64 base, u64 kptr, u64 klen, u64 vptr, u64 vlen) {
    u8* buckets = (u8*)load_u64_at((u8*)base, 0);
    u64 cap = load_u64_at((u8*)base, 1);
    u64 len = load_u64_at((u8*)base, 2);
    u64 slot = 0;
    if ((len + 1) * 10 > cap * 7) {
        map_rehash(base, cap * 2);
        buckets = (u8*)load_u64_at((u8*)base, 0);
    }
    map_find_slot(base, kptr, klen);
    slot = sh:mf_slot;
    if (sh:mf_found == 1) {
        u64 oldv = load_u64_at(buckets, slot * 5 + 2);
        store_u64_at(buckets, slot * 5 + 2, dup_bytes(vptr, vlen));
        store_u64_at(buckets, slot * 5 + 3, vlen);
        if (oldv != 0) { mfree((u8*)oldv); }
        return;
    }
    store_u64_at(buckets, slot * 5, dup_bytes(kptr, klen));
    store_u64_at(buckets, slot * 5 + 1, klen);
    store_u64_at(buckets, slot * 5 + 2, dup_bytes(vptr, vlen));
    store_u64_at(buckets, slot * 5 + 3, vlen);
    store_u64_at(buckets, slot * 5 + 4, 1);
    store_u64_at((u8*)base, 2, len + 1);
}

fn map_remove(u64 base, u64 kptr, u64 klen) -> u64 {
    u8* buckets = (u8*)load_u64_at((u8*)base, 0);
    u64 len = load_u64_at((u8*)base, 2);
    if (base == 0) { return(0); }
    map_find_slot(base, kptr, klen);
    if (sh:mf_found == 0) { return(0); }
    store_u64_at(buckets, sh:mf_slot * 5 + 4, 2);
    store_u64_at((u8*)base, 2, len - 1);
    return(1);
}

fn map_len(u64 base) -> u64 {
    if (base == 0) { return(0); }
    return(load_u64_at((u8*)base, 2));
}

// Collect used keys into ub pairs (kptr,klen,...). Returns via ub pushes.
fn map_collect_keys(u64 base, u64 ub) {
    u8* buckets = (u8*)load_u64_at((u8*)base, 0);
    u64 cap = load_u64_at((u8*)base, 1);
    u64 i = 0;
    while (i < cap) {
        if (load_u64_at(buckets, i * 5 + 4) == 1) {
            ub_push(ub, dup_bytes(load_u64_at(buckets, i * 5), load_u64_at(buckets, i * 5 + 1)));
            ub_push(ub, load_u64_at(buckets, i * 5 + 1));
        }
        i = i + 1;
    }
}

fn str_cmp_bytes(u64 ap, u64 al, u64 bp, u64 bl) -> i64 {
    u64 n = al;
    u64 i = 0;
    u8* a = (u8*)ap;
    u8* b = (u8*)bp;
    if (bl < n) { n = bl; }
    while (i < n) {
        if (a[i] != b[i]) {
            if (a[i] < b[i]) { return(-1); }
            return(1);
        }
        i = i + 1;
    }
    if (al < bl) { return(-1); }
    if (al > bl) { return(1); }
    return(0);
}

// Sort ub key pairs (stride 2) ascending by key bytes (insertion sort).
fn sort_key_pairs(u64 ub) {
    u64 n = ub_len(ub) / 2;
    u64 i = 1;
    while (i < n) {
        u64 kp = ub_at(ub, i * 2);
        u64 kl = ub_at(ub, i * 2 + 1);
        u64 j = i;
        while (j > 0) {
            u64 pp = ub_at(ub, (j - 1) * 2);
            u64 pl = ub_at(ub, (j - 1) * 2 + 1);
            if (str_cmp_bytes(pp, pl, kp, kl) <= 0) { break; }
            store_u64_at((u8*)load_u64_at((u8*)ub, 0), j * 2, pp);
            store_u64_at((u8*)load_u64_at((u8*)ub, 0), j * 2 + 1, pl);
            j = j - 1;
        }
        store_u64_at((u8*)load_u64_at((u8*)ub, 0), j * 2, kp);
        store_u64_at((u8*)load_u64_at((u8*)ub, 0), j * 2 + 1, kl);
        i = i + 1;
    }
}

fn dec_dup(u64 v) -> u64 {
    u8 nb[24];
    utoa(v, nb*adr);
    return(dup_bytes(nb*adr, strlen(nb*adr)));
}

fn parse_usize_dec(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 v = 0;
    if (len == 0) { return(0); }
    if (s[0] == 43) {
        if (len == 1) { return(0); }
        i = 1;
    }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    return(v);
}

fn parse_i64_dec(u64 ptr, u64 len) -> i64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 neg = 0;
    i64 v = 0;
    if (len == 0) { return(0); }
    if (s[0] == 45) {
        neg = 1;
        i = 1;
        if (len == 1) { return(0); }
    } else if (s[0] == 43) {
        i = 1;
        if (len == 1) { return(0); }
    }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        v = v * 10 + (i64)(s[i] - 48);
        i = i + 1;
    }
    if (neg == 1) { return(0 - v); }
    return(v);
}

fn is_all_digits(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    if (len == 0) { return(0); }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn is_var_name_str(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    if (len == 0) { return(0); }
    if ((s[0] >= 65 && s[0] <= 90) || (s[0] >= 97 && s[0] <= 122) || s[0] == 95) {
    } else {
        return(0);
    }
    while (i < len) {
        u8 c = s[i];
        if ((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95) {
        } else {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

// Composite key into sb: base + \x01 + sub
fn comp_key(u64 sb, u64 bp, u64 bl, u64 sp, u64 sl) {
    sb_putn(sb, bp, bl);
    sb_putc(sb, 1);
    sb_putn(sb, sp, sl);
}

fn vars_init(u64 argc, u64 argv, u64 envp) {
    u64 i = 0;
    sh:m_vars = map_new();
    sh:m_exported = map_new();
    sh:m_namerefs = map_new();
    sh:m_attrs = map_new();
    sh:m_assoc = map_new();
    sh:m_assoc_names = map_new();
    sh:m_arrlen = map_new();
    sh:m_shopt = map_new();
    sh:m_readonly = map_new();
    sh:m_alias = map_new();
    sh:m_funcs = map_new();
    sh:m_traps = map_new();
    sh:m_hash = map_new();
    sh:m_hash_hits = map_new();
    sh:auxv_ptr = envp;
    sh:loc_maps = grow_u64arr(sh:loc_maps, sh:loc_cap, 64);
    if (sh:loc_cap == 0) { sh:loc_cap = 64; }
    sh:v_pid = sys_getpid();
    if (argc > 0) {
        u8* a0 = get_arg(argv, 0);
        sh:v_argv0 = dup_bytes((u64)a0, strlen(a0));
        sh:v_argv0len = strlen(a0);
    } else {
        sh:v_argv0 = dup_bytes((u64)"sfsh", 4);
        sh:v_argv0len = 4;
    }
    while (1) {
        u64 ep = load_u64_at((u8*)envp, i);
        u8* e = (u8*)ep;
        u64 j = 0;
        if (ep == 0) { break; }
        while (e[j] != 0 && e[j] != 61) { j = j + 1; }
        if (e[j] == 61) {
            map_set(sh:m_exported, ep, j, ep + j + 1, strlen(e + j + 1));
        }
        i = i + 1;
    }
}

fn vg_set(u64 ptr, u64 len) {
    sh:vg_found = 1;
    sh:vg_ptr = ptr;
    sh:vg_len = len;
}

fn vars_get_here(u64 nptr, u64 nlen) {
    u8* s = (u8*)nptr;
    u64 i = 0;
    u64 br = 18446744073709551615;
    sh:vg_found = 0;
    sh:vg_ptr = 0;
    sh:vg_len = 0;
    while (i < nlen) {
        if (s[i] == 91) {
            br = i;
            break;
        }
        i = i + 1;
    }
    if (br != 18446744073709551615 && nlen > 0 && s[nlen - 1] == 93) {
        u64 base_len = br;
        u64 idx_off = br + 1;
        u64 idx_len = nlen - br - 2;
        if (map_get(sh:m_assoc_names, nptr, base_len) == 1) {
            u64 ck = sb_new();
            comp_key(ck, nptr, base_len, nptr + idx_off, idx_len);
            if (map_get(sh:m_assoc, sb_ptr(ck), sb_len(ck)) == 1) {
                vg_set(sh:gm_vptr, sh:gm_vlen);
            } else {
                vg_set(dup_bytes((u64)"", 0), 0);
            }
            return;
        }
        if (map_get(sh:m_arrlen, nptr, base_len) == 1) {
            u64 idx = 0;
            u64 ck = sb_new();
            if (is_all_digits(nptr + idx_off, idx_len) == 1) {
                idx = parse_usize_dec(nptr + idx_off, idx_len);
            } else {
                u64 esb = sb_new();
                eval_arith_sb(esb, nptr + idx_off, idx_len);
                if (strict_i64(sb_ptr(esb), sb_len(esb)) == 1) {
                    i64 vv = parse_i64_dec(sb_ptr(esb), sb_len(esb));
                    if (vv >= 0) { idx = (u64)vv; }
                }
            }
            arr_elem_key(ck, nptr, base_len, idx);
            if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
                vg_set(sh:gm_vptr, sh:gm_vlen);
            } else {
                vg_set(dup_bytes((u64)"", 0), 0);
            }
            return;
        }
    }
    // specials (single-char and named)
    if (nlen == 1 && s[0] == 63) {
        u8 nb[24];
        utoa((u64)sh:v_status, nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (nlen == 1 && s[0] == 36) {
        u8 nb[24];
        utoa(sh:v_pid, nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (nlen == 1 && s[0] == 33) {
        u8 nb[24];
        utoa(sh:v_lastbg, nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (nlen == 1 && s[0] == 35) {
        u8 nb[24];
        utoa(sh:pos_n, nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (nlen == 1 && s[0] == 45) {
        u64 sb = sb_new();
        if (sh:opt_e == 1) { sb_putc(sb, 101); }
        if (sh:opt_u == 1) { sb_putc(sb, 117); }
        if (sh:opt_x == 1) { sb_putc(sb, 120); }
        if (sh:opt_f == 1) { sb_putc(sb, 102); }
        if (sh:opt_E == 1) { sb_putc(sb, 69); }
        if (sh:opt_p == 1) { sb_putc(sb, 112); }
        vg_set(dup_bytes(sb_ptr(sb), sb_len(sb)), sb_len(sb));
        return;
    }
    if (nlen == 1 && s[0] == 48) {
        vg_set(sh:v_argv0, sh:v_argv0len);
        return;
    }
    if (nlen == 1 && (s[0] == 64 || s[0] == 42)) {
        u64 sb = sb_new();
        u64 j = 0;
        while (j < sh:pos_n) {
            if (j > 0) { sb_putc(sb, 32); }
            sb_putn(sb, load_u64_at((u8*)sh:pos_ptr, j * 2), load_u64_at((u8*)sh:pos_len, j));
            j = j + 1;
        }
        vg_set(dup_bytes(sb_ptr(sb), sb_len(sb)), sb_len(sb));
        return;
    }
    if (is_all_digits(nptr, nlen) == 1) {
        u64 num = parse_usize_dec(nptr, nlen);
        if (num == 0) {
            vg_set(sh:v_argv0, sh:v_argv0len);
            return;
        }
        if (num >= 1 && num <= sh:pos_n) {
            vg_set(load_u64_at((u8*)sh:pos_ptr, (num - 1) * 2), load_u64_at((u8*)sh:pos_len, num - 1));
            return;
        }
        return;
    }
    if (br != 18446744073709551615 && nlen > 0 && s[nlen - 1] == 93) {
        if (str_eq_lit(nptr, br, "BASH_SOURCE") == 1) {
            vg_set(sh:v_argv0, sh:v_argv0len);
            return;
        }
        if (str_eq_lit(nptr, br, "BASH_LINENO") == 1) {
            vg_set(dup_bytes((u64)"1", 1), 1);
            return;
        }
        if (str_eq_lit(nptr, br, "FUNCNAME") == 1) {
            u64 idx = parse_usize_dec(nptr + br + 1, nlen - br - 2);
            if (idx < sh:fn_n) {
                vg_set(load_u64_at((u8*)sh:fn_ptr, (sh:fn_n - 1 - idx) * 2), load_u64_at((u8*)sh:fn_len, sh:fn_n - 1 - idx));
            }
            return;
        }
        return;
    }
    if (str_eq_lit(nptr, nlen, "FUNCNAME") == 1) {
        if (sh:fn_n > 0) {
            vg_set(load_u64_at((u8*)sh:fn_ptr, (sh:fn_n - 1) * 2), load_u64_at((u8*)sh:fn_len, sh:fn_n - 1));
        }
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_VERSION") == 1) {
        vg_set(dup_bytes((u64)"5.2.37(1)-release", 17), 17);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH") == 1) {
        vg_set(dup_bytes((u64)"/bin/bash", 9), 9);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASHOPTS") == 1) {
        u64 keys = ub_new();
        u64 sb = sb_new();
        u64 ki = 0;
        map_collect_keys(sh:m_shopt, keys);
        sort_key_pairs(keys);
        while (ki < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, ki * 2);
            u64 kl = ub_at(keys, ki * 2 + 1);
            if (map_get(sh:m_shopt, kp, kl) == 1 && sh:gm_vlen == 1 && byte_at(sh:gm_vptr, 0) == 49) {
                if (sb_len(sb) > 0) { sb_putc(sb, 58); }
                sb_putn(sb, kp, kl);
            }
            ki = ki + 1;
        }
        vg_set(dup_bytes(sb_ptr(sb), sb_len(sb)), sb_len(sb));
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASHPID") == 1) {
        u8 nb[24];
        utoa(sh:v_pid, nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_ALIASES") == 1 || str_eq_lit(nptr, nlen, "BASH_CMDS") == 1 || str_eq_lit(nptr, nlen, "BASH_EXECUTION_STRING") == 1 || str_eq_lit(nptr, nlen, "BASH_LOADABLES_PATH") == 1 || str_eq_lit(nptr, nlen, "BASH_MONOSECONDS") == 1) {
        vg_set(dup_bytes((u64)"", 0), 0);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_ARGC") == 1 || str_eq_lit(nptr, nlen, "BASH_ARGV") == 1 || str_eq_lit(nptr, nlen, "BASH_LINENO") == 1) {
        vg_set(dup_bytes((u64)"0", 1), 1);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_ARGV0") == 1 || str_eq_lit(nptr, nlen, "BASH_SOURCE") == 1 || str_eq_lit(nptr, nlen, "BASH_COMMAND") == 1) {
        vg_set(sh:v_argv0, sh:v_argv0len);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_SUBSHELL") == 1) {
        vg_set(dup_bytes((u64)"0", 1), 1);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_VERSINFO") == 1) {
        vg_set(dup_bytes((u64)"5", 1), 1);
        return;
    }
    if (str_eq_lit(nptr, nlen, "BASH_COMPAT") == 1) {
        vg_set(dup_bytes((u64)"5.2", 3), 3);
        return;
    }
    if (str_eq_lit(nptr, nlen, "OSTYPE") == 1) {
        vg_set(dup_bytes((u64)"linux-gnu", 9), 9);
        return;
    }
    if (str_eq_lit(nptr, nlen, "MACHTYPE") == 1) {
        vg_set(dup_bytes((u64)"x86_64-pc-linux-gnu", 19), 19);
        return;
    }
    if (str_eq_lit(nptr, nlen, "HOSTTYPE") == 1) {
        vg_set(dup_bytes((u64)"x86_64", 6), 6);
        return;
    }
    if (str_eq_lit(nptr, nlen, "EUID") == 1) {
        u8 nb[24];
        utoa(sys_geteuid(), nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (str_eq_lit(nptr, nlen, "UID") == 1) {
        u8 nb[24];
        utoa(sys_getuid(), nb*adr);
        vg_set(dup_bytes(nb*adr, strlen(nb*adr)), strlen(nb*adr));
        return;
    }
    if (map_get(sh:m_namerefs, nptr, nlen) == 1) {
        // handled by caller loop in vars_get
        sh:vg_found = 2;
        sh:vg_ptr = sh:gm_vptr;
        sh:vg_len = sh:gm_vlen;
        return;
    }
    if (1) {
        u64 fi = sh:loc_depth;
        while (fi > 0) {
            fi = fi - 1;
            if (map_get(load_u64_at((u8*)sh:loc_maps, fi), nptr, nlen) == 1) {
                vg_set(sh:gm_vptr, sh:gm_vlen);
                return;
            }
        }
    }
    if (map_get(sh:m_vars, nptr, nlen) == 1) {
        vg_set(sh:gm_vptr, sh:gm_vlen);
        return;
    }
    if (map_get(sh:m_exported, nptr, nlen) == 1) {
        vg_set(sh:gm_vptr, sh:gm_vlen);
        return;
    }
}

fn vars_get_wrapped(u64 nptr, u64 nlen) {
    u64 depth = 0;
    u64 cur_ptr = nptr;
    u64 cur_len = nlen;
    while (depth < 32) {
        vars_get_here(cur_ptr, cur_len);
        if (sh:vg_found == 2) {
            cur_ptr = sh:vg_ptr;
            cur_len = sh:vg_len;
            depth = depth + 1;
            continue;
        }
        return;
    }
    sh:vg_found = 0;
    sh:vg_ptr = 0;
    sh:vg_len = 0;
}

fn assoc_set_elem(u64 base, u64 blen, u64 kptr, u64 klen, u64 vptr, u64 vlen) {
    u64 ck = sb_new();
    comp_key(ck, base, blen, kptr, klen);
    map_set(sh:m_assoc, sb_ptr(ck), sb_len(ck), vptr, vlen);
    map_set(sh:m_assoc_names, base, blen, (u64)"1", 1);
}

fn assoc_get_elem(u64 base, u64 blen, u64 kptr, u64 klen) -> u64 {
    u64 ck = sb_new();
    comp_key(ck, base, blen, kptr, klen);
    return(map_get(sh:m_assoc, sb_ptr(ck), sb_len(ck)));
}

fn arr_len_of(u64 base, u64 blen) -> u64 {
    if (map_get(sh:m_arrlen, base, blen) == 1) {
        return(parse_usize_dec(sh:gm_vptr, sh:gm_vlen));
    }
    return(0);
}

fn arr_set_len(u64 base, u64 blen, u64 nlen2) {
    u64 d = dec_dup(nlen2);
    map_set(sh:m_arrlen, base, blen, d, strlen((u8*)d));
}

fn arr_elem_key(u64 sb, u64 base, u64 blen, u64 idx) {
    u64 d = dec_dup(idx);
    comp_key(sb, base, blen, d, strlen((u8*)d));
}

fn vars_set_force(u64 nptr, u64 nlen, u64 vptr, u64 vlen, u64 export_flag) {
    u8* s = (u8*)nptr;
    u64 i = 0;
    u64 br = 18446744073709551615;
    while (i < nlen) {
        if (s[i] == 91) {
            br = i;
            break;
        }
        i = i + 1;
    }
    if (br != 18446744073709551615 && nlen > 0 && s[nlen - 1] == 93) {
        u64 base_len = br;
        u64 idx_off = br + 1;
        u64 idx_len = nlen - br - 2;
        if ((idx_len == 1 && (s[idx_off] == 64 || s[idx_off] == 42)) == 0 && is_var_name_str(nptr, base_len) == 1) {
            if (map_get(sh:m_assoc_names, nptr, base_len) == 1) {
                assoc_set_elem(nptr, base_len, nptr + idx_off, idx_len, vptr, vlen);
                return;
            }
            if (1) {
                u64 idx = 0;
                u64 ck = sb_new();
                if (is_all_digits(nptr + idx_off, idx_len) == 1) {
                    idx = parse_usize_dec(nptr + idx_off, idx_len);
                } else {
                    u64 esb2 = sb_new();
                    eval_arith_sb(esb2, nptr + idx_off, idx_len);
                    if (strict_i64(sb_ptr(esb2), sb_len(esb2)) == 1) {
                        i64 vv2 = parse_i64_dec(sb_ptr(esb2), sb_len(esb2));
                        if (vv2 >= 0) { idx = (u64)vv2; }
                    }
                }
                if (idx >= arr_len_of(nptr, base_len)) {
                    arr_set_len(nptr, base_len, idx + 1);
                }
                arr_elem_key(ck, nptr, base_len, idx);
                map_set(sh:m_vars, sb_ptr(ck), sb_len(ck), vptr, vlen);
                return;
            }
        }
    }
    if (export_flag == 1) {
        map_remove(sh:m_vars, nptr, nlen);
        map_set(sh:m_exported, nptr, nlen, vptr, vlen);
        return;
    }
    if (1) {
        u64 fi = sh:loc_depth;
        while (fi > 0) {
            fi = fi - 1;
            if (map_get(load_u64_at((u8*)sh:loc_maps, fi), nptr, nlen) == 1) {
                map_set(load_u64_at((u8*)sh:loc_maps, fi), nptr, nlen, vptr, vlen);
                return;
            }
        }
    }
    if (map_get(sh:m_exported, nptr, nlen) == 1) {
        map_set(sh:m_exported, nptr, nlen, vptr, vlen);
        return;
    }
    map_set(sh:m_vars, nptr, nlen, vptr, vlen);
}

fn vars_set(u64 nptr, u64 nlen, u64 vptr, u64 vlen, u64 export_flag) {
    if (map_get(sh:m_namerefs, nptr, nlen) == 1) {
        vars_set(sh:gm_vptr, sh:gm_vlen, vptr, vlen, export_flag);
        return;
    }
    if (map_get(sh:m_readonly, nptr, nlen) == 1) {
        eprint("sfsh: ");
        eprint_n(nptr, nlen);
        eprint(": readonly variable\n");
        return;
    }
    vars_set_force(nptr, nlen, vptr, vlen, export_flag);
}

fn eprint_n(u64 ptr, u64 len) {
    u64 i = 0;
    u8* s = (u8*)ptr;
    while (i < len) {
        print_char_err(s[i]);
        i = i + 1;
    }
}

fn print_char_err(u8 c) {
    u8 b[2];
    b[0] = c;
    b[1] = 0;
    eprint(b*adr);
}

fn vars_unset(u64 nptr, u64 nlen) {
    u64 fi = 0;
    u64 llen = 0;
    u64 idx = 0;
    if (map_get(sh:m_readonly, nptr, nlen) == 1) {
        eprint("sfsh: ");
        eprint_n(nptr, nlen);
        eprint(": readonly variable\n");
        return;
    }
    fi = 0;
    while (fi < sh:loc_depth) {
        map_remove(load_u64_at((u8*)sh:loc_maps, fi), nptr, nlen);
        fi = fi + 1;
    }
    map_remove(sh:m_vars, nptr, nlen);
    map_remove(sh:m_exported, nptr, nlen);
    llen = arr_len_of(nptr, nlen);
    idx = 0;
    while (idx < llen) {
        u64 ck = sb_new();
        arr_elem_key(ck, nptr, nlen, idx);
        map_remove(sh:m_vars, sb_ptr(ck), sb_len(ck));
        idx = idx + 1;
    }
    map_remove(sh:m_arrlen, nptr, nlen);
    map_remove(sh:m_assoc_names, nptr, nlen);
    map_remove(sh:m_namerefs, nptr, nlen);
    map_remove(sh:m_attrs, nptr, nlen);
}

fn vars_export_name(u64 nptr, u64 nlen) {
    if (map_get(sh:m_vars, nptr, nlen) == 1) {
        u64 vp = sh:gm_vptr;
        u64 vl = sh:gm_vlen;
        map_remove(sh:m_vars, nptr, nlen);
        map_set(sh:m_exported, nptr, nlen, vp, vl);
        return;
    }
    if (map_get(sh:m_exported, nptr, nlen) == 0) {
        map_set(sh:m_exported, nptr, nlen, (u64)"", 0);
    }
}

fn vars_unexport_name(u64 nptr, u64 nlen) {
    if (map_get(sh:m_exported, nptr, nlen) == 1) {
        u64 vp = sh:gm_vptr;
        u64 vl = sh:gm_vlen;
        map_remove(sh:m_exported, nptr, nlen);
        if (map_get(sh:m_vars, nptr, nlen) == 0) {
            map_set(sh:m_vars, nptr, nlen, vp, vl);
        }
    }
    vars_remove_attr(nptr, nlen, 120);
}

fn vars_add_attr(u64 nptr, u64 nlen, u64 attr) {
    u64 cur = sb_new();
    u64 i = 0;
    u64 has = 0;
    if (map_get(sh:m_attrs, nptr, nlen) == 1) {
        sb_putn(cur, sh:gm_vptr, sh:gm_vlen);
    }
    while (i < sb_len(cur)) {
        if (byte_at(sb_ptr(cur), i) == (u8)attr) { has = 1; }
        i = i + 1;
    }
    if (has == 0) {
        sb_putc(cur, (u8)attr);
    }
    // sort+dedup
    if (1) {
        u64 n = sb_len(cur);
        u64 a2 = 1;
        u8* p = (u8*)sb_ptr(cur);
        while (a2 < n) {
            u8 key = p[a2];
            u64 j = a2;
            while (j > 0 && p[j - 1] > key) {
                p[j] = p[j - 1];
                j = j - 1;
            }
            p[j] = key;
            a2 = a2 + 1;
        }
    }
    map_set(sh:m_attrs, nptr, nlen, sb_ptr(cur), sb_len(cur));
}

fn vars_has_attr(u64 nptr, u64 nlen, u64 attr) -> u64 {
    u64 i = 0;
    if (map_get(sh:m_attrs, nptr, nlen) == 0) { return(0); }
    while (i < sh:gm_vlen) {
        if (byte_at(sh:gm_vptr, i) == (u8)attr) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn vars_remove_attr(u64 nptr, u64 nlen, u64 attr) {
    u64 sb = sb_new();
    u64 i = 0;
    if (map_get(sh:m_attrs, nptr, nlen) == 0) { return; }
    while (i < sh:gm_vlen) {
        u8 c = byte_at(sh:gm_vptr, i);
        if ((u64)c != attr) { sb_putc(sb, c); }
        i = i + 1;
    }
    map_set(sh:m_attrs, nptr, nlen, sb_ptr(sb), sb_len(sb));
}

fn vars_mark_readonly(u64 nptr, u64 nlen) {
    map_set(sh:m_readonly, nptr, nlen, (u64)"1", 1);
    vars_get_wrapped(nptr, nlen);
    if (sh:vg_found == 0) {
        vars_set_force(nptr, nlen, (u64)"", 0, 0);
    }
}

fn vars_is_readonly(u64 nptr, u64 nlen) -> u64 {
    return(map_get(sh:m_readonly, nptr, nlen));
}

fn vars_push_local() {
    u64 dep = sh:loc_depth;
    sh:loc_maps = grow_u64arr(sh:loc_maps, sh:loc_cap, dep + 1);
    if (sh:loc_cap == 0) { sh:loc_cap = 64; }
    while (sh:loc_cap < dep + 1) { sh:loc_cap = sh:loc_cap * 2; }
    store_u64_at((u8*)sh:loc_maps, dep, map_new());
    sh:loc_depth = dep + 1;
}

fn vars_pop_local() {
    if (sh:loc_depth > 0) {
        sh:loc_depth = sh:loc_depth - 1;
    }
}

fn vars_local_set(u64 nptr, u64 nlen, u64 vptr, u64 vlen) {
    if (sh:loc_depth > 0) {
        map_set(load_u64_at((u8*)sh:loc_maps, sh:loc_depth - 1), nptr, nlen, vptr, vlen);
        return;
    }
    map_set(sh:m_vars, nptr, nlen, vptr, vlen);
}

fn vars_set_positional(u64 ub) {
    u64 i = 0;
    sh:pos_ptr = grow_u64arr(sh:pos_ptr, sh:pos_cap, ub_len(ub) * 2 + 16);
    sh:pos_len = grow_u64arr(sh:pos_len, sh:pos_cap, ub_len(ub) * 2 + 16);
    if (sh:pos_cap == 0) { sh:pos_cap = 1024; }
    while (sh:pos_cap < ub_len(ub) * 2 + 16) { sh:pos_cap = sh:pos_cap * 2; }
    while (i < ub_len(ub) / 2) {
        store_u64_at((u8*)sh:pos_ptr, i * 2, dup_bytes(ub_at(ub, i * 2), ub_at(ub, i * 2 + 1)));
        store_u64_at((u8*)sh:pos_len, i, ub_at(ub, i * 2 + 1));
        i = i + 1;
    }
    sh:pos_n = ub_len(ub) / 2;
}

fn vars_set_opt(u64 c, u64 val) {
    if (c == 101) { sh:opt_e = val; }
    if (c == 117) { sh:opt_u = val; }
    if (c == 120) { sh:opt_x = val; }
    if (c == 102) { sh:opt_f = val; }
    if (c == 69) { sh:opt_E = val; }
    if (c == 112) { sh:opt_p = val; }
    if (c == 110) { sh:opt_n = val; }
    if (c == 67) { sh:opt_C = val; }
}

fn vars_get_opt(u64 c) -> u64 {
    if (c == 101) { return(sh:opt_e); }
    if (c == 117) { return(sh:opt_u); }
    if (c == 120) { return(sh:opt_x); }
    if (c == 102) { return(sh:opt_f); }
    if (c == 69) { return(sh:opt_E); }
    if (c == 112) { return(sh:opt_p); }
    if (c == 110) { return(sh:opt_n); }
    if (c == 67) { return(sh:opt_C); }
    return(0);
}

fn vars_shopt(u64 nptr, u64 nlen) -> u64 {
    if (map_get(sh:m_shopt, nptr, nlen) == 1 && sh:gm_vlen == 1 && byte_at(sh:gm_vptr, 0) == 49) { return(1); }
    return(0);
}

fn vars_set_shopt(u64 nptr, u64 nlen, u64 val) {
    if (val == 1) {
        map_set(sh:m_shopt, nptr, nlen, (u64)"1", 1);
    } else {
        map_set(sh:m_shopt, nptr, nlen, (u64)"0", 1);
    }
}

fn arr_has_name(u64 base, u64 blen) -> u64 {
    return(map_get(sh:m_arrlen, base, blen));
}

fn vars_array_values(u64 base, u64 blen, u64 out_ub) {
    u64 llen = 0;
    u64 i = 0;
    if (map_get(sh:m_assoc_names, base, blen) == 1) {
        // assoc: values in descending key order (assoc_keys_ordered)
        u64 keys = ub_new();
        u64 ki = 0;
        if (1) {
            u8* buckets = (u8*)load_u64_at((u8*)sh:m_assoc, 0);
            u64 cap = load_u64_at((u8*)sh:m_assoc, 1);
            u64 k = 0;
            while (k < cap) {
                if (load_u64_at(buckets, k * 5 + 4) == 1) {
                    u64 kp = load_u64_at(buckets, k * 5);
                    u64 kl = load_u64_at(buckets, k * 5 + 1);
                    if (kl > blen && byte_at(kp, blen) == 1 && memcmp((u8*)kp, (u8*)base, blen) == 0) {
                        ub_push(keys, dup_bytes(kp + blen + 1, kl - blen - 1));
                        ub_push(keys, kl - blen - 1);
                    }
                }
                k = k + 1;
            }
        }
        // sort descending by key
        if (1) {
            u64 n = ub_len(keys) / 2;
            u64 a = 1;
            while (a < n) {
                u64 kp = ub_at(keys, a * 2);
                u64 kl = ub_at(keys, a * 2 + 1);
                u64 j = a;
                while (j > 0 && str_cmp_bytes(ub_at(keys, (j - 1) * 2), ub_at(keys, (j - 1) * 2 + 1), kp, kl) < 0) {
                    store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2, ub_at(keys, (j - 1) * 2));
                    store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2 + 1, ub_at(keys, (j - 1) * 2 + 1));
                    j = j - 1;
                }
                store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2, kp);
                store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2 + 1, kl);
                a = a + 1;
            }
        }
        while (ki < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, ki * 2);
            u64 kl = ub_at(keys, ki * 2 + 1);
            if (assoc_get_elem(base, blen, kp, kl) == 1) {
                ub_push(out_ub, dup_bytes(sh:gm_vptr, sh:gm_vlen));
                ub_push(out_ub, sh:gm_vlen);
            }
            ki = ki + 1;
        }
        return;
    }
    llen = arr_len_of(base, blen);
    while (i < llen) {
        u64 ck = sb_new();
        arr_elem_key(ck, base, blen, i);
        if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
            ub_push(out_ub, dup_bytes(sh:gm_vptr, sh:gm_vlen));
            ub_push(out_ub, sh:gm_vlen);
        }
        i = i + 1;
    }
}

fn vars_array_assigned_len(u64 base, u64 blen) -> u64 {
    u64 llen = 0;
    u64 i = 0;
    u64 cnt = 0;
    if (map_get(sh:m_assoc_names, base, blen) == 1) {
        u8* buckets = (u8*)load_u64_at((u8*)sh:m_assoc, 0);
        u64 cap = load_u64_at((u8*)sh:m_assoc, 1);
        u64 k = 0;
        while (k < cap) {
            if (load_u64_at(buckets, k * 5 + 4) == 1) {
                u64 kp = load_u64_at(buckets, k * 5);
                u64 kl = load_u64_at(buckets, k * 5 + 1);
                if (kl > blen && byte_at(kp, blen) == 1 && memcmp((u8*)kp, (u8*)base, blen) == 0) {
                    cnt = cnt + 1;
                }
            }
            k = k + 1;
        }
        return(cnt);
    }
    llen = arr_len_of(base, blen);
    while (i < llen) {
        u64 ck = sb_new();
        arr_elem_key(ck, base, blen, i);
        if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
            cnt = cnt + 1;
        }
        i = i + 1;
    }
    return(cnt);
}

fn vars_get_array_len(u64 base, u64 blen) -> u64 {
    return(arr_len_of(base, blen));
}

fn vars_set_array_elem(u64 base, u64 blen, u64 idx, u64 vptr, u64 vlen) {
    u64 ck = sb_new();
    if (idx >= arr_len_of(base, blen)) {
        arr_set_len(base, blen, idx + 1);
    }
    arr_elem_key(ck, base, blen, idx);
    map_set(sh:m_vars, sb_ptr(ck), sb_len(ck), vptr, vlen);
}

fn vars_get_array_elem(u64 base, u64 blen, u64 idx) -> u64 {
    u64 ck = sb_new();
    if (idx >= arr_len_of(base, blen)) { return(0); }
    arr_elem_key(ck, base, blen, idx);
    return(map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)));
}

fn vars_remove_array_elem(u64 base, u64 blen, u64 idx) {
    u64 llen = arr_len_of(base, blen);
    u64 i = 0;
    if (idx >= llen) { return; }
    i = idx;
    while (i + 1 < llen) {
        u64 ck1 = sb_new();
        u64 ck2 = sb_new();
        arr_elem_key(ck1, base, blen, i);
        arr_elem_key(ck2, base, blen, i + 1);
        if (map_get(sh:m_vars, sb_ptr(ck2), sb_len(ck2)) == 1) {
            map_set(sh:m_vars, sb_ptr(ck1), sb_len(ck1), sh:gm_vptr, sh:gm_vlen);
        } else {
            map_remove(sh:m_vars, sb_ptr(ck1), sb_len(ck1));
        }
        i = i + 1;
    }
    if (1) {
        u64 ck = sb_new();
        arr_elem_key(ck, base, blen, llen - 1);
        map_remove(sh:m_vars, sb_ptr(ck), sb_len(ck));
    }
    arr_set_len(base, blen, llen - 1);
}

fn vars_set_array(u64 base, u64 blen, u64 ub) {
    u64 llen = arr_len_of(base, blen);
    u64 i = 0;
    while (i < llen) {
        u64 ck = sb_new();
        arr_elem_key(ck, base, blen, i);
        map_remove(sh:m_vars, sb_ptr(ck), sb_len(ck));
        i = i + 1;
    }
    i = 0;
    while (i < ub_len(ub) / 2) {
        u64 ck = sb_new();
        arr_elem_key(ck, base, blen, i);
        map_set(sh:m_vars, sb_ptr(ck), sb_len(ck), ub_at(ub, i * 2), ub_at(ub, i * 2 + 1));
        i = i + 1;
    }
    arr_set_len(base, blen, ub_len(ub) / 2);
}

fn capitalize_value(u64 ptr, u64 len, u64 out_sb) {
    u8* s = (u8*)ptr;
    u64 at_start = 1;
    u64 i = 0;
    while (i < len) {
        u8 c = s[i];
        if (at_start == 1 && ((c >= 65 && c <= 90) || (c >= 97 && c <= 122))) {
            if (c >= 97 && c <= 122) { c = c - 32; }
            sb_putc(out_sb, c);
            at_start = 0;
        } else {
            sb_putc(out_sb, c);
            if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
                at_start = 1;
            } else {
                at_start = 0;
            }
        }
        i = i + 1;
    }
}

// ---------- expansion ----------
fn char_count(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 n = 0;
    while (i < len) {
        if ((s[i] & 192) != 128) { n = n + 1; }
        i = i + 1;
    }
    return(n);
}

fn sb_skip_chars(u64 sb, u64 ptr, u64 len, u64 skipn) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 skipped = 0;
    while (i < len && skipped < skipn) {
        if ((s[i] & 192) != 128) { skipped = skipped + 1; }
        i = i + 1;
    }
    while (i < len) {
        sb_putc(sb, s[i]);
        i = i + 1;
    }
}

fn sb_take_chars(u64 sb, u64 ptr, u64 len, u64 taken) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 taken_n = 0;
    while (i < len && taken_n < taken) {
        if ((s[i] & 192) != 128) { taken_n = taken_n + 1; }
        sb_putc(sb, s[i]);
        i = i + 1;
    }
}

fn trim_range(u64 ptr, u64 len) -> u64 {
    // returns start offset in pa_offset
    u8* s = (u8*)ptr;
    u64 a = 0;
    u64 b = len;
    while (a < b && (s[a] == 32 || s[a] == 9 || s[a] == 10 || s[a] == 13)) { a = a + 1; }
    while (b > a && (s[b - 1] == 32 || s[b - 1] == 9 || s[b - 1] == 10 || s[b - 1] == 13)) { b = b - 1; }
    sh:pa_offset = a;
    return(b - a);
}

fn parse_trim_usize(u64 ptr, u64 len) -> u64 {
    u64 tl = trim_range(ptr, len);
    u8* s = (u8*)ptr + sh:pa_offset;
    u64 i = 0;
    u64 v = 0;
    if (tl > 0 && s[0] == 43) {
        i = 1;
        if (tl == 1) { return(0); }
    }
    while (i < tl) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    return(v);
}

fn resolve_offset(u64 ptr, u64 len, u64 total) -> u64 {
    u64 tl = trim_range(ptr, len);
    u8* s = (u8*)ptr + sh:pa_offset;
    if (tl > 0 && s[0] == 45) {
        u64 n = parse_trim_usize(ptr + sh:pa_offset + 1, tl - 1);
        if (n > total) { return(0); }
        return(total - n);
    }
    return(parse_trim_usize(ptr, len));
}

fn resolve_length(u64 ptr, u64 len, u64 start, u64 total) -> u64 {
    u64 tl = trim_range(ptr, len);
    u8* s = (u8*)ptr + sh:pa_offset;
    if (tl > 0 && s[0] == 45) {
        u64 n = parse_trim_usize(ptr + sh:pa_offset + 1, tl - 1);
        if (total > n && total - n > start) {
            return(total - n - start);
        }
        return(0);
    }
    return(parse_trim_usize(ptr, len));
}

fn shell_quote_value_sb(u64 sb, u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    sb_putc(sb, 39);
    while (i < len) {
        if (s[i] == 39) {
            sb_puts(sb, "'\\''");
        } else {
            sb_putc(sb, s[i]);
        }
        i = i + 1;
    }
    sb_putc(sb, 39);
}

fn double_quote_value_sb(u64 sb, u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    sb_putc(sb, 34);
    while (i < len) {
        u8 c = s[i];
        if (c == 92 || c == 34 || c == 36 || c == 96) { sb_putc(sb, 92); }
        sb_putc(sb, c);
        i = i + 1;
    }
    sb_putc(sb, 34);
}

fn printf_interpret_escapes_sb(u64 sb, u64 ptr, u64 len) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    while (i < len) {
        u8 c = s[i];
        i = i + 1;
        if (c != 92) {
            sb_putc(sb, c);
            continue;
        }
        if (i >= len) {
            sb_putc(sb, 92);
            break;
        }
        c = s[i];
        i = i + 1;
        if (c == 110) {
            sb_putc(sb, 10);
        } else if (c == 116) {
            sb_putc(sb, 9);
        } else if (c == 114) {
            sb_putc(sb, 13);
        } else if (c == 92) {
            sb_putc(sb, 92);
        } else if (c == 97) {
            sb_putc(sb, 7);
        } else if (c == 98) {
            sb_putc(sb, 8);
        } else if (c == 102) {
            sb_putc(sb, 12);
        } else if (c == 118) {
            sb_putc(sb, 11);
        } else if (c >= 48 && c <= 55) {
            u64 val = (u64)(c - 48);
            u64 count = 1;
            while (count < 3 && i < len && s[i] >= 48 && s[i] <= 55) {
                val = val * 8 + (u64)(s[i] - 48);
                i = i + 1;
                count = count + 1;
            }
            sb_put_cp(sb, val & 255);
        } else if (c == 120) {
            u64 val = 0;
            u64 count = 0;
            while (count < 2 && i < len) {
                i64 hv = hex_val((i64)s[i]);
                if (hv < 0) { break; }
                val = val * 16 + (u64)hv;
                i = i + 1;
                count = count + 1;
            }
            sb_put_cp(sb, val);
        } else {
            sb_putc(sb, 92);
            sb_putc(sb, c);
        }
    }
}

fn lookup_user_home(u64 uptr, u64 ulen) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    u8 buf[8192];
    u64 sb = sb_new();
    sh:lh_found = 0;
    sh:lh_ptr = 0;
    sh:lh_len = 0;
    if (syscall_error(fd) == 1) { return; }
    while (1) {
        i64 n = sys_read(fd, buf*adr, 8192);
        if (n <= 0) { break; }
        sb_putn(sb, buf*adr, (u64)n);
    }
    sys_close(fd);
    if (1) {
        u8* data = (u8*)sb_ptr(sb);
        u64 len = sb_len(sb);
        u64 start = 0;
        u64 i = 0;
        while (i <= len) {
            if (i == len || data[i] == 10) {
                u64 f0e = i;
                u64 colons = 0;
                u64 f5s = 0;
                u64 f5e = i;
                u64 j = start;
                while (j < i) {
                    if (data[j] == 58) {
                        if (colons == 0) { f0e = j; }
                        colons = colons + 1;
                        if (colons == 5) { f5s = j + 1; }
                        if (colons == 6) {
                            f5e = j;
                            break;
                        }
                    }
                    j = j + 1;
                }
                if (colons >= 5 && f0e - start == ulen && memcmp(data + start, (u8*)uptr, ulen) == 0) {
                    sh:lh_found = 1;
                    sh:lh_ptr = dup_bytes((u64)(data + f5s), f5e - f5s);
                    sh:lh_len = f5e - f5s;
                    return;
                }
                start = i + 1;
            }
            i = i + 1;
        }
    }
}

fn match_char_class(u64 cptr, u64 clen, u8 c) -> u64 {
    u8* s = (u8*)cptr;
    u64 i = 0;
    if (clen >= 5 && s[0] == 91 && s[1] == 58 && s[clen - 2] == 58 && s[clen - 1] == 93) {
        u64 nl = clen - 4;
        u8* nm = s + 2;
        if (str_eq_lit((u64)nm, nl, "digit") == 1) { return(c >= 48 && c <= 57); }
        if (str_eq_lit((u64)nm, nl, "alpha") == 1) { return((c >= 65 && c <= 90) || (c >= 97 && c <= 122)); }
        if (str_eq_lit((u64)nm, nl, "alnum") == 1) { return((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57)); }
        if (str_eq_lit((u64)nm, nl, "lower") == 1) { return(c >= 97 && c <= 122); }
        if (str_eq_lit((u64)nm, nl, "upper") == 1) { return(c >= 65 && c <= 90); }
        if (str_eq_lit((u64)nm, nl, "space") == 1) { return(c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13); }
        if (str_eq_lit((u64)nm, nl, "blank") == 1) { return(c == 32 || c == 9); }
        if (str_eq_lit((u64)nm, nl, "punct") == 1) { return((c >= 32 && c <= 47) || (c >= 58 && c <= 64) || (c >= 91 && c <= 96) || (c >= 123 && c <= 126)); }
        if (str_eq_lit((u64)nm, nl, "print") == 1) { return((c >= 32 && c <= 126)); }
        if (str_eq_lit((u64)nm, nl, "graph") == 1) { return((c >= 33 && c <= 126)); }
        if (str_eq_lit((u64)nm, nl, "cntrl") == 1) { return(c < 32 || c == 127); }
        if (str_eq_lit((u64)nm, nl, "xdigit") == 1) { return((c >= 48 && c <= 57) || (c >= 65 && c <= 70) || (c >= 97 && c <= 102)); }
        if (str_eq_lit((u64)nm, nl, "word") == 1) { return((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95); }
        return(0);
    }
    while (i < clen) {
        if (i + 2 < clen && s[i + 1] == 45) {
            if (c >= s[i] && c <= s[i + 2]) { return(1); }
            i = i + 3;
        } else {
            if (s[i] == c) { return(1); }
            i = i + 1;
        }
    }
    return(0);
}

fn parse_ext_alts(u64 pptr, u64 plen, u64 start) -> u64 {
    // Returns 1 and fills ea_ub (pairs), ea_next on success.
    u8* pc = (u8*)pptr;
    u64 depth = 1;
    u64 i = start + 2;
    u64 cur = sb_new();
    sh:ea_ub = ub_new();
    sh:ea_next = 0;
    if (start + 1 >= plen || pc[start + 1] != 40) { return(0); }
    while (i < plen) {
        u8 c = pc[i];
        if (c == 40) {
            depth = depth + 1;
            sb_putc(cur, c);
        } else if (c == 41) {
            depth = depth - 1;
            if (depth == 0) {
                ub_push(sh:ea_ub, dup_bytes(sb_ptr(cur), sb_len(cur)));
                ub_push(sh:ea_ub, sb_len(cur));
                sh:ea_next = i + 1;
                return(1);
            }
            sb_putc(cur, c);
        } else if (c == 124 && depth == 1) {
            ub_push(sh:ea_ub, dup_bytes(sb_ptr(cur), sb_len(cur)));
            ub_push(sh:ea_ub, sb_len(cur));
            store_u64_at((u8*)cur, 1, 0);
        } else {
            sb_putc(cur, c);
        }
        i = i + 1;
    }
    return(0);
}

fn ext_alt_matches(u64 alts_ub, u64 sptr, u64 slen) -> u64 {
    u64 i = 0;
    while (i < ub_len(alts_ub) / 2) {
        if (match_glob_range(ub_at(alts_ub, i * 2), ub_at(alts_ub, i * 2 + 1), sptr, slen) == 1) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn ext_star_matches(u64 alts_ub, u64 sptr, u64 slen, u64 si, u64 tptr, u64 tlen) -> u64 {
    u64 end = si;
    if (match_glob_range(tptr, tlen, sptr + si, slen - si) == 1) { return(1); }
    end = si + 1;
    while (end <= slen) {
        if (ext_alt_matches(alts_ub, sptr + si, end - si) == 1 && ext_star_matches(alts_ub, sptr, slen, end, tptr, tlen) == 1) {
            return(1);
        }
        end = end + 1;
    }
    return(0);
}

fn match_glob_range(u64 pptr, u64 plen, u64 sptr, u64 slen) -> u64 {
    u8* pc = (u8*)pptr;
    u8* sc = (u8*)sptr;
    u64 pi = 0;
    u64 si = 0;
    while (pi < plen) {
        u8 pc_c = pc[pi];
        if ((pc_c == 64 || pc_c == 33 || pc_c == 63 || pc_c == 42 || pc_c == 43) && pi + 1 < plen && pc[pi + 1] == 40) {
            if (parse_ext_alts(pptr, plen, pi) == 1) {
                u64 next = sh:ea_next;
                u64 alts = sh:ea_ub;
                u64 tptr = pptr + next;
                u64 tlen = plen - next;
                if (pc_c == 64) {
                    u64 end = si;
                    while (end <= slen) {
                        if (ext_alt_matches(alts, sptr + si, end - si) == 1 && match_glob_range(tptr, tlen, sptr + end, slen - end) == 1) {
                            return(1);
                        }
                        end = end + 1;
                    }
                    return(0);
                }
                if (pc_c == 63) {
                    u64 end = 0;
                    if (match_glob_range(tptr, tlen, sptr + si, slen - si) == 1) { return(1); }
                    end = si + 1;
                    while (end <= slen) {
                        if (ext_alt_matches(alts, sptr + si, end - si) == 1 && match_glob_range(tptr, tlen, sptr + end, slen - end) == 1) {
                            return(1);
                        }
                        end = end + 1;
                    }
                    return(0);
                }
                if (pc_c == 42) {
                    return(ext_star_matches(alts, sptr, slen, si, tptr, tlen));
                }
                if (pc_c == 43) {
                    u64 end = si + 1;
                    while (end <= slen) {
                        if (ext_alt_matches(alts, sptr + si, end - si) == 1 && ext_star_matches(alts, sptr, slen, end, tptr, tlen) == 1) {
                            return(1);
                        }
                        end = end + 1;
                    }
                    return(0);
                }
                // '!'
                if (1) {
                    u64 end = si + 1;
                    while (end <= slen) {
                        if (ext_alt_matches(alts, sptr + si, end - si) == 0 && match_glob_range(tptr, tlen, sptr + end, slen - end) == 1) {
                            return(1);
                        }
                        end = end + 1;
                    }
                    return(0);
                }
            }
        }
        if (pc_c == 42) {
            u64 i2 = 0;
            pi = pi + 1;
            if (pi == plen) { return(1); }
            i2 = si;
            while (i2 <= slen) {
                if (match_glob_range(pptr + pi, plen - pi, sptr + i2, slen - i2) == 1) {
                    return(1);
                }
                i2 = i2 + 1;
            }
            return(0);
        }
        if (si >= slen) { return(0); }
        if (pc_c == 63) {
            pi = pi + 1;
            si = si + 1;
            continue;
        }
        if (pc_c == 91) {
            u64 end = pi + 1;
            u64 negate = 0;
            u64 class_start = 0;
            u64 matched = 0;
            if (end < plen && (pc[end] == 33 || pc[end] == 94)) {
                negate = 1;
                end = end + 1;
            }
            if (end < plen && pc[end] == 93) { end = end + 1; }
            while (end < plen && pc[end] != 93) {
                if (pc[end] == 91 && end + 1 < plen && pc[end + 1] == 58) {
                    end = end + 2;
                    while (end + 1 < plen && (pc[end] != 58 || pc[end + 1] != 93)) {
                        end = end + 1;
                    }
                    end = end + 2;
                    continue;
                }
                end = end + 1;
            }
            if (end >= plen) {
                if (pc_c != sc[si]) { return(0); }
                pi = pi + 1;
                si = si + 1;
                continue;
            }
            class_start = pi + 1;
            if (negate == 1) { class_start = pi + 2; }
            matched = match_char_class(pptr + class_start, end - class_start, sc[si]);
            if (negate == matched) { return(0); }
            pi = end + 1;
            si = si + 1;
            continue;
        }
        if (pc_c != sc[si]) { return(0); }
        pi = pi + 1;
        si = si + 1;
    }
    if (si == slen) { return(1); }
    return(0);
}

fn sf_low_init() {
    u64 i = 0;
    if (sh:lt_ready == 1) { return; }
    sh:lt_ready = 1;
    while (i < 256) {
        sh:lt_tab[i] = (u8)i;
        i = i + 1;
    }
    i = 65;
    while (i < 91) {
        sh:lt_tab[i] = (u8)(i + 32);
        i = i + 1;
    }
}

fn match_glob_with(u64 pptr, u64 plen, u64 sptr, u64 slen, u64 nocase) -> u64 {
    if (nocase == 1) {
        u64 pl = sb_new();
        u64 sl = sb_new();
        u64 i = 0;
        sf_low_init();
        if (1) {
            u8* pp = (u8*)pptr;
            u8* sp = (u8*)sptr;
            while (i < plen) {
                sb_putc(pl, sh:lt_tab[pp[i]]);
                i = i + 1;
            }
            i = 0;
            while (i < slen) {
                sb_putc(sl, sh:lt_tab[sp[i]]);
                i = i + 1;
            }
        }
        return(match_glob_range(sb_ptr(pl), sb_len(pl), sb_ptr(sl), sb_len(sl)));
    }
    return(match_glob_range(pptr, plen, sptr, slen));
}

fn glob_match_prefix(u64 pptr, u64 plen, u64 sptr, u64 slen) -> i64 {
    i64 end = (i64)slen;
    while (end >= 0) {
        if (match_glob_range(pptr, plen, sptr, (u64)end) == 1) {
            return(end);
        }
        end = end - 1;
    }
    return(-1);
}

fn remove_prefix_sb(u64 out, u64 vptr, u64 vlen, u64 pptr, u64 plen, u64 longest) {
    u64 end = 1;
    u64 best = 0;
    u64 found = 0;
    while (end <= vlen) {
        if (match_glob_range(pptr, plen, vptr, end) == 1) {
            if (longest == 0) {
                sb_putn(out, vptr + end, vlen - end);
                return;
            }
            best = end;
            found = 1;
        }
        end = end + 1;
    }
    if (found == 1) {
        sb_putn(out, vptr + best, vlen - best);
        return;
    }
    sb_putn(out, vptr, vlen);
}

fn remove_suffix_sb(u64 out, u64 vptr, u64 vlen, u64 pptr, u64 plen, u64 longest) {
    u64 start = 0;
    u64 best = 18446744073709551615;
    while (start <= vlen) {
        if (match_glob_range(pptr, plen, vptr + start, vlen - start) == 1) {
            if (longest == 1) {
                sb_putn(out, vptr, start);
                return;
            }
            best = start;
        }
        start = start + 1;
    }
    if (best != 18446744073709551615) {
        sb_putn(out, vptr, best);
        return;
    }
    sb_putn(out, vptr, vlen);
}

fn replace_pattern_sb(u64 out, u64 vptr, u64 vlen, u64 pptr, u64 plen, u64 rptr, u64 rlen, u64 all, u64 prefix_only, u64 suffix_only) {
    if (prefix_only == 1) {
        i64 m = glob_match_prefix(pptr, plen, vptr, vlen);
        if (m >= 0) {
            sb_putn(out, rptr, rlen);
            sb_putn(out, vptr + (u64)m, vlen - (u64)m);
            return;
        }
        sb_putn(out, vptr, vlen);
        return;
    }
    if (suffix_only == 1) {
        u64 start = 0;
        while (start <= vlen) {
            if (match_glob_range(pptr, plen, vptr + start, vlen - start) == 1) {
                sb_putn(out, vptr, start);
                sb_putn(out, rptr, rlen);
                return;
            }
            start = start + 1;
        }
        sb_putn(out, vptr, vlen);
        return;
    }
    if (all == 0) {
        u64 pos = 0;
        while (pos <= vlen) {
            i64 m = glob_match_prefix(pptr, plen, vptr + pos, vlen - pos);
            if (m >= 0 && ((u64)m > 0 || plen == 0)) {
                sb_putn(out, vptr, pos);
                sb_putn(out, rptr, rlen);
                if (m == 0) {
                    if (pos < vlen) {
                        sb_putn(out, vptr + pos, vlen - pos);
                    }
                } else {
                    sb_putn(out, vptr + pos + (u64)m, vlen - pos - (u64)m);
                }
                return;
            }
            pos = pos + 1;
        }
        sb_putn(out, vptr, vlen);
        return;
    }
    if (1) {
        u64 pos = 0;
        while (pos <= vlen) {
            u64 matched = 0;
            u64 start = pos;
            while (start <= vlen) {
                i64 m = glob_match_prefix(pptr, plen, vptr + start, vlen - start);
                if (m >= 0 && ((u64)m > 0 || plen == 0)) {
                    sb_putn(out, vptr + pos, start - pos);
                    sb_putn(out, rptr, rlen);
                    if (m == 0) {
                        if (start < vlen) {
                            sb_putc(out, byte_at(vptr, start));
                            pos = start + 1;
                        } else {
                            pos = start + 1;
                        }
                    } else {
                        pos = start + (u64)m;
                    }
                    matched = 1;
                    break;
                }
                start = start + 1;
            }
            if (matched == 0) {
                sb_putn(out, vptr + pos, vlen - pos);
                break;
            }
        }
    }
}

fn case_transform_sb(u64 out, u64 ptr, u64 len, u64 upper, u64 all) {
    u8* s = (u8*)ptr;
    u64 i = 0;
    if (all == 1) {
        while (i < len) {
            u8 c = s[i];
            if (upper == 1 && c >= 97 && c <= 122) { c = c - 32; }
            if (upper == 0 && c >= 65 && c <= 90) { c = c + 32; }
            sb_putc(out, c);
            i = i + 1;
        }
        return;
    }
    if (len == 0) { return; }
    if (1) {
        u8 c = s[0];
        if (upper == 1 && c >= 97 && c <= 122) { c = c - 32; }
        if (upper == 0 && c >= 65 && c <= 90) { c = c + 32; }
        sb_putc(out, c);
        sb_putn(out, ptr + 1, len - 1);
    }
}

// ---------- brace expansion ----------
fn brace_close(u64 ptr, u64 len, u64 open) -> i64 {
    u8* b = (u8*)ptr;
    i64 depth = 0;
    u64 i = open;
    while (i < len) {
        u8 c = b[i];
        if (c == 92) {
            i = i + 2;
            continue;
        }
        if (c == 39 || c == 34) {
            u8 q = c;
            i = i + 1;
            while (i < len && b[i] != q) {
                if (b[i] == 92) { i = i + 1; }
                i = i + 1;
            }
        } else if (c == 123) {
            depth = depth + 1;
        } else if (c == 125) {
            depth = depth - 1;
            if (depth == 0) { return((i64)i); }
        }
        i = i + 1;
    }
    return(-1);
}

fn brace_has_sep(u64 ptr, u64 len) -> u64 {
    u8* b = (u8*)ptr;
    i64 depth = 0;
    u64 i = 0;
    while (i < len) {
        u8 c = b[i];
        if (c == 92) {
            i = i + 2;
            continue;
        }
        if (c == 39 || c == 34) {
            u8 q = c;
            i = i + 1;
            while (i < len && b[i] != q) {
                if (b[i] == 92) { i = i + 1; }
                i = i + 1;
            }
        } else if (c == 123) {
            depth = depth + 1;
        } else if (c == 125) {
            if (depth > 0) { depth = depth - 1; }
        } else if (c == 44 && depth == 0) {
            return(1);
        } else if (c == 46 && depth == 0 && i + 1 < len && b[i + 1] == 46) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn split_brace_options(u64 ptr, u64 len, u64 out_ub) {
    u8* b = (u8*)ptr;
    i64 depth = 0;
    u64 start = 0;
    u64 i = 0;
    while (i < len) {
        u8 c = b[i];
        if (c == 92) {
            i = i + 2;
            continue;
        }
        if (c == 39 || c == 34) {
            u8 q = c;
            i = i + 1;
            while (i < len && b[i] != q) {
                if (b[i] == 92) { i = i + 1; }
                i = i + 1;
            }
        } else if (c == 123) {
            depth = depth + 1;
        } else if (c == 125) {
            if (depth > 0) { depth = depth - 1; }
        } else if (c == 44 && depth == 0) {
            ub_push(out_ub, dup_bytes(ptr + start, i - start));
            ub_push(out_ub, i - start);
            start = i + 1;
        }
        i = i + 1;
    }
    ub_push(out_ub, dup_bytes(ptr + start, len - start));
    ub_push(out_ub, len - start);
}

fn utf8_first_cp(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u8 c = 0;
    if (len == 0) { return(0); }
    c = s[0];
    if (c < 128) { return((u64)c); }
    if (c >= 194 && c <= 223 && len >= 2) {
        return(((u64)(c & 31) << 6) | ((u64)(s[1] & 63)));
    }
    if (c >= 224 && c <= 239 && len >= 3) {
        return(((u64)(c & 15) << 12) | (((u64)(s[1] & 63)) << 6) | ((u64)(s[2] & 63)));
    }
    if (c >= 240 && c <= 244 && len >= 4) {
        return(((u64)(c & 7) << 18) | (((u64)(s[1] & 63)) << 12) | (((u64)(s[2] & 63)) << 6) | ((u64)(s[3] & 63)));
    }
    return((u64)c);
}

fn brace_range(u64 ptr, u64 len, u64 out_ub) -> u64 {
    // split by ".." into at most parts; returns 1 if range produced
    u64 parts_ptr = ub_new();
    u64 parts_len = ub_new();
    u8* s = (u8*)ptr;
    u64 start = 0;
    u64 i = 0;
    while (i + 1 < len) {
        if (s[i] == 46 && s[i + 1] == 46) {
            ub_push(parts_ptr, ptr + start);
            ub_push(parts_len, i - start);
            i = i + 2;
            start = i;
            continue;
        }
        i = i + 1;
    }
    ub_push(parts_ptr, ptr + start);
    ub_push(parts_len, len - start);
    if (ub_len(parts_ptr) != 2 && ub_len(parts_ptr) != 3) { return(0); }
    if (char_count(ub_at(parts_ptr, 0), ub_at(parts_len, 0)) == 1 && char_count(ub_at(parts_ptr, 1), ub_at(parts_len, 1)) == 1) {
        u64 cstart = utf8_first_cp(ub_at(parts_ptr, 0), ub_at(parts_len, 0));
        u64 cend = utf8_first_cp(ub_at(parts_ptr, 1), ub_at(parts_len, 1));
        i64 step = 0;
        i64 value = (i64)cstart;
        i64 endv = (i64)cend;
        if (ub_len(parts_ptr) == 3) {
            if (strict_i64(ub_at(parts_ptr, 2), ub_at(parts_len, 2)) == 0) {
                return(0);
            }
            step = parse_i64_dec(ub_at(parts_ptr, 2), ub_at(parts_len, 2));
        } else if (cstart <= cend) {
            step = 1;
        } else {
            step = 0 - 1;
        }
        if (step == 0) { return(0); }
        while (1) {
            u64 sb = sb_new();
            if ((step > 0 && value > endv) || (step < 0 && value < endv)) { break; }
            if (value < 0 || value > 1114111 || (value >= 55296 && value <= 57343)) { return(0); }
            sb_put_cp(sb, (u64)value);
            ub_push(out_ub, dup_bytes(sb_ptr(sb), sb_len(sb)));
            ub_push(out_ub, sb_len(sb));
            value = value + step;
        }
        return(1);
    }
    if (1) {
        // numeric range; strict i64 parse of parts
        u64 p0 = ub_at(parts_ptr, 0);
        u64 l0 = ub_at(parts_len, 0);
        u64 p1 = ub_at(parts_ptr, 1);
        u64 l1 = ub_at(parts_len, 1);
        i64 startv = 0;
        i64 endv = 0;
        i64 step = 0;
        u64 width = 0;
        if (strict_i64(p0, l0) == 0) { return(0); }
        startv = parse_i64_dec(p0, l0);
        if (strict_i64(p1, l1) == 0) { return(0); }
        endv = parse_i64_dec(p1, l1);
        if (ub_len(parts_ptr) == 3) {
            if (strict_i64(ub_at(parts_ptr, 2), ub_at(parts_len, 2)) == 0) { return(0); }
            step = parse_i64_dec(ub_at(parts_ptr, 2), ub_at(parts_len, 2));
        } else if (startv <= endv) {
            step = 1;
        } else {
            step = 0 - 1;
        }
        if (step == 0) { return(0); }
        width = l0;
        if (width > 0 && byte_at(p0, 0) == 45) { width = width - 1; }
        width = width;
        if (1) {
            i64 value = startv;
            while (1) {
                u64 sb = sb_new();
                if ((step > 0 && value > endv) || (step < 0 && value < endv)) { break; }
                fmt_i64_padded(sb, value, width);
                ub_push(out_ub, dup_bytes(sb_ptr(sb), sb_len(sb)));
                ub_push(out_ub, sb_len(sb));
                value = value + step;
            }
        }
        return(1);
    }
}

fn strict_i64(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 neg = 0;
    u64 v = 0;
    if (len == 0) { return(0); }
    if (s[0] == 43 || s[0] == 45) {
        if (len == 1) { return(0); }
        if (s[0] == 45) { neg = 1; }
        i = 1;
    }
    while (i < len) {
        u64 d = 0;
        if (s[i] < 48 || s[i] > 57) { return(0); }
        d = (u64)(s[i] - 48);
        if (neg == 1) {
            if (v > (9223372036854775808 - d) / 10) { return(0); }
        } else {
            if (v > (9223372036854775807 - d) / 10) { return(0); }
        }
        v = v * 10 + d;
        i = i + 1;
    }
    return(1);
}

fn fmt_i64_padded(u64 sb, i64 v, u64 width) {
    u8 nb[24];
    u64 neg = 0;
    u64 av = 0;
    u64 n = 0;
    u8 rev[24];
    u64 rl = 0;
    if (v < 0) {
        neg = 1;
        av = (u64)(0 - v);
    } else {
        av = (u64)v;
    }
    if (av == 0) {
        rev[0] = 48;
        rl = 1;
    } else {
        while (av != 0) {
            rev[rl] = (u8)(48 + (av % 10));
            rl = rl + 1;
            av = av / 10;
        }
    }
    n = rl + neg;
    if (neg == 1) { sb_putc(sb, 45); }
    while (n < width) {
        sb_putc(sb, 48);
        n = n + 1;
    }
    while (rl > 0) {
        rl = rl - 1;
        sb_putc(sb, rev[rl]);
    }
    nb[0] = nb[0];
}

fn expand_braces(u64 ptr, u64 len, u64 out_ub) {
    u8* b = (u8*)ptr;
    u64 i = 0;
    i64 found_start = -1;
    i64 found_end = -1;
    while (i < len) {
        u8 c = b[i];
        if (c == 92) {
            i = i + 2;
            continue;
        }
        if (c == 39 || c == 34) {
            u8 q = c;
            i = i + 1;
            while (i < len && b[i] != q) {
                if (b[i] == 92) { i = i + 1; }
                i = i + 1;
            }
        } else if (c == 123 && (i == 0 || b[i - 1] != 36)) {
            i64 end = brace_close(ptr, len, i);
            if (end >= 0 && brace_has_sep(ptr + i + 1, (u64)end - i - 1) == 1) {
                found_start = (i64)i;
                found_end = end;
                break;
            }
        }
        i = i + 1;
    }
    if (found_start < 0) {
        ub_push(out_ub, dup_bytes(ptr, len));
        ub_push(out_ub, len);
        return;
    }
    if (1) {
        u64 start = (u64)found_start;
        u64 end = (u64)found_end;
        u64 opts = ub_new();
        u64 oi = 0;
        if (brace_range(ptr + start + 1, end - start - 1, opts) == 0) {
            split_brace_options(ptr + start + 1, end - start - 1, opts);
        }
        while (oi < ub_len(opts) / 2) {
            u64 cand = sb_new();
            u64 tails = ub_new();
            u64 ti = 0;
            sb_putn(cand, ub_at(opts, oi * 2), ub_at(opts, oi * 2 + 1));
            sb_putn(cand, ptr + end + 1, len - end - 1);
            expand_braces(sb_ptr(cand), sb_len(cand), tails);
            while (ti < ub_len(tails) / 2) {
                u64 res = sb_new();
                sb_putn(res, ptr, start);
                sb_putn(res, ub_at(tails, ti * 2), ub_at(tails, ti * 2 + 1));
                ub_push(out_ub, dup_bytes(sb_ptr(res), sb_len(res)));
                ub_push(out_ub, sb_len(res));
                ti = ti + 1;
            }
            oi = oi + 1;
        }
    }
}

// ---------- glob pathname expansion ----------
fn read_dir_names(u64 path, u64 plen, u64 names_ub, u64 types_ub) {
    u8* pstr = (u8*)dup_bytes(path, plen);
    u64 fd = sys_open(pstr, O_RDONLY, 0);
    u8 buf[8192];
    if (syscall_error(fd) == 1) { return; }
    while (1) {
        i64 n = sys_getdents64(fd, buf*adr, 8192);
        u64 bpos = 0;
        if (n <= 0) { break; }
        while (bpos < (u64)n) {
            u16 reclen = (u16)((u64)buf[bpos + 16] | ((u64)buf[bpos + 17] << 8));
            u8 dtype = buf[bpos + 18];
            u8* name = buf*adr + bpos + 19;
            u64 nlen = strlen(name);
            if (strcmp(name, ".") != 0 && strcmp(name, "..") != 0) {
                ub_push(names_ub, dup_bytes((u64)name, nlen));
                ub_push(names_ub, nlen);
                ub_push(types_ub, (u64)dtype);
            }
            if (reclen == 0) { break; }
            bpos = bpos + (u64)reclen;
        }
    }
    sys_close(fd);
}

fn join_path2(u64 base, u64 blen, u64 name, u64 nlen) -> u64 {
    u64 sb = sb_new();
    if (blen == 0) {
        sb_putn(sb, name, nlen);
    } else if (blen == 1 && byte_at(base, 0) == 47) {
        sb_putc(sb, 47);
        sb_putn(sb, name, nlen);
    } else {
        sb_putn(sb, base, blen);
        sb_putc(sb, 47);
        sb_putn(sb, name, nlen);
    }
    return(dup_bytes(sb_ptr(sb), sb_len(sb)));
}

fn collect_globstar_dirs(u64 base, u64 blen, u64 dotglob, u64 out_ub) {
    u64 names = ub_new();
    u64 types = ub_new();
    u64 i = 0;
    u64 dirp = base;
    u64 dirl = blen;
    if (blen == 0) {
        dirp = dup_bytes((u64)".", 1);
        dirl = 1;
    }
    read_dir_names(dirp, dirl, names, types);
    while (i < ub_len(names) / 2) {
        u64 np = ub_at(names, i * 2);
        u64 nl = ub_at(names, i * 2 + 1);
        if (byte_at(np, 0) == 46 && dotglob == 0) {
            i = i + 1;
            continue;
        }
        if (ub_at(types, i) == 4) {
            u64 full = join_path2(base, blen, np, nl);
            ub_push(out_ub, full);
            ub_push(out_ub, strlen((u8*)full));
            collect_globstar_dirs(full, strlen((u8*)full), dotglob, out_ub);
        }
        i = i + 1;
    }
}

fn if_base_dir(u64 base, u64 blen) -> u64 {
    return(base);
}

fn blen_of(u64 base, u64 blen) -> u64 {
    if (blen == 0) { return(1); }
    return(blen);
}

fn glob_path(u64 pat, u64 plen, u64 out_ub) {
    u8* ps = (u8*)pat;
    u64 absolute = 0;
    u64 comps = ub_new();
    u64 paths = ub_new();
    u64 ci = 0;
    if (plen > 0 && ps[0] == 47) { absolute = 1; }
    if (1) {
        u64 start = 0;
        u64 i = 0;
        while (i <= plen) {
            if (i == plen || ps[i] == 47) {
                if (i > start) {
                    ub_push(comps, dup_bytes(pat + start, i - start));
                    ub_push(comps, i - start);
                }
                start = i + 1;
            }
            i = i + 1;
        }
    }
    if (ub_len(comps) == 0) {
        if (absolute == 1) {
            ub_push(out_ub, dup_bytes((u64)"/", 1));
            ub_push(out_ub, 1);
        } else {
            ub_push(out_ub, dup_bytes((u64)"", 0));
            ub_push(out_ub, 0);
        }
        return;
    }
    if (absolute == 1) {
        ub_push(paths, dup_bytes((u64)"/", 1));
        ub_push(paths, 1);
    } else {
        ub_push(paths, dup_bytes((u64)"", 0));
        ub_push(paths, 0);
    }
    while (ci < ub_len(comps) / 2) {
        u64 comp = ub_at(comps, ci * 2);
        u64 clen2 = ub_at(comps, ci * 2 + 1);
        u64 next = ub_new();
        u64 bi = 0;
        u64 nocase = vars_shopt((u64)"nocaseglob", 10);
        u64 dotglob = vars_shopt((u64)"dotglob", 7);
        u64 globstar = vars_shopt((u64)"globstar", 8);
        while (bi < ub_len(paths) / 2) {
            u64 base = ub_at(paths, bi * 2);
            u64 blen = ub_at(paths, bi * 2 + 1);
            if (clen2 == 2 && byte_at(comp, 0) == 42 && byte_at(comp, 1) == 42 && globstar == 1) {
                ub_push(next, dup_bytes(base, blen));
                ub_push(next, blen);
                collect_globstar_dirs(base, blen, dotglob, next);
                bi = bi + 1;
                continue;
            }
            if (1) {
                u64 names = ub_new();
                u64 types = ub_new();
                u64 ni = 0;
                u64 dirp = base;
                u64 dirl = blen;
                if (blen == 0) {
                    dirp = dup_bytes((u64)".", 1);
                    dirl = 1;
                }
                read_dir_names(dirp, dirl, names, types);
                while (ni < ub_len(names) / 2) {
                    u64 np = ub_at(names, ni * 2);
                    u64 nl = ub_at(names, ni * 2 + 1);
                    if (byte_at(np, 0) == 46 && byte_at(comp, 0) != 46 && dotglob == 0) {
                        ni = ni + 1;
                        continue;
                    }
                    if (match_glob_with(comp, clen2, np, nl, nocase) == 1) {
                        u64 full = join_path2(base, blen, np, nl);
                        ub_push(next, full);
                        ub_push(next, strlen((u8*)full));
                    }
                    ni = ni + 1;
                }
            }
            bi = bi + 1;
        }
        paths = next;
        ci = ci + 1;
    }
    if (1) {
        u64 i = 0;
        while (i < ub_len(paths) / 2) {
            ub_push(out_ub, ub_at(paths, i * 2));
            ub_push(out_ub, ub_at(paths, i * 2 + 1));
            i = i + 1;
        }
    }
}

fn has_glob_meta(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    while (i < len) {
        u8 c = s[i];
        if (c == 42 || c == 63 || c == 91) { return(1); }
        if ((c == 64 || c == 33 || c == 43 || c == 63 || c == 42) && i + 1 < len && s[i + 1] == 40) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn glob_word(u64 text, u64 tlen, u64 out_ub) {
    u64 res = ub_new();
    u64 i = 0;
    if (has_glob_meta(text, tlen) == 0) {
        ub_push(out_ub, dup_bytes(text, tlen));
        ub_push(out_ub, tlen);
        return;
    }
    glob_path(text, tlen, res);
    if (ub_len(res) == 0 && vars_shopt((u64)"failglob", 8) == 1) {
        eprint("sfsh: no match: ");
        eprint_n(text, tlen);
        eprint("\n");
        sh:v_globerr = 1;
        return;
    }
    if (ub_len(res) == 0 && vars_shopt((u64)"nullglob", 8) == 1) {
        return;
    }
    if (ub_len(res) == 0) {
        ub_push(out_ub, dup_bytes(text, tlen));
        ub_push(out_ub, tlen);
        return;
    }
    sort_key_pairs(res);
    while (i < ub_len(res) / 2) {
        ub_push(out_ub, ub_at(res, i * 2));
        ub_push(out_ub, ub_at(res, i * 2 + 1));
        i = i + 1;
    }
}

// ---------- reprs / transforms ----------
fn scalar_assignment_repr_sb(u64 out, u64 nptr, u64 nlen, u64 vptr, u64 vlen) {
    u8* attrs = sb_new();
    sb_putn(attrs, (u64)"", 0);
    if (map_get(sh:m_exported, nptr, nlen) == 1) { sb_putc(attrs, 120); }
    if (map_get(sh:m_readonly, nptr, nlen) == 1) { sb_putc(attrs, 114); }
    if (vars_has_attr(nptr, nlen, 105) == 1) { sb_putc(attrs, 105); }
    if (vars_has_attr(nptr, nlen, 108) == 1) { sb_putc(attrs, 108); }
    if (vars_has_attr(nptr, nlen, 117) == 1) { sb_putc(attrs, 117); }
    if (map_get(sh:m_namerefs, nptr, nlen) == 1) { sb_putc(attrs, 110); }
    if (sb_len(attrs) == 0) {
        sb_putn(out, nptr, nlen);
        sb_putc(out, 61);
        shell_quote_value_sb(out, vptr, vlen);
        return;
    }
    sb_puts(out, "declare -");
    sb_putn(out, sb_ptr(attrs), sb_len(attrs));
    sb_putc(out, 32);
    sb_putn(out, nptr, nlen);
    sb_putc(out, 61);
    shell_quote_value_sb(out, vptr, vlen);
}

fn array_assignment_repr_sb(u64 out, u64 base, u64 blen) {
    if (map_get(sh:m_assoc_names, base, blen) == 1) {
        u64 keys = ub_new();
        u64 ki = 0;
        if (1) {
            u8* buckets = (u8*)load_u64_at((u8*)sh:m_assoc, 0);
            u64 cap = load_u64_at((u8*)sh:m_assoc, 1);
            u64 k = 0;
            while (k < cap) {
                if (load_u64_at(buckets, k * 5 + 4) == 1) {
                    u64 kp = load_u64_at(buckets, k * 5);
                    u64 kl = load_u64_at(buckets, k * 5 + 1);
                    if (kl > blen && byte_at(kp, blen) == 1 && memcmp((u8*)kp, (u8*)base, blen) == 0) {
                        ub_push(keys, dup_bytes(kp + blen + 1, kl - blen - 1));
                        ub_push(keys, kl - blen - 1);
                    }
                }
                k = k + 1;
            }
        }
        sort_key_pairs(keys);
        sb_puts(out, "declare -A ");
        sb_putn(out, base, blen);
        sb_puts(out, "=(");
        while (ki < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, ki * 2);
            u64 kl = ub_at(keys, ki * 2 + 1);
            if (ki > 0) { sb_putc(out, 32); }
            sb_putc(out, 91);
            sb_putn(out, kp, kl);
            sb_puts(out, "]=");
            if (assoc_get_elem(base, blen, kp, kl) == 1) {
                double_quote_value_sb(out, sh:gm_vptr, sh:gm_vlen);
            }
            ki = ki + 1;
        }
        sb_putc(out, 32);
        sb_putc(out, 41);
        return;
    }
    if (1) {
        u64 llen = arr_len_of(base, blen);
        u64 idx = 0;
        u64 first = 1;
        sb_puts(out, "declare -a ");
        sb_putn(out, base, blen);
        sb_puts(out, "=(");
        while (idx < llen) {
            u64 ck = sb_new();
            arr_elem_key(ck, base, blen, idx);
            if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
                if (first == 0) { sb_putc(out, 32); }
                first = 0;
                sb_putc(out, 91);
                if (1) {
                    u8 nb[24];
                    utoa(idx, nb*adr);
                    sb_putn(out, nb*adr, strlen(nb*adr));
                }
                sb_puts(out, "]=");
                double_quote_value_sb(out, sh:gm_vptr, sh:gm_vlen);
            }
            idx = idx + 1;
        }
        sb_putc(out, 41);
    }
}

fn at_a_repr_sb(u64 out, u64 name, u64 nlen) {
    u64 blen = nlen;
    u64 i = 0;
    u8* s = (u8*)name;
    while (i < nlen) {
        if (s[i] == 91) {
            blen = i;
            break;
        }
        i = i + 1;
    }
    if (map_get(sh:m_arrlen, name, blen) == 1) {
        u64 sb2 = sb_new();
        u64 llen = arr_len_of(name, blen);
        u64 idx = 0;
        u64 found_v = 0;
        u64 fptr = 0;
        u64 flen = 0;
        sb_putc(sb2, 97);
        if (map_get(sh:m_exported, name, blen) == 1) { sb_putc(sb2, 120); }
        if (vars_has_attr(name, blen, 105) == 1) { sb_putc(sb2, 105); }
        if (vars_has_attr(name, blen, 108) == 1) { sb_putc(sb2, 108); }
        if (vars_has_attr(name, blen, 117) == 1) { sb_putc(sb2, 117); }
        if (vars_has_attr(name, blen, 114) == 1 || map_get(sh:m_readonly, name, blen) == 1) { sb_putc(sb2, 114); }
        while (idx < llen) {
            u64 ck = sb_new();
            arr_elem_key(ck, name, blen, idx);
            if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
                found_v = 1;
                fptr = sh:gm_vptr;
                flen = sh:gm_vlen;
                break;
            }
            idx = idx + 1;
        }
        sb_puts(out, "declare -");
        sb_putn(out, sb_ptr(sb2), sb_len(sb2));
        sb_putc(out, 32);
        sb_putn(out, name, blen);
        if (found_v == 1) {
            sb_putc(out, 61);
            shell_quote_value_sb(out, fptr, flen);
        }
        return;
    }
    if (map_get(sh:m_assoc_names, name, blen) == 1) {
        sb_puts(out, "declare -A");
        if (map_get(sh:m_exported, name, blen) == 1) { sb_putc(out, 120); }
        sb_putc(out, 32);
        sb_putn(out, name, blen);
        return;
    }
    if (1) {
        u64 vptr = (u64)"";
        u64 vlen = 0;
        vars_get_wrapped(name, blen);
        if (sh:vg_found == 1) {
            vptr = dup_bytes(sh:vg_ptr, sh:vg_len);
            vlen = sh:vg_len;
        }
        scalar_assignment_repr_sb(out, name, blen, vptr, vlen);
    }
}

fn transform_parameter_sb(u64 out, u64 vptr, u64 vlen, u64 kind, u64 name, u64 nlen) {
    if (kind == 81) {
        shell_quote_value_sb(out, vptr, vlen);
        return;
    }
    if (kind == 85) {
        case_transform_sb(out, vptr, vlen, 1, 1);
        return;
    }
    if (kind == 117) {
        case_transform_sb(out, vptr, vlen, 1, 0);
        return;
    }
    if (kind == 76) {
        case_transform_sb(out, vptr, vlen, 0, 1);
        return;
    }
    if (kind == 69) {
        printf_interpret_escapes_sb(out, vptr, vlen);
        return;
    }
    if (kind == 65) {
        at_a_repr_sb(out, name, nlen);
        return;
    }
    if (kind == 97) {
        u64 blen = nlen;
        u64 i = 0;
        u8* s = (u8*)name;
        while (i < nlen) {
            if (s[i] == 91) {
                blen = i;
                break;
            }
            i = i + 1;
        }
        if (map_get(sh:m_arrlen, name, blen) == 1) { sb_putc(out, 97); }
        if (map_get(sh:m_assoc_names, name, blen) == 1) { sb_putc(out, 65); }
        if (map_get(sh:m_exported, name, blen) == 1) { sb_putc(out, 120); }
        if (vars_has_attr(name, blen, 105) == 1) { sb_putc(out, 105); }
        if (vars_has_attr(name, blen, 108) == 1) { sb_putc(out, 108); }
        if (vars_has_attr(name, blen, 117) == 1) { sb_putc(out, 117); }
        if (map_get(sh:m_namerefs, name, blen) == 1) { sb_putc(out, 110); }
        if (map_get(sh:m_readonly, name, blen) == 1) { sb_putc(out, 114); }
        return;
    }
    if (kind == 107) {
        u64 blen = nlen;
        u64 i = 0;
        u8* s = (u8*)name;
        u64 has_bracket = 0;
        while (i < nlen) {
            if (s[i] == 91) {
                blen = i;
                has_bracket = 1;
                break;
            }
            i = i + 1;
        }
        if (has_bracket == 1) {
            if (map_get(sh:m_assoc_names, name, blen) == 1) {
            } else {
                shell_quote_value_sb(out, vptr, vlen);
            }
            return;
        }
        if (map_get(sh:m_assoc_names, name, blen) == 1) {
            return;
        }
        if (map_get(sh:m_arrlen, name, blen) == 1) {
            shell_quote_value_sb(out, vptr, vlen);
        }
        return;
    }
    sb_putn(out, vptr, vlen);
}

fn prefix_names_sb(u64 out, u64 prefix, u64 plen) {
    u8* specials[18];
    u64 keys = ub_new();
    u64 i = 0;
    u64 j = 0;
    specials[0] = "BASH";
    specials[1] = "BASHOPTS";
    specials[2] = "BASHPID";
    specials[3] = "BASH_ALIASES";
    specials[4] = "BASH_ARGC";
    specials[5] = "BASH_ARGV";
    specials[6] = "BASH_ARGV0";
    specials[7] = "BASH_CMDS";
    specials[8] = "BASH_COMMAND";
    specials[9] = "BASH_EXECUTION_STRING";
    specials[10] = "BASH_LINENO";
    specials[11] = "BASH_LOADABLES_PATH";
    specials[12] = "BASH_MONOSECONDS";
    specials[13] = "BASH_SUBSHELL";
    specials[14] = "BASH_SOURCE";
    specials[15] = "BASH_VERSINFO";
    specials[16] = "BASH_VERSION";
    specials[17] = "BASH_COMPAT";
    map_collect_keys(sh:m_vars, keys);
    if (1) {
        u64 ek = ub_new();
        map_collect_keys(sh:m_exported, ek);
        j = 0;
        while (j < ub_len(ek)) {
            ub_push(keys, ub_at(ek, j));
            ub_push(keys, ub_at(ek, j + 1));
            j = j + 2;
        }
    }
    j = 0;
    while (j < 18) {
        ub_push(keys, (u64)specials[j]);
        ub_push(keys, strlen(specials[j]));
        j = j + 1;
    }
    // filter by prefix
    if (1) {
        u64 f = ub_new();
        i = 0;
        while (i < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, i * 2);
            u64 kl = ub_at(keys, i * 2 + 1);
            if (kl >= plen && memcmp((u8*)kp, (u8*)prefix, plen) == 0) {
                ub_push(f, kp);
                ub_push(f, kl);
            }
            i = i + 1;
        }
        keys = f;
    }
    sort_key_pairs(keys);
    if (1) {
        u64 first = 1;
        u64 prevp = 0;
        i = 0;
        while (i < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, i * 2);
            u64 kl = ub_at(keys, i * 2 + 1);
            if (i == 0) {
                sb_putn(out, kp, kl);
                first = 0;
            } else if (str_cmp_bytes(prevp, ub_at(keys, (i - 1) * 2 + 1), kp, kl) != 0) {
                if (first == 0) { sb_putc(out, 32); }
                first = 0;
                sb_putn(out, kp, kl);
            }
            prevp = kp;
            i = i + 1;
        }
    }
}

fn array_indices_ub(u64 base, u64 blen, u64 out_ub) {
    if (map_get(sh:m_assoc_names, base, blen) == 1) {
        u8* buckets = (u8*)load_u64_at((u8*)sh:m_assoc, 0);
        u64 cap = load_u64_at((u8*)sh:m_assoc, 1);
        u64 k = 0;
        while (k < cap) {
            if (load_u64_at(buckets, k * 5 + 4) == 1) {
                u64 kp = load_u64_at(buckets, k * 5);
                u64 kl = load_u64_at(buckets, k * 5 + 1);
                if (kl > blen && byte_at(kp, blen) == 1 && memcmp((u8*)kp, (u8*)base, blen) == 0) {
                    ub_push(out_ub, dup_bytes(kp + blen + 1, kl - blen - 1));
                    ub_push(out_ub, kl - blen - 1);
                }
            }
            k = k + 1;
        }
        sort_key_pairs(out_ub);
        return;
    }
    if (1) {
        u64 llen = arr_len_of(base, blen);
        u64 i = 0;
        while (i < llen) {
            u64 ck = sb_new();
            arr_elem_key(ck, base, blen, i);
            if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
                u64 d = dec_dup(i);
                ub_push(out_ub, d);
                ub_push(out_ub, strlen((u8*)d));
            }
            i = i + 1;
        }
    }
}

// ---------- expand_part / expand_word ----------
fn eval_arith_stub_sb(u64 out, u64 ptr, u64 len) {
    u64 expr = expand_arith_cmdsubs(ptr, len);
    eval_arith_sb(out, sb_ptr(expr), sb_len(expr));
}

fn expand_arith_cmdsubs(u64 pptr, u64 plen) -> u64 {
    u64 outb = sb_new();
    u64 i = 0;
    while (i < plen) {
        if (byte_at(pptr, i) == 36 && i + 1 < plen && byte_at(pptr, i + 1) == 40) {
            u64 start = i + 2;
            u64 depth = 1;
            u64 j = start;
            u64 in_s = 0;
            u64 in_d = 0;
            while (j < plen && depth > 0) {
                u8 c = byte_at(pptr, j);
                if (c == 39 && in_d == 0) {
                    if (in_s == 1) { in_s = 0; } else { in_s = 1; }
                } else if (c == 34 && in_s == 0) {
                    if (in_d == 1) { in_d = 0; } else { in_d = 1; }
                } else if (c == 40 && in_s == 0 && in_d == 0) {
                    depth = depth + 1;
                } else if (c == 41 && in_s == 0 && in_d == 0) {
                    depth = depth - 1;
                }
                if (depth > 0) { j = j + 1; }
            }
            if (depth == 0) {
                u64 cap = sb_new();
                u64 a = 0;
                u64 b = 0;
                cmd_substitute(cap, pptr + start, j - start);
                b = sb_len(cap);
                while (b > 0 && (byte_at(sb_ptr(cap), b - 1) == 10 || byte_at(sb_ptr(cap), b - 1) == 13)) { b = b - 1; }
                while (a < b && (byte_at(sb_ptr(cap), a) == 32 || byte_at(sb_ptr(cap), a) == 9 || byte_at(sb_ptr(cap), a) == 10 || byte_at(sb_ptr(cap), a) == 13)) { a = a + 1; }
                while (b > a && (byte_at(sb_ptr(cap), b - 1) == 32 || byte_at(sb_ptr(cap), b - 1) == 9 || byte_at(sb_ptr(cap), b - 1) == 10 || byte_at(sb_ptr(cap), b - 1) == 13)) { b = b - 1; }
                sb_putn(outb, sb_ptr(cap) + a, b - a);
                i = j + 1;
                continue;
            }
        }
        sb_putc(outb, byte_at(pptr, i));
        i = i + 1;
    }
    return(outb);
}

fn expand_param_word_sb(u64 ptr, u64 len) -> u64 {
    u64 out = sb_new();
    u64 save_ptr = sh:in_ptr;
    u64 save_len = sh:in_len;
    u64 save_pos = sh:in_pos;
    u64 save_tok = sh:tok_len;
    u64 save_hd = sh:hd_n;
    u64 i = 0;
    sh:in_ptr = ptr;
    sh:in_len = len;
    sh:in_pos = 0;
    lex_all();
    i = save_tok;
    while (i < sh:tok_len) {
        if (load_u64_at((u8*)sh:tok_kind, i) == 0) {
            u64 wid = load_u64_at((u8*)sh:tok_a, i);
            u64 first = load_u64_at((u8*)sh:w_first, wid);
            u64 cnt = load_u64_at((u8*)sh:w_np, wid);
            u64 j = 0;
            while (j < cnt) {
                expand_part(out, load_u64_at((u8*)sh:topl_ptr, first + j));
                j = j + 1;
            }
        }
        i = i + 1;
    }
    sh:tok_len = save_tok;
    sh:hd_n = save_hd;
    sh:in_ptr = save_ptr;
    sh:in_len = save_len;
    sh:in_pos = save_pos;
    return(out);
}

fn parse_array_subscript(u64 nptr, u64 nlen) -> u64 {
    u8* s = (u8*)nptr;
    u64 i = 0;
    sh:as_found = 0;
    while (i < nlen) {
        if (s[i] == 91) {
            if (nlen == 0 || s[nlen - 1] != 93) { return(0); }
            sh:as_found = 1;
            sh:as_base = nptr;
            sh:as_baselen = i;
            sh:as_idx = nptr + i + 1;
            sh:as_idxlen = nlen - i - 2;
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn array_index_of(u64 iptr, u64 ilen, u64 base, u64 blen) -> u64 {
    i64 parsed = 0;
    if (str_eq_lit(iptr, ilen, "@") == 1 || str_eq_lit(iptr, ilen, "*") == 1) { return(0); }
    if (strict_i64(iptr, ilen) == 1) {
        parsed = parse_i64_dec(iptr, ilen);
    } else {
        parsed = 0;
    }
    if (parsed < 0) {
        u64 llen = vars_get_array_len(base, blen);
        if ((i64)llen + parsed < 0) { return(0); }
        return((u64)((i64)llen + parsed));
    }
    return((u64)parsed);
}

fn sb_set_from(u64 sb, u64 ptr, u64 len) {
    store_u64_at((u8*)sb, 1, 0);
    sb_putn(sb, ptr, len);
}

fn xp_apply_op(u64 sb, u64 pid, u64 name, u64 nlen, u64 is_unset, u64 arr_mode, u64 arr_base, u64 arr_blen, u64 arr_idx) {
    u64 opk = load_u64_at((u8*)sh:p_opk, pid);
    u64 s1 = load_u64_at((u8*)sh:p_s1, pid);
    u64 sl1 = load_u64_at((u8*)sh:p_slen1, pid);
    u64 s2 = load_u64_at((u8*)sh:p_s2, pid);
    u64 sl2 = load_u64_at((u8*)sh:p_slen2, pid);
    u64 flag = load_u64_at((u8*)sh:p_flag, pid);
    u64 ch = load_u64_at((u8*)sh:p_char, pid);
    u64 val_is_empty = 0;
    if (sb_len(sb) == 0) { val_is_empty = 1; }
    if (opk == 0 || opk == 5) { return; }
    if (opk == 1) {
        if (arr_mode == 1) {
            if (val_is_empty == 1) {
                u64 v = expand_param_word_sb(s1, sl1);
                sb_set_from(sb, sb_ptr(v), sb_len(v));
            }
        } else if ((flag == 1 && val_is_empty == 1) || (flag == 0 && is_unset == 1)) {
            u64 v = expand_param_word_sb(s1, sl1);
            sb_set_from(sb, sb_ptr(v), sb_len(v));
        }
        return;
    }
    if (opk == 2) {
        if (arr_mode == 1) {
            if (val_is_empty == 1) {
                u64 v = expand_param_word_sb(s1, sl1);
                sb_set_from(sb, sb_ptr(v), sb_len(v));
                vars_set_array_elem(arr_base, arr_blen, arr_idx, sb_ptr(sb), sb_len(sb));
            }
        } else if ((flag == 1 && val_is_empty == 1) || (flag == 0 && is_unset == 1)) {
            u64 v = expand_param_word_sb(s1, sl1);
            sb_set_from(sb, sb_ptr(v), sb_len(v));
            vars_set(name, nlen, sb_ptr(sb), sb_len(sb), 0);
        }
        return;
    }
    if (opk == 3) {
        u64 trig = 0;
        if (arr_mode == 1) {
            if (val_is_empty == 1) { trig = 1; }
        } else if ((flag == 1 && val_is_empty == 1) || (flag == 0 && is_unset == 1)) {
            trig = 1;
        }
        if (trig == 1) {
            u64 msg = expand_param_word_sb(s1, sl1);
            eprint("sfsh: ");
            if (arr_mode == 1) {
                u8 nb[24];
                eprint_n(arr_base, arr_blen);
                eprint("[");
                utoa(arr_idx, nb*adr);
                eprint(nb*adr);
                eprint("]: ");
            } else {
                eprint_n(name, nlen);
                eprint(": ");
            }
            eprint_n(sb_ptr(msg), sb_len(msg));
            eprint("\n");
            sh:v_nounset = 1;
            store_u64_at((u8*)sb, 1, 0);
        }
        return;
    }
    if (opk == 4) {
        if (arr_mode == 1) {
            if (val_is_empty == 0) {
                u64 v = expand_param_word_sb(s1, sl1);
                sb_set_from(sb, sb_ptr(v), sb_len(v));
            } else {
                store_u64_at((u8*)sb, 1, 0);
            }
        } else if (flag == 1) {
            if (val_is_empty == 0) {
                u64 v = expand_param_word_sb(s1, sl1);
                sb_set_from(sb, sb_ptr(v), sb_len(v));
            } else {
                store_u64_at((u8*)sb, 1, 0);
            }
        } else if (is_unset == 0) {
            u64 v = expand_param_word_sb(s1, sl1);
            sb_set_from(sb, sb_ptr(v), sb_len(v));
        } else {
            store_u64_at((u8*)sb, 1, 0);
        }
        return;
    }
    if (opk == 6) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 total = char_count(vptr, vlen);
        u64 start = resolve_offset(s1, sl1, total);
        u64 nb = sb_new();
        sb_skip_chars(nb, vptr, vlen, start);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 7) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 total = char_count(vptr, vlen);
        u64 start = resolve_offset(s1, sl1, total);
        u64 length = resolve_length(s2, sl2, start, total);
        u64 nb = sb_new();
        u64 tmp = sb_new();
        sb_skip_chars(tmp, vptr, vlen, start);
        sb_take_chars(nb, sb_ptr(tmp), sb_len(tmp), length);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 8 || opk == 9) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        remove_prefix_sb(nb, vptr, vlen, s1, sl1, opk == 9);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 10 || opk == 11) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        remove_suffix_sb(nb, vptr, vlen, s1, sl1, opk == 11);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 12) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        replace_pattern_sb(nb, vptr, vlen, s1, sl1, s2, sl2, flag, 0, 0);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 13) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        replace_pattern_sb(nb, vptr, vlen, s1, sl1, s2, sl2, 0, 1, 0);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 14) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        replace_pattern_sb(nb, vptr, vlen, s1, sl1, s2, sl2, 0, 0, 1);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 15 || opk == 16 || opk == 17 || opk == 18) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        case_transform_sb(nb, vptr, vlen, opk == 15 || opk == 16, opk == 16 || opk == 18);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 19) {
        u64 vptr = sb_ptr(sb);
        u64 vlen = sb_len(sb);
        vars_get_wrapped(vptr, vlen);
        if (sh:vg_found == 1) {
            sb_set_from(sb, sh:vg_ptr, sh:vg_len);
        } else {
            store_u64_at((u8*)sb, 1, 0);
        }
        return;
    }
    if (opk == 21) {
        u64 nb = sb_new();
        prefix_names_sb(nb, name, nlen);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
    if (opk == 20) {
        u64 blen = nlen;
        u64 i = 0;
        u8* s = (u8*)name;
        u64 idxs = ub_new();
        while (i < nlen) {
            if (s[i] == 91) {
                blen = i;
                break;
            }
            i = i + 1;
        }
        array_indices_ub(name, blen, idxs);
        if (1) {
            u64 nb = sb_new();
            u64 j = 0;
            while (j < ub_len(idxs) / 2) {
                if (j > 0) { sb_putc(nb, 32); }
                sb_putn(nb, ub_at(idxs, j * 2), ub_at(idxs, j * 2 + 1));
                j = j + 1;
            }
            sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        }
        return;
    }
    if (opk == 22) {
        u64 vptr = dup_bytes(sb_ptr(sb), sb_len(sb));
        u64 vlen = sb_len(sb);
        u64 nb = sb_new();
        transform_parameter_sb(nb, vptr, vlen, ch, name, nlen);
        sb_set_from(sb, sb_ptr(nb), sb_len(nb));
        return;
    }
}

fn xp_param(u64 sb, u64 pid) {
    u64 name = load_u64_at((u8*)sh:p_ptr, pid);
    u64 nlen = load_u64_at((u8*)sh:p_len, pid);
    u64 opk = load_u64_at((u8*)sh:p_opk, pid);
    if (opk == 20) {
        u64 blen = nlen;
        u64 i = 0;
        u8* s = (u8*)name;
        u64 idxs = ub_new();
        u64 j = 0;
        while (i < nlen) {
            if (s[i] == 91) {
                blen = i;
                break;
            }
            i = i + 1;
        }
        array_indices_ub(name, blen, idxs);
        while (j < ub_len(idxs) / 2) {
            if (j > 0) { sb_putc(sb, 32); }
            sb_putn(sb, ub_at(idxs, j * 2), ub_at(idxs, j * 2 + 1));
            j = j + 1;
        }
        return;
    }
    if (parse_array_subscript(name, nlen) == 1) {
        u64 base = sh:as_base;
        u64 blen = sh:as_baselen;
        u64 idxp = sh:as_idx;
        u64 idxl = sh:as_idxlen;
        if (opk == 5) {
            u8 nb[24];
            if (str_eq_lit(idxp, idxl, "@") == 1 || str_eq_lit(idxp, idxl, "*") == 1) {
                u64 ln = 0;
                if (str_eq_lit(base, blen, "FUNCNAME") == 1) {
                    ln = sh:fn_n;
                } else {
                    ln = vars_array_assigned_len(base, blen);
                }
                utoa(ln, nb*adr);
                sb_putn(sb, nb*adr, strlen(nb*adr));
            } else {
                u64 ecount = 0;
                if (assoc_get_elem(base, blen, idxp, idxl) == 1) {
                    ecount = char_count(sh:gm_vptr, sh:gm_vlen);
                } else {
                    u64 aidx = array_index_of(idxp, idxl, base, blen);
                    if (vars_get_array_elem(base, blen, aidx) == 1) {
                        ecount = char_count(sh:gm_vptr, sh:gm_vlen);
                    }
                }
                utoa(ecount, nb*adr);
                sb_putn(sb, nb*adr, strlen(nb*adr));
            }
            return;
        }
        if (opk == 22 && load_u64_at((u8*)sh:p_char, pid) == 65 && str_eq_lit(idxp, idxl, "@") == 1) {
            array_assignment_repr_sb(sb, base, blen);
            return;
        }
        if (str_eq_lit(idxp, idxl, "@") == 1) {
            u64 mapped_ops = 0;
            if (opk == 12 || opk == 13 || opk == 14 || opk == 8 || opk == 9 || opk == 10 || opk == 11 || opk == 15 || opk == 16 || opk == 17 || opk == 18 || opk == 22) {
                mapped_ops = 1;
            }
            if (mapped_ops == 1) {
                u64 vals = ub_new();
                u64 vi = 0;
                vars_array_values(base, blen, vals);
                while (vi < ub_len(vals) / 2) {
                    u64 v = sb_new();
                    sb_putn(v, ub_at(vals, vi * 2), ub_at(vals, vi * 2 + 1));
                    xp_apply_op(v, pid, name, nlen, 0, 1, base, blen, 0);
                    if (vi > 0) { sb_putc(sb, 32); }
                    sb_putn(sb, sb_ptr(v), sb_len(v));
                    vi = vi + 1;
                }
                return;
            }
        }
        if (str_eq_lit(idxp, idxl, "@") == 1 || str_eq_lit(idxp, idxl, "*") == 1) {
            u64 vals = ub_new();
            u64 start = 0;
            u64 take = 0;
            u64 sep = 32;
            u64 vi = 0;
            vars_array_values(base, blen, vals);
            take = ub_len(vals) / 2;
            if (opk == 6) {
                start = resolve_offset(load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), take);
                if (start > take) { start = take; }
                take = take - start;
            } else if (opk == 7) {
                start = resolve_offset(load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), take);
                take = resolve_length(load_u64_at((u8*)sh:p_s2, pid), load_u64_at((u8*)sh:p_slen2, pid), start, take);
                if (start > ub_len(vals) / 2) { start = ub_len(vals) / 2; }
            }
            if (str_eq_lit(idxp, idxl, "*") == 1) {
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) {
                    sep = (u64)byte_at(sh:vg_ptr, 0);
                }
            }
            vi = start;
            while (vi < start + take && vi < ub_len(vals) / 2) {
                if (vi > start) { sb_putc(sb, (u8)sep); }
                sb_putn(sb, ub_at(vals, vi * 2), ub_at(vals, vi * 2 + 1));
                vi = vi + 1;
            }
            return;
        }
        if (1) {
            u64 val = sb_new();
            u64 aidx = array_index_of(idxp, idxl, base, blen);
            if (assoc_get_elem(base, blen, idxp, idxl) == 1) {
                sb_putn(val, sh:gm_vptr, sh:gm_vlen);
            } else if (vars_get_array_elem(base, blen, aidx) == 1) {
                sb_putn(val, sh:gm_vptr, sh:gm_vlen);
            }
            xp_apply_op(val, pid, name, nlen, 0, 1, base, blen, aidx);
            sb_putn(sb, sb_ptr(val), sb_len(val));
            return;
        }
    }
    if (nlen == 1 && (byte_at(name, 0) == 64 || byte_at(name, 0) == 42)) {
        u64 is_star = 0;
        if (byte_at(name, 0) == 42) { is_star = 1; }
        if (opk == 6) {
            u64 offp = load_u64_at((u8*)sh:p_s1, pid);
            u64 offl = load_u64_at((u8*)sh:p_slen1, pid);
            u64 start = 0;
            u64 tl = trim_range(offp, offl);
            u8* os = (u8*)offp + sh:pa_offset;
            u64 vi = 0;
            u64 sep = 32;
            if (tl > 0 && os[0] == 45) {
                u64 nn = parse_trim_usize(offp + sh:pa_offset + 1, tl - 1);
                if (nn > sh:pos_n) {
                    start = 0;
                } else {
                    start = sh:pos_n - nn;
                }
            } else {
                start = parse_trim_usize(offp, offl);
                if (start > 0) { start = start - 1; }
            }
            if (is_star == 1) {
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
            }
            vi = start;
            while (vi < sh:pos_n) {
                if (vi > start) { sb_putc(sb, (u8)sep); }
                sb_putn(sb, load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                vi = vi + 1;
            }
            return;
        }
        if (opk == 7) {
            u64 offp = load_u64_at((u8*)sh:p_s1, pid);
            u64 offl = load_u64_at((u8*)sh:p_slen1, pid);
            u64 lenp = load_u64_at((u8*)sh:p_s2, pid);
            u64 lenl = load_u64_at((u8*)sh:p_slen2, pid);
            u64 start = 0;
            u64 length = 0;
            u64 tl = trim_range(offp, offl);
            u8* os = (u8*)offp + sh:pa_offset;
            u64 vi = 0;
            u64 endv = 0;
            u64 sep = 32;
            if (tl > 0 && os[0] == 45) {
                u64 nn = parse_trim_usize(offp + sh:pa_offset + 1, tl - 1);
                if (nn > sh:pos_n) {
                    start = 0;
                } else {
                    start = sh:pos_n - nn;
                }
            } else {
                start = parse_trim_usize(offp, offl);
                if (start > 0) { start = start - 1; }
            }
            length = resolve_length(lenp, lenl, start, sh:pos_n);
            endv = start + length;
            if (endv > sh:pos_n) { endv = sh:pos_n; }
            if (is_star == 1) {
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
            }
            vi = start;
            while (vi < endv) {
                if (vi > start) { sb_putc(sb, (u8)sep); }
                sb_putn(sb, load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                vi = vi + 1;
            }
            return;
        }
        if (1) {
            u64 sep = 32;
            u64 vi = 0;
            if (is_star == 1) {
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
            }
            while (vi < sh:pos_n) {
                if (vi > 0) { sb_putc(sb, (u8)sep); }
                sb_putn(sb, load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                vi = vi + 1;
            }
            return;
        }
    }
    if (1) {
        u64 clean_len = nlen;
        u64 i = 0;
        u8* s = (u8*)name;
        u64 val = sb_new();
        u64 is_unset = 0;
        while (i < nlen) {
            if (s[i] == 91) {
                clean_len = i;
                break;
            }
            i = i + 1;
        }
        if (str_eq_lit(name, clean_len, "BASH_SOURCE") == 1) {
            vars_get_wrapped((u64)"0", 1);
            if (sh:vg_found == 1) { sb_putn(val, sh:vg_ptr, sh:vg_len); }
        } else if (str_eq_lit(name, clean_len, "BASH_LINENO") == 1) {
            sb_putc(val, 49);
        } else if (str_eq_lit(name, clean_len, "FUNCNAME") == 1) {
            vars_get_wrapped((u64)"FUNCNAME", 8);
            if (sh:vg_found == 1) { sb_putn(val, sh:vg_ptr, sh:vg_len); }
        } else if (str_eq_lit(name, clean_len, "EUID") == 1) {
            u8 nb[24];
            utoa(sys_geteuid(), nb*adr);
            sb_putn(val, nb*adr, strlen(nb*adr));
        } else if (str_eq_lit(name, clean_len, "UID") == 1) {
            u8 nb[24];
            utoa(sys_getuid(), nb*adr);
            sb_putn(val, nb*adr, strlen(nb*adr));
        } else if (str_eq_lit(name, clean_len, "SECONDS") == 1) {
            sb_putc(val, 48);
        } else if (str_eq_lit(name, clean_len, "LINENO") == 1) {
            sb_putc(val, 49);
        } else {
            vars_get_wrapped(name, clean_len);
            if (sh:vg_found == 1) {
                sb_putn(val, sh:vg_ptr, sh:vg_len);
            } else {
                is_unset = 1;
            }
        }
        if (is_unset == 1 && sh:opt_u == 1 && opk == 0) {
            if (sh:v_nounset == 0) {
                eprint("sfsh: ");
                eprint_n(name, clean_len);
                eprint(": unbound variable\n");
            }
            sh:v_nounset = 1;
        }
        if (opk == 5) {
            vars_get_wrapped(name, nlen);
            store_u64_at((u8*)val, 1, 0);
            if (sh:vg_found == 1) {
                u8 nb[24];
                utoa(sh:vg_len, nb*adr);
                sb_putn(val, nb*adr, strlen(nb*adr));
            } else {
                sb_putc(val, 48);
            }
            sb_putn(sb, sb_ptr(val), sb_len(val));
            return;
        }
        if (opk == 6) {
            u64 vptr = 0;
            u64 vlen = 0;
            u64 total = 0;
            u64 start = 0;
            u64 nb2 = sb_new();
            vars_get_wrapped(name, nlen);
            if (sh:vg_found == 1) {
                vptr = sh:vg_ptr;
                vlen = sh:vg_len;
            }
            total = char_count(vptr, vlen);
            start = resolve_offset(load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), total);
            sb_skip_chars(nb2, vptr, vlen, start);
            sb_set_from(val, sb_ptr(nb2), sb_len(nb2));
            sb_putn(sb, sb_ptr(val), sb_len(val));
            return;
        }
        if (opk == 7) {
            u64 vptr = 0;
            u64 vlen = 0;
            u64 total = 0;
            u64 start = 0;
            u64 length = 0;
            u64 nb2 = sb_new();
            u64 tmp = sb_new();
            vars_get_wrapped(name, nlen);
            if (sh:vg_found == 1) {
                vptr = sh:vg_ptr;
                vlen = sh:vg_len;
            }
            total = char_count(vptr, vlen);
            start = resolve_offset(load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), total);
            length = resolve_length(load_u64_at((u8*)sh:p_s2, pid), load_u64_at((u8*)sh:p_slen2, pid), start, total);
            sb_skip_chars(tmp, vptr, vlen, start);
            sb_take_chars(nb2, sb_ptr(tmp), sb_len(tmp), length);
            sb_set_from(val, sb_ptr(nb2), sb_len(nb2));
            sb_putn(sb, sb_ptr(val), sb_len(val));
            return;
        }
        if (opk == 8 || opk == 9 || opk == 10 || opk == 11) {
            u64 vptr = 0;
            u64 vlen = 0;
            u64 nb2 = sb_new();
            vars_get_wrapped(name, nlen);
            if (sh:vg_found == 1) {
                vptr = sh:vg_ptr;
                vlen = sh:vg_len;
            }
            if (opk == 8 || opk == 9) {
                remove_prefix_sb(nb2, vptr, vlen, load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), opk == 9);
            } else {
                remove_suffix_sb(nb2, vptr, vlen, load_u64_at((u8*)sh:p_s1, pid), load_u64_at((u8*)sh:p_slen1, pid), opk == 11);
            }
            sb_set_from(val, sb_ptr(nb2), sb_len(nb2));
            sb_putn(sb, sb_ptr(val), sb_len(val));
            return;
        }
        xp_apply_op(val, pid, name, nlen, is_unset, 0, 0, 0, 0);
        sb_putn(sb, sb_ptr(val), sb_len(val));
    }
}

fn expand_part(u64 sb, u64 pid) {
    u64 kind = load_u64_at((u8*)sh:p_kind, pid);
    u64 ptr = load_u64_at((u8*)sh:p_ptr, pid);
    u64 len = load_u64_at((u8*)sh:p_len, pid);
    if (kind == 0 || kind == 1) {
        sb_putn(sb, ptr, len);
        return;
    }
    if (kind == 3) {
        if (len == 0) {
            if (map_get(sh:m_exported, (u64)"HOME", 4) == 1) {
                sb_putn(sb, sh:gm_vptr, sh:gm_vlen);
            }
        } else {
            lookup_user_home(ptr, len);
            if (sh:lh_found == 1) {
                sb_putn(sb, sh:lh_ptr, sh:lh_len);
            } else {
                sb_putc(sb, 126);
                sb_putn(sb, ptr, len);
            }
        }
        return;
    }
    if (kind == 4) {
        xp_param(sb, pid);
        return;
    }
    if (kind == 2) {
        u64 first = load_u64_at((u8*)sh:p_sub1, pid);
        u64 cnt = load_u64_at((u8*)sh:p_sub2, pid);
        u64 i = 0;
        while (i < cnt) {
            expand_part(sb, first + i);
            i = i + 1;
        }
        return;
    }
    if (kind == 6) {
        eval_arith_stub_sb(sb, ptr, len);
        return;
    }
    if (kind == 5) {
        cmd_substitute(sb, ptr, len);
        return;
    }
    if (kind == 7) {
        spawn_procsub(ptr, len, 1, sb);
        return;
    }
    if (kind == 8) {
        spawn_procsub(ptr, len, 0, sb);
        return;
    }
}

fn expand_assignment(u64 wid) -> u64 {
    u64 sb = sb_new();
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    while (i < cnt) {
        expand_part(sb, load_u64_at((u8*)sh:topl_ptr, first + i));
        i = i + 1;
    }
    return(sb);
}

fn fs_push_field(u64 fb, u64 fq, u64 quoted) {
    ub_push(fb, sb_new());
    ub_push(fq, quoted);
}

fn split_into_fields_quoted(u64 sptr, u64 slen, u64 ifs_ptr, u64 ifs_len, u64 fb, u64 fq) {
    u8* s = (u8*)sptr;
    u8* ifs = (u8*)ifs_ptr;
    u64 i = 0;
    u64 prev_ws = 0;
    if (ifs_len == 0) {
        sb_putn(ub_at(fb, ub_len(fb) - 1), sptr, slen);
        return;
    }
    while (i < slen) {
        u8 c = s[i];
        u64 j = 0;
        u64 in_ifs = 0;
        while (j < ifs_len) {
            if (ifs[j] == c) { in_ifs = 1; }
            j = j + 1;
        }
        if (in_ifs == 1) {
            u64 is_ws = 0;
            if (c == 32 || c == 9 || c == 10) { is_ws = 1; }
            if (is_ws == 1 && prev_ws == 1) {
                i = i + 1;
                continue;
            }
            if (sb_len(ub_at(fb, ub_len(fb) - 1)) != 0) {
                fs_push_field(fb, fq, 0);
            }
            prev_ws = is_ws;
        } else {
            sb_putc(ub_at(fb, ub_len(fb) - 1), c);
            prev_ws = 0;
        }
        i = i + 1;
    }
}

fn expand_dquote_fields(u64 first, u64 cnt) -> u64 {
    u64 fields = ub_new();
    u64 i = 0;
    if (cnt == 1) {
        u64 pid = first;
        if (load_u64_at((u8*)sh:p_kind, pid) == 4 && load_u64_at((u8*)sh:p_opk, pid) == 0) {
            u64 name = load_u64_at((u8*)sh:p_ptr, pid);
            u64 nlen = load_u64_at((u8*)sh:p_len, pid);
            if (parse_array_subscript(name, nlen) == 1) {
                if (str_eq_lit(sh:as_idx, sh:as_idxlen, "@") == 1) {
                    vars_array_values(sh:as_base, sh:as_baselen, fields);
                    return(fields);
                }
                if (str_eq_lit(sh:as_idx, sh:as_idxlen, "*") == 1) {
                    u64 vals = ub_new();
                    u64 sep = 32;
                    u64 sb = sb_new();
                    u64 vi = 0;
                    vars_array_values(sh:as_base, sh:as_baselen, vals);
                    vars_get_wrapped((u64)"IFS", 3);
                    if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
                    while (vi < ub_len(vals) / 2) {
                        if (vi > 0) { sb_putc(sb, (u8)sep); }
                        sb_putn(sb, ub_at(vals, vi * 2), ub_at(vals, vi * 2 + 1));
                        vi = vi + 1;
                    }
                    ub_push(fields, dup_bytes(sb_ptr(sb), sb_len(sb)));
                    ub_push(fields, sb_len(sb));
                    return(fields);
                }
            }
            if (nlen == 1 && byte_at(name, 0) == 64) {
                u64 vi = 0;
                while (vi < sh:pos_n) {
                    ub_push(fields, dup_bytes(load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi)));
                    ub_push(fields, load_u64_at((u8*)sh:pos_len, vi));
                    vi = vi + 1;
                }
                return(fields);
            }
            if (nlen == 1 && byte_at(name, 0) == 42) {
                u64 sep = 32;
                u64 sb = sb_new();
                u64 vi = 0;
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
                if (sh:pos_n == 0) {
                    ub_push(fields, dup_bytes((u64)"", 0));
                    ub_push(fields, 0);
                    return(fields);
                }
                while (vi < sh:pos_n) {
                    if (vi > 0) { sb_putc(sb, (u8)sep); }
                    sb_putn(sb, load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                    vi = vi + 1;
                }
                ub_push(fields, dup_bytes(sb_ptr(sb), sb_len(sb)));
                ub_push(fields, sb_len(sb));
                return(fields);
            }
        }
    }
    if (cnt == 1) {
        u64 pid = first;
        if (load_u64_at((u8*)sh:p_kind, pid) == 4 && load_u64_at((u8*)sh:p_opk, pid) == 22) {
            u64 name = load_u64_at((u8*)sh:p_ptr, pid);
            u64 nlen = load_u64_at((u8*)sh:p_len, pid);
            u64 tkind = load_u64_at((u8*)sh:p_char, pid);
            if (nlen == 1 && byte_at(name, 0) == 64) {
                u64 vi = 0;
                while (vi < sh:pos_n) {
                    u64 out = sb_new();
                    transform_parameter_sb(out, load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi), tkind, name, nlen);
                    ub_push(fields, dup_bytes(sb_ptr(out), sb_len(out)));
                    ub_push(fields, sb_len(out));
                    vi = vi + 1;
                }
                return(fields);
            }
            if (parse_array_subscript(name, nlen) == 1 && str_eq_lit(sh:as_idx, sh:as_idxlen, "@") == 1) {
                if (tkind == 65) {
                    u64 out = sb_new();
                    array_assignment_repr_sb(out, sh:as_base, sh:as_baselen);
                    ub_push(fields, dup_bytes(sb_ptr(out), sb_len(out)));
                    ub_push(fields, sb_len(out));
                    return(fields);
                }
                if (1) {
                    u64 vals = ub_new();
                    u64 vi = 0;
                    vars_array_values(sh:as_base, sh:as_baselen, vals);
                    while (vi < ub_len(vals) / 2) {
                        u64 out = sb_new();
                        transform_parameter_sb(out, ub_at(vals, vi * 2), ub_at(vals, vi * 2 + 1), tkind, name, nlen);
                        ub_push(fields, dup_bytes(sb_ptr(out), sb_len(out)));
                        ub_push(fields, sb_len(out));
                        vi = vi + 1;
                    }
                    return(fields);
                }
            }
        }
    }
    if (1) {
        u64 fb = ub_new();
        ub_push(fb, sb_new());
        while (i < cnt) {
            u64 pid = first + i;
            u64 kind = load_u64_at((u8*)sh:p_kind, pid);
            u64 name = load_u64_at((u8*)sh:p_ptr, pid);
            u64 nlen = load_u64_at((u8*)sh:p_len, pid);
            if (kind == 4 && load_u64_at((u8*)sh:p_opk, pid) == 0 && nlen == 1 && byte_at(name, 0) == 64) {
                u64 vi = 0;
                while (vi < sh:pos_n) {
                    if (vi > 0) {
                        ub_push(fb, sb_new());
                    }
                    sb_putn(ub_at(fb, ub_len(fb) - 1), load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                    vi = vi + 1;
                }
            } else if (kind == 4 && load_u64_at((u8*)sh:p_opk, pid) == 0 && nlen == 1 && byte_at(name, 0) == 42) {
                u64 sep = 32;
                u64 vi = 0;
                vars_get_wrapped((u64)"IFS", 3);
                if (sh:vg_found == 1 && sh:vg_len > 0) { sep = (u64)byte_at(sh:vg_ptr, 0); }
                while (vi < sh:pos_n) {
                    if (vi > 0) { sb_putc(ub_at(fb, ub_len(fb) - 1), (u8)sep); }
                    sb_putn(ub_at(fb, ub_len(fb) - 1), load_u64_at((u8*)sh:pos_ptr, vi * 2), load_u64_at((u8*)sh:pos_len, vi));
                    vi = vi + 1;
                }
            } else if (kind == 2) {
                u64 sub = expand_dquote_fields(load_u64_at((u8*)sh:p_sub1, pid), load_u64_at((u8*)sh:p_sub2, pid));
                u64 si = 0;
                while (si < ub_len(sub) / 2) {
                    if (si > 0) {
                        ub_push(fb, sb_new());
                    }
                    sb_putn(ub_at(fb, ub_len(fb) - 1), ub_at(sub, si * 2), ub_at(sub, si * 2 + 1));
                    si = si + 1;
                }
            } else {
                expand_part(ub_at(fb, ub_len(fb) - 1), pid);
            }
            i = i + 1;
        }
        i = 0;
        while (i < ub_len(fb)) {
            u64 f = ub_at(fb, i);
            ub_push(fields, dup_bytes(sb_ptr(f), sb_len(f)));
            ub_push(fields, sb_len(f));
            i = i + 1;
        }
        return(fields);
    }
}

fn expand_word(u64 wid) -> u64 {
    u64 ifs_ptr = 0;
    u64 ifs_len = 0;
    u64 fb = ub_new();
    u64 fq = ub_new();
    u64 out = ub_new();
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    vars_get_wrapped((u64)"IFS", 3);
    if (sh:vg_found == 1) {
        ifs_ptr = dup_bytes(sh:vg_ptr, sh:vg_len);
        ifs_len = sh:vg_len;
    } else {
        ifs_ptr = (u64)" \t\n";
        ifs_len = 3;
    }
    if (cnt == 1) {
        u64 pid = load_u64_at((u8*)sh:topl_ptr, first);
        if (load_u64_at((u8*)sh:p_kind, pid) == 4 && load_u64_at((u8*)sh:p_opk, pid) == 0) {
            u64 name = load_u64_at((u8*)sh:p_ptr, pid);
            u64 nlen = load_u64_at((u8*)sh:p_len, pid);
            if (parse_array_subscript(name, nlen) == 1 && (str_eq_lit(sh:as_idx, sh:as_idxlen, "@") == 1 || str_eq_lit(sh:as_idx, sh:as_idxlen, "*") == 1)) {
                u64 vals = ub_new();
                u64 vi = 0;
                vars_array_values(sh:as_base, sh:as_baselen, vals);
                if (sh:opt_f == 1) {
                    return(vals);
                }
                while (vi < ub_len(vals) / 2) {
                    glob_word(ub_at(vals, vi * 2), ub_at(vals, vi * 2 + 1), out);
                    vi = vi + 1;
                }
                return(out);
            }
        }
    }
    ub_push(fb, sb_new());
    ub_push(fq, 0);
    while (i < cnt) {
        u64 pid = load_u64_at((u8*)sh:topl_ptr, first + i);
        u64 kind = load_u64_at((u8*)sh:p_kind, pid);
        if (kind == 1) {
            sb_putn(ub_at(fb, ub_len(fb) - 1), load_u64_at((u8*)sh:p_ptr, pid), load_u64_at((u8*)sh:p_len, pid));
            store_u64_at((u8*)load_u64_at((u8*)fq, 0), ub_len(fq) - 1, 1);
        } else if (kind == 2) {
            u64 gen = expand_dquote_fields(load_u64_at((u8*)sh:p_sub1, pid), load_u64_at((u8*)sh:p_sub2, pid));
            u64 gi = 0;
            while (gi < ub_len(gen) / 2) {
                if (gi == 0) {
                    sb_putn(ub_at(fb, ub_len(fb) - 1), ub_at(gen, gi * 2), ub_at(gen, gi * 2 + 1));
                    store_u64_at((u8*)load_u64_at((u8*)fq, 0), ub_len(fq) - 1, 1);
                } else {
                    u64 nsb = sb_new();
                    sb_putn(nsb, ub_at(gen, gi * 2), ub_at(gen, gi * 2 + 1));
                    ub_push(fb, nsb);
                    ub_push(fq, 1);
                }
                gi = gi + 1;
            }
            if (ub_len(gen) == 0) {
                store_u64_at((u8*)load_u64_at((u8*)fq, 0), ub_len(fq) - 1, 1);
            }
        } else if (kind == 4 || kind == 5) {
            u64 s2 = sb_new();
            expand_part(s2, pid);
            split_into_fields_quoted(sb_ptr(s2), sb_len(s2), ifs_ptr, ifs_len, fb, fq);
        } else {
            expand_part(ub_at(fb, ub_len(fb) - 1), pid);
        }
        i = i + 1;
    }
    if (1) {
        u64 fi = 0;
        while (fi < ub_len(fb)) {
            u64 f = ub_at(fb, fi);
            u64 quoted = ub_at(fq, fi);
            u64 text_ptr = sb_ptr(f);
            u64 text_len = sb_len(f);
            if (text_len == 0 && quoted == 0) {
                fi = fi + 1;
                continue;
            }
            if (quoted == 1) {
                ub_push(out, dup_bytes(text_ptr, text_len));
                ub_push(out, text_len);
            } else {
                u64 variants = ub_new();
                u64 vi = 0;
                expand_braces(text_ptr, text_len, variants);
                while (vi < ub_len(variants) / 2) {
                    if (sh:opt_f == 1) {
                        ub_push(out, dup_bytes(ub_at(variants, vi * 2), ub_at(variants, vi * 2 + 1)));
                        ub_push(out, ub_at(variants, vi * 2 + 1));
                    } else {
                        glob_word(ub_at(variants, vi * 2), ub_at(variants, vi * 2 + 1), out);
                    }
                    vi = vi + 1;
                }
            }
            fi = fi + 1;
        }
    }
    return(out);
}

// ---------- expand-mode setup execution ----------
fn split_entries(u64 ptr, u64 len, u64 out_ub) {
    u8* s = (u8*)ptr;
    u64 cur = sb_new();
    i64 depth = 0;
    u64 quote = 0;
    u64 i = 0;
    u64 has = 0;
    while (i < len) {
        u8 c = s[i];
        if (quote != 0) {
            sb_putc(cur, c);
            if ((u64)c == quote) { quote = 0; }
            i = i + 1;
            continue;
        }
        if (c == 39 || c == 34) {
            quote = (u64)c;
            sb_putc(cur, c);
            has = 1;
            i = i + 1;
            continue;
        }
        if (c == 40 || c == 91 || c == 123) {
            depth = depth + 1;
            sb_putc(cur, c);
            has = 1;
            i = i + 1;
            continue;
        }
        if (c == 41 || c == 93 || c == 125) {
            depth = depth - 1;
            sb_putc(cur, c);
            has = 1;
            i = i + 1;
            continue;
        }
        if ((c == 32 || c == 9) && depth == 0) {
            if (has == 1) {
                ub_push(out_ub, dup_bytes(sb_ptr(cur), sb_len(cur)));
                ub_push(out_ub, sb_len(cur));
                store_u64_at((u8*)cur, 1, 0);
                has = 0;
            }
            i = i + 1;
            continue;
        }
        sb_putc(cur, c);
        has = 1;
        i = i + 1;
    }
    if (has == 1) {
        ub_push(out_ub, dup_bytes(sb_ptr(cur), sb_len(cur)));
        ub_push(out_ub, sb_len(cur));
    }
}

fn expand_value_text(u64 ptr, u64 len) -> u64 {
    u64 wid = parse_word_range(ptr, len, 0);
    return(expand_assignment(wid));
}

fn exec_setup_declare(u64 cid, u64 is_local) {
    u64 wf = load_u64_at((u8*)sh:c_c, cid);
    u64 wc = load_u64_at((u8*)sh:c_d, cid);
    u64 wi = 1;
    u64 has_a = 0;
    u64 has_A = 0;
    u64 has_x = 0;
    u64 has_r = 0;
    u64 has_n = 0;
    u64 has_c = 0;
    u64 attrs_sb = sb_new();
    while (wi < wc) {
        u64 wid = load_u64_at((u8*)sh:wl_ptr, wf + wi);
        u64 ws = word_str_sb(wid);
        u8* s = (u8*)sb_ptr(ws);
        u64 sl = sb_len(ws);
        if (sl > 1 && s[0] == 45) {
            u64 j = 1;
            while (j < sl) {
                u8 fc = s[j];
                if (fc == 65) { has_A = 1; }
                if (fc == 97) { has_a = 1; }
                if (fc == 120) { has_x = 1; }
                if (fc == 114) { has_r = 1; }
                if (fc == 110) { has_n = 1; }
                if (fc == 99) { has_c = 1; }
                if (fc == 105 || fc == 108 || fc == 117 || fc == 120 || fc == 114 || fc == 110) {
                    sb_putc(attrs_sb, fc);
                }
                j = j + 1;
            }
            wi = wi + 1;
            continue;
        }
        if (1) {
            u64 eq = 18446744073709551615;
            u64 k = 0;
            while (k < sl) {
                if (s[k] == 61) {
                    eq = k;
                    break;
                }
                k = k + 1;
            }
            if (eq != 18446744073709551615) {
                u64 nlen = eq;
                u64 append = 0;
                u64 vptr = sb_ptr(ws) + eq + 1;
                u64 vlen = sl - eq - 1;
                if (nlen > 0 && s[nlen - 1] == 43) {
                    append = 1;
                    nlen = nlen - 1;
                }
                if (has_A == 1 && vlen >= 2 && byte_at(vptr, 0) == 40 && byte_at(vptr, vlen - 1) == 41) {
                    u64 entries = ub_new();
                    u64 ei = 0;
                    u64 aidx = 0;
                    split_entries(vptr + 1, vlen - 2, entries);
                    while (ei < ub_len(entries) / 2) {
                        u64 ep = ub_at(entries, ei * 2);
                        u64 el = ub_at(entries, ei * 2 + 1);
                        u8* es = (u8*)ep;
                        if (el > 0 && es[0] == 91) {
                            u64 j = 1;
                            u64 close = 18446744073709551615;
                            while (j < el) {
                                if (es[j] == 93) {
                                    close = j;
                                    break;
                                }
                                j = j + 1;
                            }
                            if (close != 18446744073709551615 && close + 1 < el && es[close + 1] == 61) {
                                u64 v = expand_value_text(ep + close + 2, el - close - 2);
                                assoc_set_elem(sb_ptr(ws), nlen, ep + 1, close - 1, sb_ptr(v), sb_len(v));
                            }
                        } else {
                            u64 v = expand_value_text(ep, el);
                            vars_set_array_elem(sb_ptr(ws), nlen, aidx, sb_ptr(v), sb_len(v));
                            aidx = aidx + 1;
                        }
                        ei = ei + 1;
                    }
                } else if (has_a == 1 && vlen >= 2 && byte_at(vptr, 0) == 40 && byte_at(vptr, vlen - 1) == 41) {
                    u64 entries = ub_new();
                    u64 ei = 0;
                    u64 vals = ub_new();
                    split_entries(vptr + 1, vlen - 2, entries);
                    if (append == 1) {
                        vars_array_values(sb_ptr(ws), nlen, vals);
                    }
                    while (ei < ub_len(entries) / 2) {
                        u64 v = expand_value_text(ub_at(entries, ei * 2), ub_at(entries, ei * 2 + 1));
                        ub_push(vals, dup_bytes(sb_ptr(v), sb_len(v)));
                        ub_push(vals, sb_len(v));
                        ei = ei + 1;
                    }
                    vars_set_array(sb_ptr(ws), nlen, vals);
                } else if (has_n == 1) {
                    u64 v = expand_value_text(vptr, vlen);
                    map_set(sh:m_namerefs, sb_ptr(ws), nlen, sb_ptr(v), sb_len(v));
                } else {
                    u64 v = expand_value_text(vptr, vlen);
                    if (has_c == 1) {
                        u64 cap = sb_new();
                        capitalize_value(sb_ptr(v), sb_len(v), cap);
                        v = cap;
                    }
                    vars_set(sb_ptr(ws), nlen, sb_ptr(v), sb_len(v), 0);
                }
                if (has_x == 1) {
                    vars_export_name(sb_ptr(ws), nlen);
                }
                if (has_r == 1) {
                    vars_mark_readonly(sb_ptr(ws), nlen);
                }
                if (1) {
                    u64 ai = 0;
                    while (ai < sb_len(attrs_sb)) {
                        vars_add_attr(sb_ptr(ws), nlen, (u64)byte_at(sb_ptr(attrs_sb), ai));
                        ai = ai + 1;
                    }
                }
            } else {
                vars_get_wrapped(sb_ptr(ws), sl);
                if (sh:vg_found == 0) {
                    vars_set_force(sb_ptr(ws), sl, (u64)"", 0, 0);
                }
                if (has_x == 1) {
                    vars_export_name(sb_ptr(ws), sl);
                }
                if (has_r == 1) {
                    vars_mark_readonly(sb_ptr(ws), sl);
                }
                if (1) {
                    u64 ai = 0;
                    while (ai < sb_len(attrs_sb)) {
                        vars_add_attr(sb_ptr(ws), sl, (u64)byte_at(sb_ptr(attrs_sb), ai));
                        ai = ai + 1;
                    }
                }
            }
        }
        wi = wi + 1;
    }
    is_local = is_local;
}

fn exec_setup_simple(u64 cid) {
    u64 af = load_u64_at((u8*)sh:c_a, cid);
    u64 ac = load_u64_at((u8*)sh:c_b, cid);
    u64 wf = load_u64_at((u8*)sh:c_c, cid);
    u64 wc = load_u64_at((u8*)sh:c_d, cid);
    u64 ai = 0;
    if (wc > 0) {
        u64 first_sb = word_str_sb(load_u64_at((u8*)sh:wl_ptr, wf));
        u64 fp = sb_ptr(first_sb);
        u64 fl = sb_len(first_sb);
        if (str_eq_lit(fp, fl, "set") == 1 && wc > 1) {
            u64 sb2 = word_str_sb(load_u64_at((u8*)sh:wl_ptr, wf + 1));
            if (str_eq_lit(sb_ptr(sb2), sb_len(sb2), "-u") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "+u") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "-f") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "+f") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "-e") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "+e") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "-x") == 1 || str_eq_lit(sb_ptr(sb2), sb_len(sb2), "+x") == 1) {
                u64 wi2 = 1;
                u64 enable = 1;
                while (wi2 < wc) {
                    u64 wsb = word_str_sb(load_u64_at((u8*)sh:wl_ptr, wf + wi2));
                    u8* ws2 = (u8*)sb_ptr(wsb);
                    u64 wl2 = sb_len(wsb);
                    if (wl2 > 0 && ws2[0] == 45) { enable = 1; }
                    if (wl2 > 0 && ws2[0] == 43) { enable = 0; }
                    if (wl2 >= 2 && (ws2[0] == 45 || ws2[0] == 43)) {
                        u64 cj = 1;
                        while (cj < wl2) {
                            vars_set_opt((u64)ws2[cj], enable);
                            cj = cj + 1;
                        }
                    }
                    wi2 = wi2 + 1;
                }
                return;
            }
            if (str_eq_lit(sb_ptr(sb2), sb_len(sb2), "--") == 1) {
                u64 pos = ub_new();
                u64 wi2 = 2;
                while (wi2 < wc) {
                    u64 v = expand_assignment(load_u64_at((u8*)sh:wl_ptr, wf + wi2));
                    ub_push(pos, dup_bytes(sb_ptr(v), sb_len(v)));
                    ub_push(pos, sb_len(v));
                    wi2 = wi2 + 1;
                }
                vars_set_positional(pos);
                return;
            }
        }
        if (str_eq_lit(fp, fl, "shopt") == 1) {
            u64 mode = 1;
            u64 wi2 = 1;
            while (wi2 < wc) {
                u64 wsb = word_str_sb(load_u64_at((u8*)sh:wl_ptr, wf + wi2));
                if (str_eq_lit(sb_ptr(wsb), sb_len(wsb), "-s") == 1) {
                    mode = 1;
                } else if (str_eq_lit(sb_ptr(wsb), sb_len(wsb), "-u") == 1) {
                    mode = 0;
                } else {
                    vars_set_shopt(sb_ptr(wsb), sb_len(wsb), mode);
                }
                wi2 = wi2 + 1;
            }
            return;
        }
        if (str_eq_lit(fp, fl, "export") == 1 || str_eq_lit(fp, fl, "readonly") == 1) {
            u64 is_ro = 0;
            u64 wi2 = 1;
            if (str_eq_lit(fp, fl, "readonly") == 1) { is_ro = 1; }
            while (wi2 < wc) {
                u64 wsb = word_str_sb(load_u64_at((u8*)sh:wl_ptr, wf + wi2));
                u8* s = (u8*)sb_ptr(wsb);
                u64 sl = sb_len(wsb);
                u64 eq = 18446744073709551615;
                u64 k = 0;
                while (k < sl) {
                    if (s[k] == 61) {
                        eq = k;
                        break;
                    }
                    k = k + 1;
                }
                if (eq != 18446744073709551615) {
                    u64 v = expand_value_text(sb_ptr(wsb) + eq + 1, sl - eq - 1);
                    if (is_ro == 1) {
                        vars_set(sb_ptr(wsb), eq, sb_ptr(v), sb_len(v), 0);
                        vars_mark_readonly(sb_ptr(wsb), eq);
                    } else {
                        vars_set(sb_ptr(wsb), eq, sb_ptr(v), sb_len(v), 1);
                    }
                } else if (is_ro == 1) {
                    vars_mark_readonly(sb_ptr(wsb), sl);
                } else {
                    vars_export_name(sb_ptr(wsb), sl);
                }
                wi2 = wi2 + 1;
            }
            return;
        }
        if (str_eq_lit(fp, fl, "declare") == 1 || str_eq_lit(fp, fl, "local") == 1 || str_eq_lit(fp, fl, "typeset") == 1) {
            exec_setup_declare(cid, str_eq_lit(fp, fl, "local"));
            return;
        }
    }
    while (ai < ac) {
        u64 aid = af + ai;
        u64 akind = load_u64_at((u8*)sh:asg_kind, aid);
        u64 np = load_u64_at((u8*)sh:asg_np, aid);
        u64 nl = load_u64_at((u8*)sh:asg_nl, aid);
        u64 aw = load_u64_at((u8*)sh:asg_w, aid);
        u64 awc = load_u64_at((u8*)sh:asg_wc, aid);
        if (akind == 0) {
            u64 v = expand_assignment(aw);
            vars_set(np, nl, sb_ptr(v), sb_len(v), 0);
        } else if (akind == 1) {
            u64 old = sb_new();
            u64 v = expand_assignment(aw);
            vars_get_wrapped(np, nl);
            if (sh:vg_found == 1) {
                sb_putn(old, sh:vg_ptr, sh:vg_len);
            }
            sb_putn(old, sb_ptr(v), sb_len(v));
            vars_set(np, nl, sb_ptr(old), sb_len(old), 0);
        } else if (akind == 2) {
            u64 vals = ub_new();
            u64 ei = 0;
            while (ei < awc) {
                u64 v = expand_assignment(load_u64_at((u8*)sh:wl_ptr, aw + ei));
                ub_push(vals, dup_bytes(sb_ptr(v), sb_len(v)));
                ub_push(vals, sb_len(v));
                ei = ei + 1;
            }
            vars_set_array(np, nl, vals);
        } else if (akind == 3) {
            u64 vals = ub_new();
            u64 ei = 0;
            vars_array_values(np, nl, vals);
            while (ei < awc) {
                u64 v = expand_assignment(load_u64_at((u8*)sh:wl_ptr, aw + ei));
                ub_push(vals, dup_bytes(sb_ptr(v), sb_len(v)));
                ub_push(vals, sb_len(v));
                ei = ei + 1;
            }
            vars_set_array(np, nl, vals);
        }
        ai = ai + 1;
    }
}

fn exec_setup(u64 root) {
    u64 kind = cmd_kind_of(root);
    if (kind == 2) {
        u64 first = load_u64_at((u8*)sh:c_a, root);
        u64 cnt = load_u64_at((u8*)sh:c_b, root);
        u64 i = 0;
        while (i < cnt) {
            u64 cid = load_u64_at((u8*)sh:lp_cmd, first + i);
            if (cmd_kind_of(cid) == 0) {
                exec_setup_simple(cid);
            }
            i = i + 1;
        }
        return;
    }
    if (kind == 0) {
        exec_setup_simple(root);
    }
}

fn main_expand(u64 argc, u64 argv, u64 envp, u64 input) {
    u8* data = (u8*)sb_ptr(input);
    u64 len = sb_len(input);
    u64 setup_end = len;
    u64 words_start = len;
    u64 i = 0;
    vars_init(argc, argv, envp);
    while (i < len) {
        u64 line_start = i;
        while (i < len && data[i] != 10) { i = i + 1; }
        if (i - line_start == 3 && data[line_start] == 37 && data[line_start + 1] == 37 && data[line_start + 2] == 37) {
            setup_end = line_start;
            words_start = i + 1;
            break;
        }
        i = i + 1;
    }
    if (words_start <= len) {
        u64 save_ptr = sh:in_ptr;
        u64 save_len = sh:in_len;
        u64 save_pos = sh:in_pos;
        u64 root = 0;
        sh:in_ptr = sb_ptr(input);
        sh:in_len = setup_end;
        sh:in_pos = 0;
        sh:tok_len = 0;
        lex_all();
        root = parse_all();
        exec_setup(root);
        sh:in_ptr = save_ptr;
        sh:in_len = save_len;
        sh:in_pos = save_pos;
    }
    if (1) {
        u64 pos = words_start;
        u64 wname = 0;
        wname = wname;
        while (pos < len) {
            u64 ls = pos;
            u64 wid = 0;
            u64 fields = 0;
            u64 fi = 0;
            while (pos < len && data[pos] != 10) { pos = pos + 1; }
            if (pos == len && ls == pos) { break; }
            wid = parse_word_range(sb_ptr(input) + ls, pos - ls, 0);
            fields = expand_word(wid);
            dump_putc(91);
            while (fi < ub_len(fields) / 2) {
                if (fi > 0) { dump_puts(", "); }
                dump_str(ub_at(fields, fi * 2), ub_at(fields, fi * 2 + 1));
                fi = fi + 1;
            }
            dump_putc(93);
            dump_putc(10);
            pos = pos + 1;
        }
    }
}

// ---------- arithmetic evaluation ----------
fn parse_arith_number(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 hash_pos = 18446744073709551615;
    sh:an_ok = 0;
    sh:an_val = 0;
    while (i < len) {
        if (s[i] == 35) {
            hash_pos = i;
            break;
        }
        i = i + 1;
    }
    if (hash_pos != 18446744073709551615) {
        u64 base = 0;
        u64 val = 0;
        u64 j = 0;
        if (strict_u32(ptr, hash_pos) == 0) { return(0); }
        base = parse_usize_dec(ptr, hash_pos);
        if (base < 2 || base > 64) { return(0); }
        j = hash_pos + 1;
        while (j < len) {
            u8 c = s[j];
            u64 digit = 0;
            if (c >= 48 && c <= 57) {
                digit = (u64)(c - 48);
            } else if (c >= 97 && c <= 122) {
                digit = (u64)(c - 87);
            } else if (c >= 65 && c <= 90) {
                digit = (u64)(c - 55);
            } else if (c == 64) {
                digit = 62;
            } else if (c == 95) {
                digit = 63;
            } else {
                return(0);
            }
            if (digit >= base) { return(0); }
            if (val > (9223372036854775807 - digit) / base) { return(0); }
            val = val * base + digit;
            j = j + 1;
        }
        sh:an_ok = 1;
        sh:an_val = (i64)val;
        return(1);
    }
    if (len >= 2 && s[0] == 48 && (s[1] == 120 || s[1] == 88)) {
        return(parse_radix(ptr + 2, len - 2, 16));
    }
    if (len >= 2 && s[0] == 48 && (s[1] == 111 || s[1] == 79)) {
        return(parse_radix(ptr + 2, len - 2, 8));
    }
    if (len >= 2 && s[0] == 48 && (s[1] == 98 || s[1] == 66)) {
        return(parse_radix(ptr + 2, len - 2, 2));
    }
    if (len > 1 && s[0] == 48) {
        return(parse_radix(ptr, len, 8));
    }
    if (strict_i64(ptr, len) == 0) { return(0); }
    sh:an_ok = 1;
    sh:an_val = parse_i64_dec(ptr, len);
    return(1);
}

fn strict_u32(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 v = 0;
    if (len == 0) { return(0); }
    if (s[0] == 43) {
        if (len == 1) { return(0); }
        i = 1;
    }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        v = v * 10 + (u64)(s[i] - 48);
        if (v > 4294967295) { return(0); }
        i = i + 1;
    }
    if (i == 0) { return(0); }
    return(1);
}

fn parse_radix(u64 ptr, u64 len, u64 radix) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    u64 v = 0;
    if (len == 0) { return(0); }
    if (s[0] == 43) {
        if (len == 1) { return(0); }
        i = 1;
    }
    while (i < len) {
        i64 d = hex_val((i64)s[i]);
        if (d < 0 || (u64)d >= radix) { return(0); }
        if (v > (9223372036854775807 - (u64)d) / radix) { return(0); }
        v = v * radix + (u64)d;
        i = i + 1;
    }
    sh:an_ok = 1;
    sh:an_val = (i64)v;
    return(1);
}

// ArithToken kinds in Rust declaration order:
// 0 Num 1 Ident 2 Assign 3 AddAssign 4 SubAssign 5 MulAssign 6 DivAssign
// 7 ModAssign 8 AndAssign 9 OrAssign 10 XorAssign 11 ShlAssign 12 ShrAssign
// 13 Inc 14 Dec 15 Question 16 Colon 17 Comma 18 Or 19 And 20 BitOr
// 21 BitXor 22 BitAnd 23 Eq 24 Ne 25 Lt 26 Gt 27 Le 28 Ge 29 Shl 30 Shr
// 31 Plus 32 Minus 33 Star 34 Power 35 Slash 36 Percent 37 Not 38 BitNot
// 39 LParen 40 RParen 41 LBracket 42 RBracket 43 Eof
fn at_push(u64 kind, i64 val, u64 nptr, u64 nlen) {
    u64 id = sh:at_len;
    sh:at_kind = grow_u64arr(sh:at_kind, sh:at_cap, id + 1);
    sh:at_val = grow_u64arr(sh:at_val, sh:at_cap, id + 1);
    sh:at_np = grow_u64arr(sh:at_np, sh:at_cap, id + 1);
    sh:at_nl = grow_u64arr(sh:at_nl, sh:at_cap, id + 1);
    if (sh:at_cap == 0) { sh:at_cap = 1024; }
    while (sh:at_cap < id + 1) { sh:at_cap = sh:at_cap * 2; }
    store_u64_at((u8*)sh:at_kind, id, kind);
    store_u64_at((u8*)sh:at_val, id, (u64)val);
    store_u64_at((u8*)sh:at_np, id, nptr);
    store_u64_at((u8*)sh:at_nl, id, nlen);
    sh:at_len = id + 1;
}

fn tokenize_arith(u64 ptr, u64 len) -> u64 {
    u8* s = (u8*)ptr;
    u64 i = 0;
    sh:at_len = 0;
    while (i < len) {
        u8 c = s[i];
        if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
            i = i + 1;
            continue;
        }
        if (c >= 48 && c <= 57) {
            u64 start = i;
            while (i < len && (((s[i] >= 48 && s[i] <= 57) || (s[i] >= 65 && s[i] <= 90) || (s[i] >= 97 && s[i] <= 122)) || s[i] == 35)) {
                i = i + 1;
            }
            if (parse_arith_number(ptr + start, i - start) == 0) { return(0); }
            at_push(0, sh:an_val, 0, 0);
            continue;
        }
        if ((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 36) {
            u64 name_sb = sb_new();
            if (c == 36) {
                i = i + 1;
                if (i < len && s[i] == 123) {
                    i = i + 1;
                    while (i < len && s[i] != 125) {
                        sb_putc(name_sb, s[i]);
                        i = i + 1;
                    }
                    if (i < len) { i = i + 1; }
                } else if (i < len) {
                    u8 nc = s[i];
                    if (nc == 63 || nc == 36 || nc == 33 || nc == 35 || nc == 45 || nc == 64 || nc == 42 || (nc >= 48 && nc <= 57)) {
                        sb_putc(name_sb, nc);
                        i = i + 1;
                    } else {
                        while (i < len && ((s[i] >= 48 && s[i] <= 57) || (s[i] >= 65 && s[i] <= 90) || (s[i] >= 97 && s[i] <= 122) || s[i] == 95)) {
                            sb_putc(name_sb, s[i]);
                            i = i + 1;
                        }
                    }
                }
            } else {
                sb_putc(name_sb, c);
                i = i + 1;
                while (i < len && ((s[i] >= 48 && s[i] <= 57) || (s[i] >= 65 && s[i] <= 90) || (s[i] >= 97 && s[i] <= 122) || s[i] == 95)) {
                    sb_putc(name_sb, s[i]);
                    i = i + 1;
                }
            }
            at_push(1, 0, dup_bytes(sb_ptr(name_sb), sb_len(name_sb)), sb_len(name_sb));
            continue;
        }
        i = i + 1;
        if (c == 43) {
            if (i < len && s[i] == 43) {
                i = i + 1;
                at_push(13, 0, 0, 0);
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(3, 0, 0, 0);
            } else {
                at_push(31, 0, 0, 0);
            }
            continue;
        }
        if (c == 45) {
            if (i < len && s[i] == 45) {
                i = i + 1;
                at_push(14, 0, 0, 0);
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(4, 0, 0, 0);
            } else {
                at_push(32, 0, 0, 0);
            }
            continue;
        }
        if (c == 42) {
            if (i < len && s[i] == 42) {
                i = i + 1;
                at_push(34, 0, 0, 0);
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(5, 0, 0, 0);
            } else {
                at_push(33, 0, 0, 0);
            }
            continue;
        }
        if (c == 47) {
            if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(6, 0, 0, 0);
            } else {
                at_push(35, 0, 0, 0);
            }
            continue;
        }
        if (c == 37) {
            if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(7, 0, 0, 0);
            } else {
                at_push(36, 0, 0, 0);
            }
            continue;
        }
        if (c == 38) {
            if (i < len && s[i] == 38) {
                i = i + 1;
                at_push(19, 0, 0, 0);
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(8, 0, 0, 0);
            } else {
                at_push(22, 0, 0, 0);
            }
            continue;
        }
        if (c == 124) {
            if (i < len && s[i] == 124) {
                i = i + 1;
                at_push(18, 0, 0, 0);
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(9, 0, 0, 0);
            } else {
                at_push(20, 0, 0, 0);
            }
            continue;
        }
        if (c == 94) {
            if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(10, 0, 0, 0);
            } else {
                at_push(21, 0, 0, 0);
            }
            continue;
        }
        if (c == 60) {
            if (i < len && s[i] == 60) {
                i = i + 1;
                if (i < len && s[i] == 61) {
                    i = i + 1;
                    at_push(11, 0, 0, 0);
                } else {
                    at_push(29, 0, 0, 0);
                }
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(27, 0, 0, 0);
            } else {
                at_push(25, 0, 0, 0);
            }
            continue;
        }
        if (c == 62) {
            if (i < len && s[i] == 62) {
                i = i + 1;
                if (i < len && s[i] == 61) {
                    i = i + 1;
                    at_push(12, 0, 0, 0);
                } else {
                    at_push(30, 0, 0, 0);
                }
            } else if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(28, 0, 0, 0);
            } else {
                at_push(26, 0, 0, 0);
            }
            continue;
        }
        if (c == 61) {
            if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(23, 0, 0, 0);
            } else {
                at_push(2, 0, 0, 0);
            }
            continue;
        }
        if (c == 33) {
            if (i < len && s[i] == 61) {
                i = i + 1;
                at_push(24, 0, 0, 0);
            } else {
                at_push(37, 0, 0, 0);
            }
            continue;
        }
        if (c == 126) {
            at_push(38, 0, 0, 0);
            continue;
        }
        if (c == 63) {
            at_push(15, 0, 0, 0);
            continue;
        }
        if (c == 58) {
            at_push(16, 0, 0, 0);
            continue;
        }
        if (c == 44) {
            at_push(17, 0, 0, 0);
            continue;
        }
        if (c == 40) {
            at_push(39, 0, 0, 0);
            continue;
        }
        if (c == 41) {
            at_push(40, 0, 0, 0);
            continue;
        }
        if (c == 91) {
            at_push(41, 0, 0, 0);
            continue;
        }
        if (c == 93) {
            at_push(42, 0, 0, 0);
            continue;
        }
        return(0);
    }
    at_push(43, 0, 0, 0);
    return(1);
}

fn ap_peek() -> u64 {
    if (sh:ar_pos >= sh:at_len) { return(43); }
    return(load_u64_at((u8*)sh:at_kind, sh:ar_pos));
}

fn ap_next_kind() -> u64 {
    u64 k = ap_peek();
    sh:ar_pos = sh:ar_pos + 1;
    return(k);
}

fn arith_get_var(u64 nptr, u64 nlen) -> i64 {
    vars_get_wrapped(nptr, nlen);
    if (sh:vg_found == 1 && strict_i64(sh:vg_ptr, sh:vg_len) == 1) {
        return(parse_i64_dec(sh:vg_ptr, sh:vg_len));
    }
    if (sh:vg_found == 1 && sh:vg_len > 0) {
        u64 indirect_ptr = dup_bytes(sh:vg_ptr, sh:vg_len);
        u64 indirect_len = sh:vg_len;
        u64 allname = 1;
        u64 i = 0;
        u8* s = (u8*)indirect_ptr;
        while (i < indirect_len) {
            u8 c = s[i];
            if ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95) {
            } else {
                allname = 0;
            }
            i = i + 1;
        }
        if (allname == 1 && (indirect_len != nlen || memcmp((u8*)indirect_ptr, (u8*)nptr, nlen) != 0)) {
            vars_get_wrapped(indirect_ptr, indirect_len);
            if (sh:vg_found == 1 && strict_i64(sh:vg_ptr, sh:vg_len) == 1) {
                return(parse_i64_dec(sh:vg_ptr, sh:vg_len));
            }
        }
    }
    return(0);
}

fn arith_set_var(u64 nptr, u64 nlen, i64 val) {
    u8 nb[24];
    utoa((u64)val, nb*adr);
    if (val < 0) {
        // utoa of wrapped u64 is wrong for negatives; redo signed
        u64 mag = (u64)(0 - val);
        u8 nb2[24];
        nb2[0] = 45;
        utoa(mag, nb2*adr + 1);
        vars_set(nptr, nlen, nb2*adr, strlen(nb2*adr), 0);
        return;
    }
    vars_set(nptr, nlen, nb*adr, strlen(nb*adr), 0);
}

fn checked_add(i64 a, i64 b) -> u64 {
    if (b > 0 && a > 9223372036854775807 - b) { return(0); }
    if (b < 0 && a < (0 - 9223372036854775807 - 1) - b) { return(0); }
    sh:ae_val = a + b;
    return(1);
}

fn checked_sub(i64 a, i64 b) -> u64 {
    if (b < 0 && a > 9223372036854775807 + b) { return(0); }
    if (b > 0 && a < (0 - 9223372036854775807 - 1) + b) { return(0); }
    sh:ae_val = a - b;
    return(1);
}

fn checked_mul(i64 a, i64 b) -> u64 {
    u64 aa = 0;
    u64 bb = 0;
    u64 res = 0;
    if (a < 0) { aa = (u64)(0 - a); } else { aa = (u64)a; }
    if (b < 0) { bb = (u64)(0 - b); } else { bb = (u64)b; }
    if (aa != 0 && bb > 9223372036854775808 / aa) { return(0); }
    res = aa * bb;
    if (a < 0 && b < 0) {
        if (res > 9223372036854775807) { return(0); }
        sh:ae_val = (i64)res;
        return(1);
    }
    if ((a < 0) != (b < 0)) {
        if (res > 9223372036854775808) { return(0); }
        if (res == 9223372036854775808) {
            sh:ae_val = 0 - 9223372036854775807 - 1;
            return(1);
        }
        sh:ae_val = 0 - (i64)res;
        return(1);
    }
    if (res > 9223372036854775807) { return(0); }
    sh:ae_val = (i64)res;
    return(1);
}

fn checked_pow(i64 base, i64 exp) -> u64 {
    i64 result = 1;
    i64 b = base;
    u64 e = 0;
    if (exp < 0) { return(0); }
    e = (u64)exp;
    while (e != 0) {
        if ((e & 1) == 1) {
            if (checked_mul(result, b) == 0) { return(0); }
            result = sh:ae_val;
        }
        e = e >> 1;
        if (e != 0) {
            if (checked_mul(b, b) == 0) { return(0); }
            b = sh:ae_val;
        }
    }
    sh:ae_val = result;
    return(1);
}


fn av_clear() {
    sh:av_has = 0;
    sh:av_ptr = 0;
    sh:av_len = 0;
}

fn parse_comma() -> u64 {
    i64 val = parse_assign();
    while (ap_peek() == 17) {
        ap_next_kind();
        if (sh:ae_ok == 0) { return(0); }
        val = parse_assign();
        if (sh:ae_ok == 0) { return(0); }
    }
    sh:ae_ok = 1;
    sh:ae_val = val;
    return((u64)sh:ae_val);
}

fn parse_assign() -> u64 {
    i64 left = parse_ternary();
    u64 var_has = 0;
    u64 var_ptr = 0;
    u64 var_len = 0;
    u64 op = 0;
    i64 right = 0;
    if (sh:ae_ok == 0) { return(0); }
    var_has = sh:av_has;
    var_ptr = sh:av_ptr;
    var_len = sh:av_len;
    op = ap_peek();
    if (var_has == 1 && op >= 2 && op <= 12) {
        ap_next_kind();
        right = parse_assign();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 2) {
            arith_set_var(var_ptr, var_len, right);
            sh:ae_val = right;
        } else if (op == 3) {
            if (checked_add(left, right) == 0) { sh:ae_ok = 0; return(0); }
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 4) {
            if (checked_sub(left, right) == 0) { sh:ae_ok = 0; return(0); }
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 5) {
            if (checked_mul(left, right) == 0) { sh:ae_ok = 0; return(0); }
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 6) {
            if (right == 0) { sh:ae_ok = 0; return(0); }
            if (left == (0 - 9223372036854775807 - 1) && right == 0 - 1) { sh:ae_ok = 0; return(0); }
            sh:ae_val = left / right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 7) {
            if (right == 0) { sh:ae_ok = 0; return(0); }
            if (left == (0 - 9223372036854775807 - 1) && right == 0 - 1) { sh:ae_ok = 0; return(0); }
            sh:ae_val = left % right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 8) {
            sh:ae_val = left & right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 9) {
            sh:ae_val = left | right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 10) {
            sh:ae_val = left ^ right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 11) {
            sh:ae_val = left << right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        } else if (op == 12) {
            sh:ae_val = left >> right;
            arith_set_var(var_ptr, var_len, sh:ae_val);
        }
        av_clear();
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    sh:av_has = var_has;
    sh:av_ptr = var_ptr;
    sh:av_len = var_len;
    return((u64)sh:ae_val);
}

fn parse_ternary() -> u64 {
    i64 cond = parse_logical_or();
    if (sh:ae_ok == 0) { return(0); }
    if (ap_peek() == 15) {
        i64 then_val = 0;
        i64 else_val = 0;
        ap_next_kind();
        then_val = parse_assign();
        if (sh:ae_ok == 0) { return(0); }
        if (ap_peek() != 16) { sh:ae_ok = 0; return(0); }
        ap_next_kind();
        else_val = parse_assign();
        if (sh:ae_ok == 0) { return(0); }
        if (cond != 0) {
            sh:ae_val = then_val;
        } else {
            sh:ae_val = else_val;
        }
        av_clear();
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    sh:ae_ok = 1;
    sh:ae_val = cond;
    return((u64)sh:ae_val);
}

fn parse_logical_or() -> u64 {
    i64 left = parse_logical_and();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 18) {
        i64 right = 0;
        ap_next_kind();
        right = parse_logical_and();
        if (sh:ae_ok == 0) { return(0); }
        if (left != 0 || right != 0) { left = 1; } else { left = 0; }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_logical_and() -> u64 {
    i64 left = parse_bit_or();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 19) {
        i64 right = 0;
        ap_next_kind();
        right = parse_bit_or();
        if (sh:ae_ok == 0) { return(0); }
        if (left != 0 && right != 0) { left = 1; } else { left = 0; }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_bit_or() -> u64 {
    i64 left = parse_bit_xor();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 20) {
        i64 right = 0;
        ap_next_kind();
        right = parse_bit_xor();
        if (sh:ae_ok == 0) { return(0); }
        left = left | right;
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_bit_xor() -> u64 {
    i64 left = parse_bit_and();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 21) {
        i64 right = 0;
        ap_next_kind();
        right = parse_bit_and();
        if (sh:ae_ok == 0) { return(0); }
        left = left ^ right;
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_bit_and() -> u64 {
    i64 left = parse_equality();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 22) {
        i64 right = 0;
        ap_next_kind();
        right = parse_equality();
        if (sh:ae_ok == 0) { return(0); }
        left = left & right;
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_equality() -> u64 {
    i64 left = parse_relational();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 23 || ap_peek() == 24) {
        u64 op = ap_peek();
        i64 right = 0;
        ap_next_kind();
        right = parse_relational();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 23) {
            if (left == right) { left = 1; } else { left = 0; }
        } else if (left != right) {
            left = 1;
        } else {
            left = 0;
        }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_relational() -> u64 {
    i64 left = parse_shift();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() >= 25 && ap_peek() <= 28) {
        u64 op = ap_peek();
        i64 right = 0;
        ap_next_kind();
        right = parse_shift();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 25) {
            if (left < right) { left = 1; } else { left = 0; }
        } else if (op == 26) {
            if (left > right) { left = 1; } else { left = 0; }
        } else if (op == 27) {
            if (left <= right) { left = 1; } else { left = 0; }
        } else if (left >= right) {
            left = 1;
        } else {
            left = 0;
        }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_shift() -> u64 {
    i64 left = parse_additive();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 29 || ap_peek() == 30) {
        u64 op = ap_peek();
        i64 right = 0;
        ap_next_kind();
        right = parse_additive();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 29) {
            left = left << right;
        } else {
            left = left >> right;
        }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_additive() -> u64 {
    i64 left = parse_multiplicative();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 31 || ap_peek() == 32) {
        u64 op = ap_peek();
        i64 right = 0;
        ap_next_kind();
        right = parse_multiplicative();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 31) {
            if (checked_add(left, right) == 0) { sh:ae_ok = 0; return(0); }
            left = sh:ae_val;
        } else {
            if (checked_sub(left, right) == 0) { sh:ae_ok = 0; return(0); }
            left = sh:ae_val;
        }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_power() -> u64 {
    i64 base = parse_unary();
    if (sh:ae_ok == 0) { return(0); }
    if (ap_peek() == 34) {
        i64 exp = 0;
        ap_next_kind();
        exp = parse_power();
        if (sh:ae_ok == 0) { return(0); }
        if (checked_pow(base, exp) == 0) { sh:ae_ok = 0; return(0); }
        av_clear();
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    sh:ae_ok = 1;
    sh:ae_val = base;
    return((u64)sh:ae_val);
}

fn parse_multiplicative() -> u64 {
    i64 left = parse_power();
    if (sh:ae_ok == 0) { return(0); }
    while (ap_peek() == 33 || ap_peek() == 35 || ap_peek() == 36) {
        u64 op = ap_peek();
        i64 right = 0;
        ap_next_kind();
        right = parse_power();
        if (sh:ae_ok == 0) { return(0); }
        if (op == 33) {
            if (checked_mul(left, right) == 0) { sh:ae_ok = 0; return(0); }
            left = sh:ae_val;
        } else if (op == 35) {
            if (right == 0) { sh:ae_ok = 0; return(0); }
            if (left == (0 - 9223372036854775807 - 1) && right == 0 - 1) { sh:ae_ok = 0; return(0); }
            left = left / right;
        } else {
            if (right == 0) { sh:ae_ok = 0; return(0); }
            if (left == (0 - 9223372036854775807 - 1) && right == 0 - 1) { sh:ae_ok = 0; return(0); }
            left = left % right;
        }
        av_clear();
    }
    sh:ae_ok = 1;
    sh:ae_val = left;
    return((u64)sh:ae_val);
}

fn parse_unary() -> u64 {
    u64 k = ap_peek();
    if (k == 31) {
        u64 v = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        av_clear();
        sh:ae_ok = 1;
        sh:ae_val = v;
        return((u64)sh:ae_val);
    }
    if (k == 32) {
        u64 v = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        av_clear();
        sh:ae_val = 0 - v;
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    if (k == 37) {
        u64 v = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        av_clear();
        if (v == 0) { sh:ae_val = 1; } else { sh:ae_val = 0; }
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    if (k == 38) {
        u64 v = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        av_clear();
        sh:ae_val = ~v;
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    if (k == 13) {
        u64 v = 0;
        u64 var_ptr = 0;
        u64 var_len = 0;
        u64 has_var = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        has_var = sh:av_has;
        var_ptr = sh:av_ptr;
        var_len = sh:av_len;
        if (has_var == 1) {
            arith_set_var(var_ptr, var_len, v + 1);
            av_clear();
            sh:ae_val = v + 1;
            sh:ae_ok = 1;
            return((u64)sh:ae_val);
        }
        sh:ae_ok = 0;
        return(0);
    }
    if (k == 14) {
        u64 v = 0;
        u64 var_ptr = 0;
        u64 var_len = 0;
        u64 has_var = 0;
        ap_next_kind();
        v = parse_unary();
        if (sh:ae_ok == 0) { return(0); }
        has_var = sh:av_has;
        var_ptr = sh:av_ptr;
        var_len = sh:av_len;
        if (has_var == 1) {
            arith_set_var(var_ptr, var_len, v - 1);
            av_clear();
            sh:ae_val = v - 1;
            sh:ae_ok = 1;
            return((u64)sh:ae_val);
        }
        sh:ae_ok = 0;
        return(0);
    }
    return(parse_postfix());
}

fn parse_postfix() -> u64 {
    u64 v = parse_primary();
    u64 var_ptr = 0;
    u64 var_len = 0;
    u64 has_var = 0;
    if (sh:ae_ok == 0) { return(0); }
    has_var = sh:av_has;
    var_ptr = sh:av_ptr;
    var_len = sh:av_len;
    if (ap_peek() == 13) {
        if (has_var == 1) {
            ap_next_kind();
            arith_set_var(var_ptr, var_len, v + 1);
            av_clear();
            sh:ae_val = v;
            sh:ae_ok = 1;
            return((u64)sh:ae_val);
        }
        sh:ae_ok = 0;
        return(0);
    }
    if (ap_peek() == 14) {
        if (has_var == 1) {
            ap_next_kind();
            arith_set_var(var_ptr, var_len, v - 1);
            av_clear();
            sh:ae_val = v;
            sh:ae_ok = 1;
            return((u64)sh:ae_val);
        }
        sh:ae_ok = 0;
        return(0);
    }
    sh:ae_ok = 1;
    sh:ae_val = v;
    sh:av_has = has_var;
    sh:av_ptr = var_ptr;
    sh:av_len = var_len;
    return((u64)sh:ae_val);
}

fn dec_append(u64 sb, i64 v) {
    u8 nb[24];
    if (v < 0) {
        sb_putc(sb, 45);
        utoa((u64)(0 - v), nb*adr);
        sb_puts(sb, nb*adr);
        return;
    }
    utoa((u64)v, nb*adr);
    sb_puts(sb, nb*adr);
}

fn parse_primary() -> u64 {
    u64 k = ap_peek();
    if (k == 0) {
        i64 v = (i64)load_u64_at((u8*)sh:at_val, sh:ar_pos);
        ap_next_kind();
        av_clear();
        sh:ae_val = v;
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    if (k == 1) {
        u64 nptr = load_u64_at((u8*)sh:at_np, sh:ar_pos);
        u64 nlen = load_u64_at((u8*)sh:at_nl, sh:ar_pos);
        ap_next_kind();
        if (ap_peek() == 41) {
            u64 idx = 0;
            u64 lv = sb_new();
            ap_next_kind();
            idx = parse_comma();
            if (sh:ae_ok == 0) { return(0); }
            if (ap_peek() != 42) { sh:ae_ok = 0; return(0); }
            ap_next_kind();
            sb_putn(lv, nptr, nlen);
            sb_putc(lv, 91);
            dec_append(lv, (i64)idx);
            sb_putc(lv, 93);
            sh:ae_val = arith_get_var(sb_ptr(lv), sb_len(lv));
            sh:av_has = 1;
            sh:av_ptr = dup_bytes(sb_ptr(lv), sb_len(lv));
            sh:av_len = sb_len(lv);
            sh:ae_ok = 1;
            return((u64)sh:ae_val);
        }
        sh:ae_val = arith_get_var(nptr, nlen);
        sh:av_has = 1;
        sh:av_ptr = dup_bytes(nptr, nlen);
        sh:av_len = nlen;
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    if (k == 39) {
        u64 v = 0;
        ap_next_kind();
        v = parse_comma();
        if (sh:ae_ok == 0) { return(0); }
        if (ap_peek() != 40) { sh:ae_ok = 0; return(0); }
        ap_next_kind();
        av_clear();
        sh:ae_val = v;
        sh:ae_ok = 1;
        return((u64)sh:ae_val);
    }
    sh:ae_ok = 0;
    return(0);
}

fn eval_arith_full(u64 ptr, u64 len) -> u64 {
    if (tokenize_arith(ptr, len) == 0) {
        sh:ae_ok = 0;
        return(0);
    }
    sh:ar_pos = 0;
    av_clear();
    sh:ae_ok = 1;
    parse_comma();
    if (sh:ae_ok == 0) { return(0); }
    return(1);
}

fn eval_arith_sb(u64 out, u64 ptr, u64 len) {
    u8 nb[24];
    eval_arith_full(ptr, len);
    if (sh:ae_ok == 1) {
        i64 v = sh:ae_val;
        if (v < 0) {
            u64 mag = (u64)(0 - v);
            sb_putc(out, 45);
            utoa(mag, nb*adr);
            sb_puts(out, nb*adr);
            return;
        }
        utoa((u64)v, nb*adr);
        sb_puts(out, nb*adr);
        return;
    }
    sb_putc(out, 48);
}

// ---------- exec core: helpers, redirects, assignments, [[ ]] ----------
fn ex_pack(u64 kind, i64 val) -> u64 {
    return(((kind & 15) << 56) | ((u64)val & 4294967295));
}

fn ex_kind(u64 r) -> u64 {
    return((r >> 56) & 15);
}

fn ex_valr(u64 r) -> i64 {
    i64 v = (i64)(r & 4294967295);
    if (v >= 2147483648) { v = v - 4294967296; }
    return(v);
}

fn fd_isatty(u64 fd) -> u64 {
    u8 buf[64];
    u64 r = sys_ioctl(fd, 21505, buf*adr);
    if (syscall_error(r) == 1) { return(0); }
    return(1);
}

fn is_interactive() -> u64 {
    return(fd_isatty(0));
}

fn shell_exit(i64 code) {
    out_flush();
    sys_exit_group((u64)code);
}

fn os_err_sb(u64 sb, u64 err) {
    u8 nb[24];
    sb_puts(sb, strerror(err));
    sb_puts(sb, " (os error ");
    utoa(err, nb*adr);
    sb_puts(sb, nb*adr);
    sb_putc(sb, 41);
}

fn eprint_oserr2(u64 err) {
    u64 sb = sb_new();
    os_err_sb(sb, err);
    write_all(2, sb_ptr(sb), sb_len(sb));
}

fn expand_word_join(u64 wid) -> u64 {
    u64 fields = expand_word(wid);
    u64 sb = sb_new();
    u64 i = 0;
    while (i < ub_len(fields) / 2) {
        if (i > 0) { sb_putc(sb, 32); }
        sb_putn(sb, ub_at(fields, i * 2), ub_at(fields, i * 2 + 1));
        i = i + 1;
    }
    return(sb);
}

fn open_path_flags(u64 pptr, u64 plen, u64 flags, u64 mode) -> i64 {
    u64 zp = dup_bytes(pptr, plen);
    u64 r = sys_open((u8*)zp, flags, mode);
    if (syscall_error(r) == 1) {
        sh:oe_errno = 0 - r;
        return(-1);
    }
    return((i64)r);
}

fn dup_fd_to(u64 raw, u64 target) -> u64 {
    u64 r = 0;
    u64 sb = 0;
    if (raw == target) { return(1); }
    r = sys_dup2(raw, target);
    if (syscall_error(r) == 1) {
        sb = sb_new();
        sb_puts(sb, "sfsh: dup2: ");
        os_err_sb(sb, 0 - r);
        sb_putc(sb, 10);
        write_all(2, sb_ptr(sb), sb_len(sb));
        sys_close(raw);
        return(0);
    }
    sys_close(raw);
    return(1);
}

fn save_fds_list(u64 first, u64 cnt) -> u64 {
    u64 saved = ub_new();
    u64 i = 0;
    while (i < cnt) {
        u64 rid = first + i;
        u64 kind = load_u64_at((u8*)sh:r_kind, rid);
        u64 fdhas = load_u64_at((u8*)sh:r_fdhas, rid);
        u64 fdv = load_u64_at((u8*)sh:r_fd, rid);
        u64 ntg = 0;
        u64 tg0 = 0;
        u64 tg1 = 0;
        if (kind == 9) {
            ntg = 1;
            tg0 = 0;
        } else if (kind == 7 || kind == 8) {
            ntg = 2;
            tg0 = 1;
            tg1 = 2;
        } else if (kind == 1 || kind == 5 || kind == 3 || kind == 6) {
            ntg = 1;
            if (fdhas == 1) { tg0 = fdv; } else { tg0 = 0; }
        } else {
            ntg = 1;
            if (fdhas == 1) { tg0 = fdv; } else { tg0 = 1; }
        }
        if (1) {
            u64 ti = 0;
            while (ti < ntg) {
                u64 tgt = 0;
                u64 seen = 0;
                u64 si = 0;
                u64 duped = 0;
                if (ti == 0) { tgt = tg0; } else { tgt = tg1; }
                while (si < ub_len(saved) / 2) {
                    if (ub_at(saved, si * 2) == tgt) { seen = 1; }
                    si = si + 1;
                }
                if (seen == 0) {
                    duped = sys_dup(tgt);
                    if (syscall_error(duped) == 0) {
                        u64 moved = sys_fcntl(duped, 1030, 64);
                        if (syscall_error(moved) == 0) {
                            sys_close(duped);
                            duped = moved;
                        }
                        ub_push(saved, tgt);
                        ub_push(saved, duped);
                    }
                }
                ti = ti + 1;
            }
        }
        i = i + 1;
    }
    return(saved);
}

fn restore_fds_list(u64 saved) {
    u64 i = 0;
    while (i < ub_len(saved) / 2) {
        sys_dup2(ub_at(saved, i * 2 + 1), ub_at(saved, i * 2));
        sys_close(ub_at(saved, i * 2 + 1));
        i = i + 1;
    }
}

fn memfd_from_bytes(u64 pptr, u64 plen, u64 tag) -> i64 {
    u64 name = sb_new();
    u64 fd = 0;
    u64 done = 0;
    u64 sb = 0;
    sb_puts(name, tag);
    fd = syscall2(319, sb_ptr(name), 0);
    if (syscall_error(fd) == 1) {
        sb = sb_new();
        sb_puts(sb, "sfsh: memfd_create: ");
        os_err_sb(sb, 0 - fd);
        sb_putc(sb, 10);
        write_all(2, sb_ptr(sb), sb_len(sb));
        return(-1);
    }
    while (done < plen) {
        u64 w = sys_write(fd, (u8*)(pptr + done), plen - done);
        if (syscall_error(w) == 1) {
            sys_close(fd);
            return(-1);
        }
        done = done + w;
    }
    sys_lseek(fd, 0, 0);
    return((i64)fd);
}

fn redir_open_fail(u64 pptr, u64 plen) -> u64 {
    u64 sb = sb_new();
    sb_puts(sb, "sfsh: ");
    sb_putn(sb, pptr, plen);
    sb_puts(sb, ": ");
    os_err_sb(sb, sh:oe_errno);
    sb_putc(sb, 10);
    write_all(2, sb_ptr(sb), sb_len(sb));
    return(0);
}

fn apply_redirects(u64 first, u64 cnt) -> u64 {
    u64 i = 0;
    out_flush();
    while (i < cnt) {
        u64 rid = first + i;
        u64 kind = load_u64_at((u8*)sh:r_kind, rid);
        u64 fdhas = load_u64_at((u8*)sh:r_fdhas, rid);
        u64 fdv = load_u64_at((u8*)sh:r_fd, rid);
        u64 word = load_u64_at((u8*)sh:r_word, rid);
        u64 quoted = load_u64_at((u8*)sh:r_quoted, rid);
        u64 body = load_u64_at((u8*)sh:r_body, rid);
        u64 bodylen = load_u64_at((u8*)sh:r_bodylen, rid);
        u64 target = 0;
        i64 fd = -1;
        if (kind == 0) {
            u64 path = expand_word_join(word);
            if (fdhas == 1) { target = fdv; } else { target = 1; }
            if (sh:opt_C == 1) {
                fd = open_path_flags(sb_ptr(path), sb_len(path), (1 | 64 | 128), 438);
            } else if (sb_len(path) >= 8 && memcmp((u8*)sb_ptr(path), (u8*)"/dev/fd/", 8) == 0) {
                fd = open_path_flags(sb_ptr(path), sb_len(path), 1, 0);
            } else {
                fd = open_path_flags(sb_ptr(path), sb_len(path), (1 | 64 | 512), 438);
            }
            if (fd < 0) { return(redir_open_fail(sb_ptr(path), sb_len(path))); }
            if (dup_fd_to((u64)fd, target) == 0) { return(0); }
        } else if (kind == 2) {
            u64 path = expand_word_join(word);
            if (fdhas == 1) { target = fdv; } else { target = 1; }
            fd = open_path_flags(sb_ptr(path), sb_len(path), (1 | 64 | 1024), 438);
            if (fd < 0) { return(redir_open_fail(sb_ptr(path), sb_len(path))); }
            if (dup_fd_to((u64)fd, target) == 0) { return(0); }
        } else if (kind == 1) {
            u64 path = expand_word_join(word);
            if (fdhas == 1) { target = fdv; } else { target = 0; }
            fd = open_path_flags(sb_ptr(path), sb_len(path), 0, 0);
            if (fd < 0) { return(redir_open_fail(sb_ptr(path), sb_len(path))); }
            if (dup_fd_to((u64)fd, target) == 0) { return(0); }
        } else if (kind == 6) {
            u64 path = expand_word_join(word);
            if (fdhas == 1) { target = fdv; } else { target = 0; }
            fd = open_path_flags(sb_ptr(path), sb_len(path), (2 | 64), 438);
            if (fd < 0) { return(redir_open_fail(sb_ptr(path), sb_len(path))); }
            if (dup_fd_to((u64)fd, target) == 0) { return(0); }
        } else if (kind == 3) {
            u64 content = sb_new();
            u64 pos = 0;
            u64 bp = body;
            if (fdhas == 1) { target = fdv; } else { target = 0; }
            if (body == 0) {
                i = i + 1;
                continue;
            }
            while (pos < bodylen) {
                u64 ls = pos;
                u64 ll = 0;
                while (pos < bodylen && byte_at(bp, pos) != 10) { pos = pos + 1; }
                ll = pos - ls;
                if (pos < bodylen) { pos = pos + 1; }
                if (quoted == 1) {
                    sb_putn(content, bp + ls, ll);
                } else {
                    u64 wid = parse_word_range(bp + ls, ll, 0);
                    u64 v = expand_assignment(wid);
                    sb_putn(content, sb_ptr(v), sb_len(v));
                }
                sb_putc(content, 10);
            }
            fd = memfd_from_bytes(sb_ptr(content), sb_len(content), "sfsh_heredoc");
            if (fd < 0) { return(0); }
            if (dup_fd_to((u64)fd, target) == 0) { return(0); }
        } else if (kind == 9) {
            u64 content = expand_word_join(word);
            fd = -1;
            sb_putc(content, 10);
            fd = memfd_from_bytes(sb_ptr(content), sb_len(content), "sfsh_herestring");
            if (fd < 0) { return(0); }
            if (dup_fd_to((u64)fd, 0) == 0) { return(0); }
        } else if (kind == 4 || kind == 5) {
            u64 s = expand_word_join(word);
            if (kind == 5) {
                if (fdhas == 1) { target = fdv; } else { target = 0; }
            } else {
                if (fdhas == 1) { target = fdv; } else { target = 1; }
            }
            if (sb_len(s) == 1 && byte_at(sb_ptr(s), 0) == 45) {
                sys_close(target);
            } else if (strict_i64(sb_ptr(s), sb_len(s)) == 1) {
                i64 n = parse_i64_dec(sb_ptr(s), sb_len(s));
                if (n >= 0 && (u64)n != target) {
                    u64 r = sys_dup2((u64)n, target);
                    if (syscall_error(r) == 1) {
                        u64 sb = sb_new();
                        sb_puts(sb, "sfsh: dup2: ");
                        os_err_sb(sb, 0 - r);
                        sb_putc(sb, 10);
                        write_all(2, sb_ptr(sb), sb_len(sb));
                        return(0);
                    }
                }
            }
        } else if (kind == 7 || kind == 8) {
            u64 path = expand_word_join(word);
            u64 r1 = 0;
            u64 r2 = 0;
            if (kind == 7) {
                if (sb_len(path) >= 8 && memcmp((u8*)sb_ptr(path), (u8*)"/dev/fd/", 8) == 0) {
                    fd = open_path_flags(sb_ptr(path), sb_len(path), 1, 0);
                } else {
                    fd = open_path_flags(sb_ptr(path), sb_len(path), (1 | 64 | 512), 438);
                }
            } else {
                fd = open_path_flags(sb_ptr(path), sb_len(path), (1 | 64 | 1024), 438);
            }
            if (fd < 0) { return(redir_open_fail(sb_ptr(path), sb_len(path))); }
            r1 = sys_dup2((u64)fd, 1);
            r2 = sys_dup2((u64)fd, 2);
            sys_close((u64)fd);
            if (syscall_error(r1) == 1 || syscall_error(r2) == 1) {
                u64 sb = sb_new();
                sb_puts(sb, "sfsh: dup2: ");
                os_err_sb(sb, 0 - r1);
                sb_putc(sb, 10);
                write_all(2, sb_ptr(sb), sb_len(sb));
                return(0);
            }
        }
        i = i + 1;
    }
    return(1);
}

fn apply_var_attrs_sb(u64 nptr, u64 nlen, u64 vptr, u64 vlen) -> u64 {
    u64 curp = dup_bytes(vptr, vlen);
    u64 curl = vlen;
    if (vars_has_attr(nptr, nlen, 105) == 1) {
        u64 outb = sb_new();
        eval_arith_sb(outb, curp, curl);
        curp = dup_bytes(sb_ptr(outb), sb_len(outb));
        curl = sb_len(outb);
    }
    if (vars_has_attr(nptr, nlen, 117) == 1) {
        u64 outb = sb_new();
        u64 k = 0;
        while (k < curl) {
            u8 c = byte_at(curp, k);
            if (c >= 97 && c <= 122) { c = c - 32; }
            sb_putc(outb, c);
            k = k + 1;
        }
        curp = dup_bytes(sb_ptr(outb), sb_len(outb));
        curl = sb_len(outb);
    }
    if (vars_has_attr(nptr, nlen, 108) == 1) {
        u64 outb = sb_new();
        u64 k = 0;
        while (k < curl) {
            u8 c = byte_at(curp, k);
            if (c >= 65 && c <= 90) { c = c + 32; }
            sb_putc(outb, c);
            k = k + 1;
        }
        curp = dup_bytes(sb_ptr(outb), sb_len(outb));
        curl = sb_len(outb);
    }
    if (vars_has_attr(nptr, nlen, 99) == 1) {
        u64 outb = sb_new();
        capitalize_value(curp, curl, outb);
        curp = dup_bytes(sb_ptr(outb), sb_len(outb));
        curl = sb_len(outb);
    }
    sh:aa_vptr = curp;
    sh:aa_vlen = curl;
    return(curp);
}

fn expand_array_assignment_ub(u64 words_first, u64 words_cnt, u64 vals_ub, u64 indexed_ub) {
    u64 i = 0;
    while (i < words_cnt) {
        u64 wid = load_u64_at((u8*)sh:wl_ptr, words_first + i);
        u64 v = expand_assignment(wid);
        u64 vp = sb_ptr(v);
        u64 vl = sb_len(v);
        u64 handled = 0;
        if (vl > 0 && byte_at(vp, 0) == 91) {
            u64 k = 1;
            while (k + 1 < vl) {
                if (byte_at(vp, k) == 93 && byte_at(vp, k + 1) == 61) {
                    ub_push(indexed_ub, dup_bytes(vp + 1, k - 1));
                    ub_push(indexed_ub, k - 1);
                    ub_push(indexed_ub, dup_bytes(vp + k + 2, vl - k - 2));
                    ub_push(indexed_ub, vl - k - 2);
                    handled = 1;
                    break;
                }
                k = k + 1;
            }
        }
        if (handled == 0) {
            ub_push(vals_ub, dup_bytes(vp, vl));
            ub_push(vals_ub, vl);
        }
        i = i + 1;
    }
}

fn apply_assignment_to_ub(u64 aid, u64 pairs_ub) {
    u64 akind = load_u64_at((u8*)sh:asg_kind, aid);
    u64 np = load_u64_at((u8*)sh:asg_np, aid);
    u64 nl = load_u64_at((u8*)sh:asg_nl, aid);
    u64 aw = load_u64_at((u8*)sh:asg_w, aid);
    u64 awc = load_u64_at((u8*)sh:asg_wc, aid);
    u64 vals = ub_new();
    u64 indexed = ub_new();
    u64 ii = 0;
    if (akind == 0) {
        u64 v = expand_assignment(aw);
        apply_var_attrs_sb(np, nl, sb_ptr(v), sb_len(v));
        ub_push(pairs_ub, dup_bytes(np, nl));
        ub_push(pairs_ub, nl);
        ub_push(pairs_ub, dup_bytes(sh:aa_vptr, sh:aa_vlen));
        ub_push(pairs_ub, sh:aa_vlen);
        return;
    }
    if (akind == 1) {
        u64 extra = expand_assignment(aw);
        u64 combo = sb_new();
        vars_get_wrapped(np, nl);
        if (sh:vg_found == 1) { sb_putn(combo, sh:vg_ptr, sh:vg_len); }
        sb_putn(combo, sb_ptr(extra), sb_len(extra));
        apply_var_attrs_sb(np, nl, sb_ptr(combo), sb_len(combo));
        ub_push(pairs_ub, dup_bytes(np, nl));
        ub_push(pairs_ub, nl);
        ub_push(pairs_ub, dup_bytes(sh:aa_vptr, sh:aa_vlen));
        ub_push(pairs_ub, sh:aa_vlen);
        return;
    }
    if (akind == 2) {
        expand_array_assignment_ub(aw, awc, vals, indexed);
        vars_set_array(np, nl, vals);
    } else {
        u64 plain = ub_new();
        u64 k = 0;
        vars_array_values(np, nl, vals);
        expand_array_assignment_ub(aw, awc, plain, indexed);
        while (k < ub_len(plain) / 2) {
            ub_push(vals, ub_at(plain, k * 2));
            ub_push(vals, ub_at(plain, k * 2 + 1));
            k = k + 1;
        }
        vars_set_array(np, nl, vals);
    }
    while (ii < ub_len(indexed) / 4) {
        u64 nm = sb_new();
        sb_putn(nm, np, nl);
        sb_putc(nm, 91);
        sb_putn(nm, ub_at(indexed, ii * 4), ub_at(indexed, ii * 4 + 1));
        sb_putc(nm, 93);
        vars_set(sb_ptr(nm), sb_len(nm), ub_at(indexed, ii * 4 + 2), ub_at(indexed, ii * 4 + 3), 0);
        ii = ii + 1;
    }
    sh:aa_vptr = 0;
    sh:aa_vlen = 0;
}

fn stat_buf(u64 pptr, u64 plen, u64 follow) -> u64 {
    u8* buf = malloc(160);
    u64 zp = dup_bytes(pptr, plen);
    u64 r = 0;
    if (buf == null) { return(0); }
    memset(buf, 0, 160);
    if (follow == 1) {
        r = sys_stat((u8*)zp, buf);
    } else {
        r = sys_lstat((u8*)zp, buf);
    }
    if (syscall_error(r) == 1) {
        sh:st_found = 0;
        return((u64)buf);
    }
    sh:st_found = 1;
    return((u64)buf);
}

fn stat_mode(u64 buf) -> u64 {
    return(load_u64_at((u8*)buf, 3) & 4294967295);
}

fn stat_u32_at(u64 buf, u64 off) -> u64 {
    return((u64)byte_at(buf, off) | (((u64)byte_at(buf, off + 1)) << 8) | (((u64)byte_at(buf, off + 2)) << 16) | (((u64)byte_at(buf, off + 3)) << 24));
}

fn stat_u64_at(u64 buf, u64 off) -> u64 {
    return(load_u64_at((u8*)buf, off / 8));
}

fn eval_cond_unary(u64 opptr, u64 oplen, u64 vptr, u64 vlen) -> u64 {
    u64 mode = 0;
    u64 buf = 0;
    u64 ftype = 0;
    if (str_eq_lit(opptr, oplen, "-z") == 1) { return(vlen == 0); }
    if (str_eq_lit(opptr, oplen, "-n") == 1) { return(vlen != 0); }
    if (str_eq_lit(opptr, oplen, "-e") == 1) {
        u64 zp = dup_bytes(vptr, vlen);
        return(sys_access((u8*)zp, 0) == 0);
    }
    if (str_eq_lit(opptr, oplen, "-t") == 1) {
        if (strict_i64(vptr, vlen) == 0) { return(0); }
        return(fd_isatty((u64)parse_i64_dec(vptr, vlen)));
    }
    buf = stat_buf(vptr, vlen, 1);
    if (sh:st_found == 0 && (str_eq_lit(opptr, oplen, "-h") == 1 || str_eq_lit(opptr, oplen, "-L") == 1)) {
        buf = stat_buf(vptr, vlen, 0);
    }
    if (str_eq_lit(opptr, oplen, "-h") == 1 || str_eq_lit(opptr, oplen, "-L") == 1) {
        if (sh:st_found == 0) { return(0); }
        return((stat_mode(buf) & 61440) == 40960);
    }
    if (sh:st_found == 0) { return(0); }
    mode = stat_mode(buf);
    ftype = mode & 61440;
    if (str_eq_lit(opptr, oplen, "-f") == 1) { return(ftype == 32768); }
    if (str_eq_lit(opptr, oplen, "-d") == 1) { return(ftype == 16384); }
    if (str_eq_lit(opptr, oplen, "-s") == 1) { return(stat_u64_at(buf, 48) > 0); }
    if (str_eq_lit(opptr, oplen, "-r") == 1) { return((mode & 292) != 0); }
    if (str_eq_lit(opptr, oplen, "-w") == 1) { return((mode & 146) != 0); }
    if (str_eq_lit(opptr, oplen, "-x") == 1) { return((mode & 73) != 0); }
    if (str_eq_lit(opptr, oplen, "-b") == 1) { return(ftype == 24576); }
    if (str_eq_lit(opptr, oplen, "-c") == 1) { return(ftype == 8192); }
    if (str_eq_lit(opptr, oplen, "-p") == 1) { return(ftype == 4096); }
    if (str_eq_lit(opptr, oplen, "-S") == 1) { return(ftype == 49152); }
    if (str_eq_lit(opptr, oplen, "-u") == 1) { return((mode & 2048) != 0); }
    if (str_eq_lit(opptr, oplen, "-g") == 1) { return((mode & 1024) != 0); }
    if (str_eq_lit(opptr, oplen, "-k") == 1) { return((mode & 512) != 0); }
    if (str_eq_lit(opptr, oplen, "-G") == 1) { return(stat_u32_at(buf, 32) == sys_getegid()); }
    if (str_eq_lit(opptr, oplen, "-O") == 1) { return(stat_u32_at(buf, 28) == sys_geteuid()); }
    if (str_eq_lit(opptr, oplen, "-N") == 1) { return(stat_u64_at(buf, 64) > stat_u64_at(buf, 56)); }
    return(0);
}

fn cond_word_is_quoted(u64 wid) -> u64 {
    u64 first = load_u64_at((u8*)sh:w_first, wid);
    u64 cnt = load_u64_at((u8*)sh:w_np, wid);
    u64 i = 0;
    while (i < cnt) {
        u64 kind = load_u64_at((u8*)sh:p_kind, load_u64_at((u8*)sh:topl_ptr, first + i));
        if (kind == 1 || kind == 2) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn set_option_char_of(u64 nptr, u64 nlen) -> u64 {
    u64 c = 0;
    if (str_eq_lit(nptr, nlen, "allexport") == 1) { c = 97; }
    else if (str_eq_lit(nptr, nlen, "braceexpand") == 1) { c = 66; }
    else if (str_eq_lit(nptr, nlen, "emacs") == 1) { c = 69; }
    else if (str_eq_lit(nptr, nlen, "errexit") == 1) { c = 101; }
    else if (str_eq_lit(nptr, nlen, "errtrace") == 1) { c = 69; }
    else if (str_eq_lit(nptr, nlen, "functrace") == 1) { c = 84; }
    else if (str_eq_lit(nptr, nlen, "hashall") == 1) { c = 104; }
    else if (str_eq_lit(nptr, nlen, "histexpand") == 1) { c = 72; }
    else if (str_eq_lit(nptr, nlen, "history") == 1) { c = 72; }
    else if (str_eq_lit(nptr, nlen, "ignoreeof") == 1) { c = 105; }
    else if (str_eq_lit(nptr, nlen, "interactive-comments") == 1) { c = 73; }
    else if (str_eq_lit(nptr, nlen, "keyword") == 1) { c = 107; }
    else if (str_eq_lit(nptr, nlen, "monitor") == 1) { c = 109; }
    else if (str_eq_lit(nptr, nlen, "noclobber") == 1) { c = 67; }
    else if (str_eq_lit(nptr, nlen, "noexec") == 1) { c = 110; }
    else if (str_eq_lit(nptr, nlen, "noglob") == 1) { c = 102; }
    else if (str_eq_lit(nptr, nlen, "nolog") == 1) { c = 78; }
    else if (str_eq_lit(nptr, nlen, "notify") == 1) { c = 98; }
    else if (str_eq_lit(nptr, nlen, "nounset") == 1) { c = 117; }
    else if (str_eq_lit(nptr, nlen, "onecmd") == 1) { c = 116; }
    else if (str_eq_lit(nptr, nlen, "physical") == 1) { c = 80; }
    else if (str_eq_lit(nptr, nlen, "pipefail") == 1) { c = 112; }
    else if (str_eq_lit(nptr, nlen, "posix") == 1) { c = 111; }
    else if (str_eq_lit(nptr, nlen, "privileged") == 1) { c = 112; }
    else if (str_eq_lit(nptr, nlen, "verbose") == 1) { c = 118; }
    else if (str_eq_lit(nptr, nlen, "vi") == 1) { c = 86; }
    else if (str_eq_lit(nptr, nlen, "xtrace") == 1) { c = 120; }
    sh:soc_char = c;
    return(c != 0);
}

fn lower_dup(u64 pptr, u64 plen) -> u64 {
    u64 sb = sb_new();
    u64 i = 0;
    while (i < plen) {
        u8 c = byte_at(pptr, i);
        if (c >= 65 && c <= 90) { c = c + 32; }
        sb_putc(sb, c);
        i = i + 1;
    }
    return(dup_bytes(sb_ptr(sb), sb_len(sb)));
}

fn eval_cond(u64 eid) -> u64 {
    u64 kind = load_u64_at((u8*)sh:ce_kind, eid);
    u64 a = load_u64_at((u8*)sh:ce_a, eid);
    u64 b = load_u64_at((u8*)sh:ce_b, eid);
    u64 op = load_u64_at((u8*)sh:ce_op, eid);
    u64 oplen = load_u64_at((u8*)sh:ce_oplen, eid);
    u64 w1 = load_u64_at((u8*)sh:ce_w1, eid);
    u64 w2 = load_u64_at((u8*)sh:ce_w2, eid);
    if (kind == 0) {
        if (eval_cond(a) == 1) { return(1); }
        return(eval_cond(b));
    }
    if (kind == 1) {
        if (eval_cond(a) == 0) { return(0); }
        return(eval_cond(b));
    }
    if (kind == 2) { return(eval_cond(a) == 0); }
    if (kind == 3) { return(eval_cond(a)); }
    if (kind == 4) {
        if (str_eq_lit(op, oplen, "-v") == 1 || str_eq_lit(op, oplen, "-R") == 1) {
            u64 nm = word_str_sb(w1);
            u64 np2 = sb_ptr(nm);
            u64 nl2 = sb_len(nm);
            u64 i = 0;
            u64 br = 18446744073709551615;
            while (i < nl2) {
                if (byte_at(np2, i) == 91) { br = i; break; }
                i = i + 1;
            }
            if (br != 18446744073709551615 && nl2 > 0 && byte_at(np2, nl2 - 1) == 93) {
                if (map_get(sh:m_assoc_names, np2, br) == 1) {
                    return(assoc_get_elem(np2, br, np2 + br + 1, nl2 - br - 2));
                }
                if (1) {
                    u64 idxsb = sb_new();
                    i64 idxv = 0;
                    eval_arith_sb(idxsb, np2 + br + 1, nl2 - br - 2);
                    if (strict_i64(sb_ptr(idxsb), sb_len(idxsb)) == 1) {
                        idxv = parse_i64_dec(sb_ptr(idxsb), sb_len(idxsb));
                    }
                    if (idxv < 0) { return(0); }
                    if (vars_get_array_elem(np2, br, (u64)idxv) == 1) { return(1); }
                    return(0);
                }
            }
            vars_get_wrapped(np2, nl2);
            return(sh:vg_found == 1);
        }
        if (str_eq_lit(op, oplen, "-o") == 1) {
            u64 nm = word_str_sb(w1);
            if (set_option_char_of(sb_ptr(nm), sb_len(nm)) == 0) { return(0); }
            return(vars_get_opt(sh:soc_char));
        }
        if (1) {
            u64 v = expand_assignment(w1);
            return(eval_cond_unary(op, oplen, sb_ptr(v), sb_len(v)));
        }
    }
    if (kind == 5) {
        u64 lv = expand_assignment(w1);
        u64 rv = expand_assignment(w2);
        u64 lp = sb_ptr(lv);
        u64 ll = sb_len(lv);
        u64 rp = sb_ptr(rv);
        u64 rl = sb_len(rv);
        u64 nocase = vars_shopt((u64)"nocasematch", 11);
        if (str_eq_lit(op, oplen, "<") == 1) { return(str_cmp_bytes(lp, ll, rp, rl) < 0); }
        if (str_eq_lit(op, oplen, ">") == 1) { return(str_cmp_bytes(lp, ll, rp, rl) > 0); }
        if (str_eq_lit(op, oplen, "=") == 1 || str_eq_lit(op, oplen, "==") == 1) {
            if (cond_word_is_quoted(w2) == 1) {
                if (nocase == 1) {
                    return(str_cmp_bytes(lower_dup(lp, ll), ll, lower_dup(rp, rl), rl) == 0);
                }
                return(ll == rl && (ll == 0 || memcmp((u8*)lp, (u8*)rp, ll) == 0));
            }
            return(match_glob_with(rp, rl, lp, ll, nocase));
        }
        if (str_eq_lit(op, oplen, "!=") == 1) {
            if (cond_word_is_quoted(w2) == 1) {
                if (nocase == 1) {
                    return(str_cmp_bytes(lower_dup(lp, ll), ll, lower_dup(rp, rl), rl) != 0);
                }
                return(ll != rl || (ll != 0 && memcmp((u8*)lp, (u8*)rp, ll) != 0));
            }
            return(match_glob_with(rp, rl, lp, ll, nocase) == 0);
        }
        if (str_eq_lit(op, oplen, "=~") == 1) {
            return(cond_regex_match(lp, ll, rp, rl));
        }
        if (str_eq_lit(op, oplen, "-eq") == 1 || str_eq_lit(op, oplen, "-ne") == 1 || str_eq_lit(op, oplen, "-lt") == 1 || str_eq_lit(op, oplen, "-le") == 1 || str_eq_lit(op, oplen, "-gt") == 1 || str_eq_lit(op, oplen, "-ge") == 1) {
            i64 ln = parse_i64_dec(lp, ll);
            i64 rn = parse_i64_dec(rp, rl);
            if (str_eq_lit(op, oplen, "-eq") == 1) { return(ln == rn); }
            if (str_eq_lit(op, oplen, "-ne") == 1) { return(ln != rn); }
            if (str_eq_lit(op, oplen, "-lt") == 1) { return(ln < rn); }
            if (str_eq_lit(op, oplen, "-le") == 1) { return(ln <= rn); }
            if (str_eq_lit(op, oplen, "-gt") == 1) { return(ln > rn); }
            return(ln >= rn);
        }
        if (str_eq_lit(op, oplen, "-nt") == 1 || str_eq_lit(op, oplen, "-ot") == 1 || str_eq_lit(op, oplen, "-ef") == 1) {
            u64 ba = stat_buf(lp, ll, 1);
            u64 fa = sh:st_found;
            u64 bb = stat_buf(rp, rl, 1);
            u64 fb = sh:st_found;
            if (str_eq_lit(op, oplen, "-ef") == 1) {
                if (fa == 0 || fb == 0) { return(0); }
                return(stat_u64_at(ba, 0) == stat_u64_at(bb, 0) && stat_u64_at(ba, 8) == stat_u64_at(bb, 8));
            }
            if (str_eq_lit(op, oplen, "-nt") == 1) {
                if (fa == 1 && fb == 1) { return(stat_u64_at(ba, 64) > stat_u64_at(bb, 64)); }
                if (fa == 1 && fb == 0) { return(1); }
                return(0);
            }
            if (fa == 1 && fb == 1) { return(stat_u64_at(ba, 64) < stat_u64_at(bb, 64)); }
            if (fa == 0 && fb == 1) { return(1); }
            return(0);
        }
        return(0);
    }
    return(0);
}

fn cond_regex_match(u64 textp, u64 textl, u64 patp, u64 patl) -> u64 {
    u64 nocase = vars_shopt((u64)"nocasematch", 11);
    u64 tp = textp;
    u64 tl = textl;
    u64 pp = patp;
    u64 pl = patl;
    if (nocase == 1) {
        tp = lower_dup(textp, textl);
        pp = lower_dup(patp, patl);
    }
    return(regex_match_into(tp, tl, pp, pl, textp, textl));
}



// ---------- starter builtins ----------
fn arg_ptr(u64 args, u64 i) -> u64 {
    return(ub_at(args, i * 2));
}

fn arg_len(u64 args, u64 i) -> u64 {
    return(ub_at(args, i * 2 + 1));
}

fn arg_eq(u64 args, u64 i, u8* lit) -> u64 {
    if (i * 2 + 1 >= ub_len(args)) { return(0); }
    return(str_eq_lit(arg_ptr(args, i), arg_len(args, i), lit));
}

fn argc_of(u64 args) -> u64 {
    return(ub_len(args) / 2);
}

fn parse_arg_i64(u64 args, u64 i, i64 dflt) -> i64 {
    if (i >= argc_of(args)) { return(dflt); }
    if (strict_i64(arg_ptr(args, i), arg_len(args, i)) == 0) { return(dflt); }
    return(parse_i64_dec(arg_ptr(args, i), arg_len(args, i)));
}

fn declare_quote_sb(u64 sb, u64 pptr, u64 plen) {
    u64 i = 0;
    u8* s = (u8*)pptr;
    sb_putc(sb, 34);
    while (i < plen) {
        u8 c = s[i];
        if (c == 92 || c == 34 || c == 36 || c == 96) { sb_putc(sb, 92); }
        sb_putc(sb, c);
        i = i + 1;
    }
    sb_putc(sb, 34);
}

fn out_n(u64 pptr, u64 plen) {
    out_write((u8*)pptr, plen);
}

fn out_shell_quote(u64 pptr, u64 plen) {
    u64 t = sb_new();
    shell_quote_value_sb(t, pptr, plen);
    out_write((u8*)sb_ptr(t), sb_len(t));
}

fn out_declare_quote(u64 pptr, u64 plen) {
    u64 t = sb_new();
    declare_quote_sb(t, pptr, plen);
    out_write((u8*)sb_ptr(t), sb_len(t));
}

fn builtin_echo(u64 args) -> i64 {
    u64 i = 1;
    u64 newline = 1;
    u64 interp = 0;
    u64 na = argc_of(args);
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 valid = 1;
        u64 saw = 0;
        u64 n = newline;
        u64 e = interp;
        u64 k = 0;
        if (l < 2 || byte_at(p, 0) != 45) { break; }
        while (k < l - 1) {
            u8 c = byte_at(p, 1 + k);
            if (c == 110) { n = 0; saw = 1; }
            else if (c == 101) { e = 1; saw = 1; }
            else if (c == 69) { e = 0; saw = 1; }
            else { valid = 0; break; }
            k = k + 1;
        }
        if (valid == 0 || saw == 0) { break; }
        newline = n;
        interp = e;
        i = i + 1;
    }
    if (1) {
        u64 first = 1;
        u64 stop = 0;
        while (i < na) {
            u64 p = arg_ptr(args, i);
            u64 l = arg_len(args, i);
            if (first == 0) { out_char(32); }
            first = 0;
            if (interp == 1) {
                u64 ob = sb_new();
                u64 st = echo_unescape(ob, p, l);
                out_write((u8*)sb_ptr(ob), sb_len(ob));
                if (st == 1) { stop = 1; break; }
            } else {
                out_write((u8*)p, l);
            }
            i = i + 1;
        }
        if (newline == 1 && stop == 0) { out_char(10); }
    }
    return(0);
}

fn echo_unescape(u64 outb, u64 pptr, u64 plen) -> u64 {
    u8* s = (u8*)pptr;
    u64 i = 0;
    while (i < plen) {
        if (s[i] == 92 && i + 1 < plen) {
            u8 c = s[i + 1];
            i = i + 1;
            if (c == 97) { sb_putc(outb, 7); }
            else if (c == 98) { sb_putc(outb, 8); }
            else if (c == 99) { return(1); }
            else if (c == 101) { sb_putc(outb, 27); }
            else if (c == 102) { sb_putc(outb, 12); }
            else if (c == 110) { sb_putc(outb, 10); }
            else if (c == 114) { sb_putc(outb, 13); }
            else if (c == 116) { sb_putc(outb, 9); }
            else if (c == 118) { sb_putc(outb, 11); }
            else if (c == 92) { sb_putc(outb, 92); }
            else if (c == 48) {
                u64 val = 0;
                u64 cnt = 0;
                u64 j = i + 1;
                while (cnt < 3 && j < plen && s[j] >= 48 && s[j] <= 55) {
                    val = val * 8 + (u64)(s[j] - 48);
                    j = j + 1;
                    cnt = cnt + 1;
                }
                sb_putc(outb, (u8)(val & 255));
                i = j;
                continue;
            } else if (c == 120) {
                u64 val = 0;
                u64 cnt = 0;
                u64 j = i + 1;
                u64 ok = 1;
                while (cnt < 2 && j < plen) {
                    u8 d = s[j];
                    u64 dv = 0;
                    if (d >= 48 && d <= 57) { dv = (u64)(d - 48); }
                    else if (d >= 97 && d <= 102) { dv = (u64)(d - 87); }
                    else if (d >= 65 && d <= 70) { dv = (u64)(d - 55); }
                    else { ok = 0; break; }
                    val = val * 16 + dv;
                    j = j + 1;
                    cnt = cnt + 1;
                }
                if (ok == 1 && cnt > 0) {
                    sb_putc(outb, (u8)val);
                    i = j;
                    continue;
                }
                sb_putc(outb, 92);
                sb_putc(outb, 120);
            } else {
                sb_putc(outb, 92);
                sb_putc(outb, c);
            }
            i = i + 1;
            continue;
        }
        sb_putc(outb, s[i]);
        i = i + 1;
    }
    return(0);
}

fn builtin_pwd() -> i64 {
    u8 buf[4096];
    u64 r = sys_getcwd(buf*adr, 4096);
    if (syscall_error(r) == 1) {
        u64 sb = sb_new();
        sb_puts(sb, "pwd: ");
        os_err_sb(sb, 0 - r);
        sb_putc(sb, 10);
        write_all(2, sb_ptr(sb), sb_len(sb));
        return(1);
    }
    out_write(buf*adr, strlen(buf*adr));
    out_char(10);
    return(0);
}

fn builtin_cd(u64 args) -> i64 {
    u64 idx = 1;
    u64 na = argc_of(args);
    u64 pathp = 0;
    u64 pathl = 0;
    u64 oldp = 0;
    u64 oldl = 0;
    u8 oldbuf[4096];
    u8 newbuf[4096];
    while (idx < na && (arg_eq(args, idx, "--") == 1 || arg_eq(args, idx, "-P") == 1 || arg_eq(args, idx, "-L") == 1)) {
        idx = idx + 1;
    }
    if (idx >= na || arg_eq(args, idx, "~") == 1) {
        vars_get_wrapped((u64)"HOME", 4);
        if (sh:vg_found == 1) {
            pathp = dup_bytes(sh:vg_ptr, sh:vg_len);
            pathl = sh:vg_len;
        } else {
            pathp = dup_bytes((u64)"", 0);
            pathl = 0;
        }
    } else if (arg_eq(args, idx, "-") == 1) {
        vars_get_wrapped((u64)"OLDPWD", 6);
        if (sh:vg_found == 0 || sh:vg_len == 0) {
            eprint("cd: OLDPWD not set\n");
            return(1);
        }
        oldp = dup_bytes(sh:vg_ptr, sh:vg_len);
        oldl = sh:vg_len;
        out_write((u8*)oldp, oldl);
        out_char(10);
        pathp = oldp;
        pathl = oldl;
    } else {
        pathp = dup_bytes(arg_ptr(args, idx), arg_len(args, idx));
        pathl = arg_len(args, idx);
    }
    if (1) {
        u64 zp = dup_bytes(pathp, pathl);
        u64 st = stat_buf(pathp, pathl, 1);
        u64 isdir = 0;
        if (sh:st_found == 1 && (stat_mode(st) & 61440) == 16384) { isdir = 1; }
        if (isdir == 0 && vars_shopt((u64)"cdable_vars", 11) == 1) {
            vars_get_wrapped(pathp, pathl);
            if (sh:vg_found == 1 && sh:vg_len > 0) {
                pathp = dup_bytes(sh:vg_ptr, sh:vg_len);
                pathl = sh:vg_len;
                out_write((u8*)pathp, pathl);
                out_char(10);
                zp = dup_bytes(pathp, pathl);
            }
        }
        if (1) {
            u64 r0 = sys_getcwd(oldbuf*adr, 4096);
            u64 r = sys_chdir((u8*)zp);
            if (syscall_error(r) == 1) {
                u64 sb = sb_new();
                sb_puts(sb, "cd: ");
                os_err_sb(sb, 0 - r);
                sb_putc(sb, 10);
                write_all(2, sb_ptr(sb), sb_len(sb));
                return(1);
            }
            if (syscall_error(r0) == 0) {
                vars_set((u64)"OLDPWD", 6, oldbuf*adr, strlen(oldbuf*adr), 1);
            }
            if (syscall_error(sys_getcwd(newbuf*adr, 4096)) == 0) {
                vars_set((u64)"PWD", 3, newbuf*adr, strlen(newbuf*adr), 1);
            }
        }
    }
    return(0);
}

fn sorted_keys_of(u64 mapbase) -> u64 {
    u64 keys = ub_new();
    map_collect_keys(mapbase, keys);
    sort_key_pairs(keys);
    return(keys);
}

fn builtin_export(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 any_p = 0;
    u64 i = 1;
    while (i < na) {
        if (arg_eq(args, i, "-p") == 1) { any_p = 1; }
        i = i + 1;
    }
    if (na == 1 || any_p == 1) {
        u64 keys = sorted_keys_of(sh:m_exported);
        u64 k = 0;
        while (k < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, k * 2);
            u64 kl = ub_at(keys, k * 2 + 1);
            if (map_get(sh:m_exported, kp, kl) == 1) {
                if (na == 1) {
                    out_str("export ");
                    out_n(kp, kl);
                    out_char(61);
                    out_shell_quote(sh:gm_vptr, sh:gm_vlen);
                } else {
                    out_str("declare -x ");
                    out_n(kp, kl);
                    out_char(61);
                    out_declare_quote(sh:gm_vptr, sh:gm_vlen);
                }
                out_char(10);
            }
            k = k + 1;
        }
        return(0);
    }
    if (1) {
        u64 unexport = 0;
        u64 j = 1;
        while (j < na) {
            if (arg_eq(args, j, "-n") == 1) { unexport = 1; j = j + 1; continue; }
            if (arg_eq(args, j, "--") == 1) { j = j + 1; continue; }
            if (unexport == 1) {
                vars_unexport_name(arg_ptr(args, j), arg_len(args, j));
                j = j + 1;
                continue;
            }
            if (1) {
                u64 eq = 18446744073709551615;
                u64 k2 = 0;
                u64 p = arg_ptr(args, j);
                u64 l = arg_len(args, j);
                while (k2 < l) {
                    if (byte_at(p, k2) == 61) { eq = k2; break; }
                    k2 = k2 + 1;
                }
                if (eq != 18446744073709551615) {
                    vars_set(p, eq, p + eq + 1, l - eq - 1, 1);
                } else {
                    vars_export_name(p, l);
                }
            }
            j = j + 1;
        }
    }
    return(0);
}

fn builtin_readonly(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 any_a = 0;
    u64 ai0 = 1;
    while (ai0 < na) {
        if (arg_eq(args, ai0, "-a") == 1 || arg_eq(args, ai0, "-A") == 1) { any_a = 1; }
        ai0 = ai0 + 1;
    }
    if (any_a == 1) {
        u64 sub = ub_new();
        u64 k9 = 1;
        ub_push(sub, dup_bytes((u64)"declare", 7));
        ub_push(sub, 7);
        ub_push(sub, dup_bytes((u64)"-r", 2));
        ub_push(sub, 2);
        while (k9 < na) {
            ub_push(sub, dup_bytes(arg_ptr(args, k9), arg_len(args, k9)));
            ub_push(sub, arg_len(args, k9));
            k9 = k9 + 1;
        }
        return(declare_runtime(sub, 0));
    }
    u64 any_p = 0;
    u64 i = 1;
    u64 rc = 0;
    while (i < na) {
        if (arg_eq(args, i, "-p") == 1) { any_p = 1; }
        i = i + 1;
    }
    if (na == 1 || any_p == 1) {
        u64 keys = sorted_keys_of(sh:m_readonly);
        u64 k = 0;
        while (k < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, k * 2);
            u64 kl = ub_at(keys, k * 2 + 1);
            vars_get_wrapped(kp, kl);
            if (na == 1) {
                out_str("readonly ");
                out_n(kp, kl);
                out_char(61);
                out_shell_quote(sh:gm_vptr, sh:gm_vlen);
            } else {
                out_str("declare -r ");
                out_n(kp, kl);
                out_char(61);
                out_declare_quote(sh:gm_vptr, sh:gm_vlen);
            }
            out_char(10);
            k = k + 1;
        }
        return(0);
    }
    i = 1;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 eq = 18446744073709551615;
        u64 k2 = 0;
        while (k2 < l) {
            if (byte_at(p, k2) == 61) { eq = k2; break; }
            k2 = k2 + 1;
        }
        if (eq != 18446744073709551615) {
            if (vars_is_readonly(p, eq) == 1) {
                eprint("readonly: ");
                eprint_n(p, eq);
                eprint(": is read only\n");
                rc = 1;
            } else {
                vars_set_force(p, eq, p + eq + 1, l - eq - 1, 0);
                vars_mark_readonly(p, eq);
            }
        } else if (vars_is_readonly(p, l) == 0) {
            vars_mark_readonly(p, l);
        }
        i = i + 1;
    }
    return(rc);
}

fn builtin_unset(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 unset_funcs = 0;
    u64 unset_vars = 1;
    u64 opts_end = 0;
    u64 i = 1;
    while (i < na) {
        if (opts_end == 0 && arg_eq(args, i, "--") == 1) { opts_end = 1; i = i + 1; continue; }
        if (opts_end == 0 && arg_eq(args, i, "-f") == 1) { unset_funcs = 1; unset_vars = 0; i = i + 1; continue; }
        if (opts_end == 0 && arg_eq(args, i, "-v") == 1) { unset_vars = 1; unset_funcs = 0; i = i + 1; continue; }
        if (opts_end == 1 || arg_len(args, i) == 0 || byte_at(arg_ptr(args, i), 0) != 45 || arg_len(args, i) == 1) {
            u64 p = arg_ptr(args, i);
            u64 l = arg_len(args, i);
            if (unset_vars == 1) {
                if (l > 0 && byte_at(p, l - 1) == 93) {
                    u64 br = 18446744073709551615;
                    u64 k = 0;
                    while (k < l) {
                        if (byte_at(p, k) == 91) { br = k; }
                        k = k + 1;
                    }
                    if (br != 18446744073709551615 && is_all_digits(p + br + 1, l - br - 2) == 1) {
                        vars_remove_array_elem(p, br, parse_usize_dec(p + br + 1, l - br - 2));
                    } else if (br != 18446744073709551615) {
                        vars_unset(p, br);
                    } else {
                        vars_unset(p, l);
                    }
                } else {
                    vars_unset(p, l);
                }
            }
            if (unset_funcs == 1) {
                map_remove(sh:m_funcs, p, l);
            }
            i = i + 1;
            continue;
        }
        eprint("unset: invalid option: ");
        eprint_n(arg_ptr(args, i), arg_len(args, i));
        eprint("\n");
        return(2);
    }
    return(0);
}

fn builtin_set(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    if (na == 2 && arg_eq(args, 1, "-o") == 1) {
        u64 names = ub_new();
        u64 lst = (u64)"allexport,braceexpand,emacs,errexit,errtrace,functrace,hashall,histexpand,history,ignoreeof,interactive-comments,keyword,monitor,noclobber,noexec,noglob,nolog,notify,nounset,onecmd,physical,pipefail,posix,privileged,verbose,vi,xtrace";
        u64 cur = sb_new();
        u64 k = 0;
        u64 ll = strlen((u8*)lst);
        u64 n = 0;
        while (k <= ll) {
            if (k == ll || byte_at(lst, k) == 44) {
                ub_push(names, dup_bytes(sb_ptr(cur), sb_len(cur)));
                ub_push(names, sb_len(cur));
                store_u64_at((u8*)cur, 1, 0);
            } else {
                sb_putc(cur, byte_at(lst, k));
            }
            k = k + 1;
        }
        while (n < ub_len(names) / 2) {
            u64 np3 = ub_at(names, n * 2);
            u64 nl3 = ub_at(names, n * 2 + 1);
            u64 on = 0;
            if (set_option_char_of(np3, nl3) == 1) { on = vars_get_opt(sh:soc_char); }
            if (nl3 < 15) {
                out_n(np3, nl3);
                u64 pad = 15 - nl3;
                while (pad > 0) { out_char(32); pad = pad - 1; }
            } else {
                out_n(np3, nl3);
            }
            out_char(9);
            if (on == 1) { out_str("on"); } else { out_str("off"); }
            out_char(10);
            n = n + 1;
        }
        return(0);
    }
    if (na == 1) {
        u64 all = ub_new();
        u64 keys = ub_new();
        u64 k = 0;
        map_collect_keys(sh:m_vars, keys);
        while (k < ub_len(keys) / 2) {
            ub_push(all, ub_at(keys, k * 2));
            ub_push(all, ub_at(keys, k * 2 + 1));
            k = k + 1;
        }
        k = 0;
        map_collect_keys(sh:m_exported, keys);
        while (k < ub_len(keys) / 2) {
            if (map_get(sh:m_vars, ub_at(keys, k * 2), ub_at(keys, k * 2 + 1)) == 0) {
                ub_push(all, ub_at(keys, k * 2));
                ub_push(all, ub_at(keys, k * 2 + 1));
            }
            k = k + 1;
        }
        sort_key_pairs(all);
        k = 0;
        while (k < ub_len(all) / 2) {
            u64 kp = ub_at(all, k * 2);
            u64 kl = ub_at(all, k * 2 + 1);
            vars_get_wrapped(kp, kl);
            out_n(kp, kl);
            out_char(61);
            if (sh:vg_found == 1) { out_n(sh:vg_ptr, sh:vg_len); }
            out_char(10);
            k = k + 1;
        }
        return(0);
    }
    if (1) {
        u64 posargs = ub_new();
        u64 have_pos = 0;
        u64 i2 = 1;
        while (i2 < na && have_pos == 0) {
            u64 p = arg_ptr(args, i2);
            u64 l = arg_len(args, i2);
            if (str_eq_lit(p, l, "--") == 1 || str_eq_lit(p, l, "-") == 1) {
                i2 = i2 + 1;
                while (i2 < na) {
                    ub_push(posargs, dup_bytes(arg_ptr(args, i2), arg_len(args, i2)));
                    ub_push(posargs, arg_len(args, i2));
                    i2 = i2 + 1;
                }
                have_pos = 1;
                break;
            }
            if (l > 1 && (byte_at(p, 0) == 45 || byte_at(p, 0) == 43)) {
                u64 enable = 0;
                u64 j = 1;
                if (byte_at(p, 0) == 45) { enable = 1; }
                while (j < l) {
                    u8 c = byte_at(p, j);
                    if (c == 111) {
                        u64 onp = 0;
                        u64 onl = 0;
                        if (j + 1 < l) {
                            onp = p + j + 1;
                            onl = l - j - 1;
                        } else {
                            i2 = i2 + 1;
                            if (i2 < na) {
                                onp = arg_ptr(args, i2);
                                onl = arg_len(args, i2);
                            }
                        }
                        if (onp != 0 && set_option_char_of(onp, onl) == 1) {
                            vars_set_opt(sh:soc_char, enable);
                            if (sh:soc_char == 110) {
                                sh:v_noexec = enable;
                                sh:v_noexec_stop = enable;
                            }
                        }
                        break;
                    }
                    vars_set_opt((u64)c, enable);
                    if (c == 110) {
                        sh:v_noexec = enable;
                        sh:v_noexec_stop = enable;
                    }
                    j = j + 1;
                }
            } else {
                while (i2 < na) {
                    ub_push(posargs, dup_bytes(arg_ptr(args, i2), arg_len(args, i2)));
                    ub_push(posargs, arg_len(args, i2));
                    i2 = i2 + 1;
                }
                have_pos = 1;
                break;
            }
            i2 = i2 + 1;
        }
        if (have_pos == 1) {
            vars_set_positional(posargs);
        }
    }
    return(0);
}

fn builtin_shift(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 n = 1;
    u64 rest = ub_new();
    u64 i = 0;
    if (na > 1 && is_all_digits(arg_ptr(args, 1), arg_len(args, 1)) == 1) {
        n = parse_usize_dec(arg_ptr(args, 1), arg_len(args, 1));
    }
    if (n > sh:pos_n) {
        eprint("shift: can't shift that many\n");
        return(1);
    }
    while (i + n < sh:pos_n) {
        ub_push(rest, dup_bytes(load_u64_at((u8*)sh:pos_ptr, (i + n) * 2), load_u64_at((u8*)sh:pos_len, i + n)));
        ub_push(rest, load_u64_at((u8*)sh:pos_len, i + n));
        i = i + 1;
    }
    vars_set_positional(rest);
    return(0);
}

fn builtin_shopt(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 setv = 2;
    u64 query = 0;
    u64 print = 0;
    u64 names = ub_new();
    u64 i = 1;
    u64 rc = 0;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-s") == 1) { setv = 1; }
        else if (str_eq_lit(p, l, "-u") == 1) { setv = 0; }
        else if (str_eq_lit(p, l, "-q") == 1) { query = 1; }
        else if (str_eq_lit(p, l, "-p") == 1) { print = 1; }
        else if (str_eq_lit(p, l, "-o") == 1) { }
        else if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            while (i < na) {
                ub_push(names, dup_bytes(arg_ptr(args, i), arg_len(args, i)));
                ub_push(names, arg_len(args, i));
                i = i + 1;
            }
            break;
        } else if (l > 1 && byte_at(p, 0) == 45) {
            eprint("shopt: invalid option: ");
            eprint_n(p, l);
            eprint("\n");
            return(2);
        } else {
            ub_push(names, dup_bytes(p, l));
            ub_push(names, l);
        }
        i = i + 1;
    }
    if (ub_len(names) == 0) {
        u64 all = ub_new();
        u64 lst = (u64)"checkwinsize,cmdhist,dotglob,expand_aliases,extglob,failglob,globstar,histappend,huponexit,interactive_comments,login_shell,nocaseglob,nocasematch,nullglob,promptvars,sourcepath";
        u64 cur = sb_new();
        u64 k = 0;
        u64 ll = strlen((u8*)lst);
        while (k <= ll) {
            if (k == ll || byte_at(lst, k) == 44) {
                ub_push(all, dup_bytes(sb_ptr(cur), sb_len(cur)));
                ub_push(all, sb_len(cur));
                store_u64_at((u8*)cur, 1, 0);
            } else {
                sb_putc(cur, byte_at(lst, k));
            }
            k = k + 1;
        }
        sort_key_pairs(all);
        k = 0;
        while (k < ub_len(all) / 2) {
            u64 np3 = ub_at(all, k * 2);
            u64 nl3 = ub_at(all, k * 2 + 1);
            u64 on = vars_shopt(np3, nl3);
            if (print == 1) {
                out_str("shopt -");
                if (on == 1) { out_char(115); } else { out_char(117); }
                out_char(32);
                out_n(np3, nl3);
            } else {
                out_n(np3, nl3);
                out_char(9);
                if (on == 1) { out_str("on"); } else { out_str("off"); }
            }
            out_char(10);
            k = k + 1;
        }
        return(0);
    }
    if (1) {
        u64 k = 0;
        while (k < ub_len(names) / 2) {
            u64 np3 = ub_at(names, k * 2);
            u64 nl3 = ub_at(names, k * 2 + 1);
            if (setv != 2) {
                vars_set_shopt(np3, nl3, setv);
            } else if (print == 1) {
                u64 on = vars_shopt(np3, nl3);
                out_str("shopt -");
                if (on == 1) { out_char(115); } else { out_char(117); }
                out_char(32);
                out_n(np3, nl3);
                out_char(10);
                if (on == 0) { rc = 1; }
            } else if (query == 1) {
                if (vars_shopt(np3, nl3) == 0) { rc = 1; }
            } else {
                u64 on = vars_shopt(np3, nl3);
                out_n(np3, nl3);
                out_char(9);
                if (on == 1) { out_str("on"); } else { out_str("off"); }
                out_char(10);
            }
            k = k + 1;
        }
    }
    return(rc);
}

fn builtin_let(u64 args) -> i64 {
    u64 na = argc_of(args);
    i64 result = 1;
    u64 i = 1;
    u64 ob = 0;
    if (na < 2) { return(1); }
    while (i < na) {
        ob = sb_new();
        eval_arith_sb(ob, arg_ptr(args, i), arg_len(args, i));
        if (strict_i64(sb_ptr(ob), sb_len(ob)) == 1) {
            if (parse_i64_dec(sb_ptr(ob), sb_len(ob)) != 0) { result = 0; } else { result = 1; }
        } else {
            result = 1;
        }
        i = i + 1;
    }
    return(result);
}

fn builtin_eval(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 line = sb_new();
    u64 i = 1;
    if (na < 2) { return(0); }
    while (i < na) {
        if (i > 1) { sb_putc(line, 32); }
        sb_putn(line, arg_ptr(args, i), arg_len(args, i));
        i = i + 1;
    }
    return((i64)execute_script_text(sb_ptr(line), sb_len(line)));
}

fn builtin_source(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 content = sb_new();
    u64 oldpos = ub_new();
    u64 code = 0;
    u64 i = 0;
    u64 fd = 0;
    u8 buf[8192];
    if (na < 2) {
        eprint("source: filename required\n");
        return(1);
    }
    content = sb_new();
    fd = open_path_flags(arg_ptr(args, 1), arg_len(args, 1), 0, 0);
    if (fd < 0) {
        eprint("source: ");
        eprint_n(arg_ptr(args, 1), arg_len(args, 1));
        eprint(": ");
        eprint_oserr2(sh:oe_errno);
        eprint("\n");
        return(1);
    }
    while (1) {
        i64 n = sys_read((u64)fd, buf*adr, 8192);
        if (n <= 0) { break; }
        sb_putn(content, buf*adr, (u64)n);
    }
    sys_close((u64)fd);
    while (i < sh:pos_n) {
        ub_push(oldpos, dup_bytes(load_u64_at((u8*)sh:pos_ptr, i * 2), load_u64_at((u8*)sh:pos_len, i)));
        ub_push(oldpos, load_u64_at((u8*)sh:pos_len, i));
        i = i + 1;
    }
    if (na > 2) {
        u64 np = ub_new();
        u64 j = 2;
        while (j < na) {
            ub_push(np, dup_bytes(arg_ptr(args, j), arg_len(args, j)));
            ub_push(np, arg_len(args, j));
            j = j + 1;
        }
        vars_set_positional(np);
    }
    code = execute_script_text(sb_ptr(content), sb_len(content));
    if (na > 2) {
        vars_set_positional(oldpos);
    }
    return((i64)code);
}

fn builtin_alias(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    u64 rc = 0;
    if (na == 1) {
        u64 keys = sorted_keys_of(sh:m_alias);
        u64 k = 0;
        while (k < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, k * 2);
            u64 kl = ub_at(keys, k * 2 + 1);
            if (map_get(sh:m_alias, kp, kl) == 1) {
                out_str("alias ");
                out_n(kp, kl);
                out_char(61);
                out_shell_quote(sh:gm_vptr, sh:gm_vlen);
                out_char(10);
            }
            k = k + 1;
        }
        return(0);
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 eq = 18446744073709551615;
        u64 k = 0;
        while (k < l) {
            if (byte_at(p, k) == 61) { eq = k; break; }
            k = k + 1;
        }
        if (eq != 18446744073709551615) {
            map_set(sh:m_alias, p, eq, p + eq + 1, l - eq - 1);
            i = i + 1;
        } else if (i + 1 < na && arg_len(args, i + 1) > 0 && byte_at(arg_ptr(args, i + 1), 0) == 61) {
            map_set(sh:m_alias, p, l, arg_ptr(args, i + 1) + 1, arg_len(args, i + 1) - 1);
            i = i + 2;
        } else if (map_get(sh:m_alias, p, l) == 1) {
            out_str("alias ");
            out_n(p, l);
            out_char(61);
            out_shell_quote(sh:gm_vptr, sh:gm_vlen);
            out_char(10);
            i = i + 1;
        } else {
            eprint("alias: ");
            eprint_n(p, l);
            eprint(": not found\n");
            rc = 1;
            i = i + 1;
        }
    }
    return(rc);
}

fn builtin_unalias(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    if (na > 1 && arg_eq(args, 1, "-a") == 1) {
        sh:m_alias = map_new();
        return(0);
    }
    while (i < na) {
        map_remove(sh:m_alias, arg_ptr(args, i), arg_len(args, i));
        i = i + 1;
    }
    return(0);
}

// ---------- declare builtin (faithful to Rust builtin_declare) ----------
fn declare_repr2(u64 np3, u64 nl3) -> u64 {
    u64 attrs = sb_new();
    u64 value = sb_new();
    u64 line = sb_new();
    if (arr_has_name(np3, nl3) == 1) { sb_putc(attrs, 97); }
    if (map_get(sh:m_assoc_names, np3, nl3) == 1) { sb_putc(attrs, 65); }
    if (vars_has_attr(np3, nl3, 105) == 1) { sb_putc(attrs, 105); }
    if (vars_has_attr(np3, nl3, 108) == 1) { sb_putc(attrs, 108); }
    if (vars_has_attr(np3, nl3, 117) == 1) { sb_putc(attrs, 117); }
    if (vars_has_attr(np3, nl3, 99) == 1) { sb_putc(attrs, 99); }
    if (map_get(sh:m_namerefs, np3, nl3) == 1) { sb_putc(attrs, 110); }
    if (vars_is_readonly(np3, nl3) == 1) { sb_putc(attrs, 114); }
    if (map_get(sh:m_exported, np3, nl3) == 1) { sb_putc(attrs, 120); }
    if (map_get(sh:m_assoc_names, np3, nl3) == 1) {
        u64 keys = ub_new();
        u64 ki = 0;
        if (1) {
            u8* buckets = (u8*)load_u64_at((u8*)sh:m_assoc, 0);
            u64 cap = load_u64_at((u8*)sh:m_assoc, 1);
            u64 k = 0;
            while (k < cap) {
                if (load_u64_at(buckets, k * 5 + 4) == 1) {
                    u64 kp = load_u64_at(buckets, k * 5);
                    u64 kl = load_u64_at(buckets, k * 5 + 1);
                    if (kl > nl3 && byte_at(kp, nl3) == 1 && memcmp((u8*)kp, (u8*)np3, nl3) == 0) {
                        ub_push(keys, dup_bytes(kp + nl3 + 1, kl - nl3 - 1));
                        ub_push(keys, kl - nl3 - 1);
                    }
                }
                k = k + 1;
            }
        }
        if (1) {
            u64 n = ub_len(keys) / 2;
            u64 a = 1;
            while (a < n) {
                u64 kp = ub_at(keys, a * 2);
                u64 kl = ub_at(keys, a * 2 + 1);
                u64 j = a;
                while (j > 0 && str_cmp_bytes(ub_at(keys, (j - 1) * 2), ub_at(keys, (j - 1) * 2 + 1), kp, kl) < 0) {
                    store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2, ub_at(keys, (j - 1) * 2));
                    store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2 + 1, ub_at(keys, (j - 1) * 2 + 1));
                    j = j - 1;
                }
                store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2, kp);
                store_u64_at((u8*)load_u64_at((u8*)keys, 0), j * 2 + 1, kl);
                a = a + 1;
            }
        }
        sb_putc(value, 40);
        while (ki < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, ki * 2);
            u64 kl = ub_at(keys, ki * 2 + 1);
            if (ki > 0) { sb_putc(value, 32); }
            sb_putc(value, 91);
            sb_putn(value, kp, kl);
            sb_puts(value, "]=");
            if (assoc_get_elem(np3, nl3, kp, kl) == 1) {
                declare_quote_sb(value, sh:gm_vptr, sh:gm_vlen);
            } else {
                sb_puts(value, "\"\"");
            }
            ki = ki + 1;
        }
        sb_puts(value, " )");
    } else if (arr_has_name(np3, nl3) == 1) {
        u64 alen = arr_len_of(np3, nl3);
        u64 ai = 0;
        sb_putc(value, 40);
        while (ai < alen) {
            u64 ck = sb_new();
            if (ai > 0) { sb_putc(value, 32); }
            sb_putc(value, 91);
            sb_putn(value, dec_dup(ai), strlen((u8*)dec_dup(ai)));
            sb_puts(value, "]=");
            arr_elem_key(ck, np3, nl3, ai);
            if (map_get(sh:m_vars, sb_ptr(ck), sb_len(ck)) == 1) {
                declare_quote_sb(value, sh:gm_vptr, sh:gm_vlen);
            }
            ai = ai + 1;
        }
        sb_putc(value, 41);
    } else {
        vars_get_wrapped(np3, nl3);
        if (sh:vg_found == 1) {
            declare_quote_sb(value, sh:vg_ptr, sh:vg_len);
        } else {
            sb_puts(value, "\"\"");
        }
    }
    sb_puts(line, "declare ");
    if (sb_len(attrs) == 0) {
        sb_puts(line, "-- ");
    } else {
        sb_putc(line, 45);
        sb_putn(line, sb_ptr(attrs), sb_len(attrs));
        sb_putc(line, 32);
    }
    sb_putn(line, np3, nl3);
    sb_putc(line, 61);
    sb_putn(line, sb_ptr(value), sb_len(value));
    return(line);
}

fn declare_runtime(u64 args, u64 is_local) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    u64 enabled = 1;
    u64 print = 0;
    u64 attrs = sb_new();
    u64 remove_attrs = sb_new();
    u64 targets = ub_new();
    if (is_local == 1) {
        return(declare_runtime_local(args));
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            break;
        }
        if (l > 0 && byte_at(p, 0) == 45) {
            u64 k = 1;
            enabled = 1;
            while (k < l) {
                u8 c = byte_at(p, k);
                if (c == 112) {
                    print = 1;
                } else if (c != 103) {
                    u64 has = 0;
                    u64 m = 0;
                    while (m < sb_len(attrs)) {
                        if (sb_byte(attrs, m) == c) { has = 1; }
                        m = m + 1;
                    }
                    if (has == 0) { sb_putc(attrs, c); }
                }
                k = k + 1;
            }
            i = i + 1;
            continue;
        }
        if (l > 0 && byte_at(p, 0) == 43) {
            u64 k2 = 1;
            enabled = 0;
            while (k2 < l) {
                sb_putc(remove_attrs, byte_at(p, k2));
                k2 = k2 + 1;
            }
            i = i + 1;
            continue;
        }
        break;
    }
    if (enabled == 0) {
        while (i < na) {
            u64 p = arg_ptr(args, i);
            u64 l = arg_len(args, i);
            u64 k = 0;
            while (k < sb_len(remove_attrs)) {
                u8 c = sb_byte(remove_attrs, k);
                if (c == 120) {
                    vars_unexport_name(p, l);
                }
                vars_remove_attr(p, l, (u64)c);
                k = k + 1;
            }
            i = i + 1;
        }
        return(0);
    }
    if (i >= na) {
        u64 keys = ub_new();
        u64 k = 0;
        map_collect_keys(sh:m_vars, keys);
        while (k < ub_len(keys) / 2) {
            u64 has1 = 0;
            u64 m = 0;
            while (m < ub_at(keys, k * 2 + 1)) {
                if (byte_at(ub_at(keys, k * 2), m) == 1) { has1 = 1; }
                m = m + 1;
            }
            if (has1 == 0) {
                ub_push(targets, ub_at(keys, k * 2));
                ub_push(targets, ub_at(keys, k * 2 + 1));
            }
            k = k + 1;
        }
        k = 0;
        map_collect_keys(sh:m_exported, keys);
        while (k < ub_len(keys) / 2) {
            ub_push(targets, ub_at(keys, k * 2));
            ub_push(targets, ub_at(keys, k * 2 + 1));
            k = k + 1;
        }
        k = 0;
        map_collect_keys(sh:m_arrlen, keys);
        while (k < ub_len(keys) / 2) {
            ub_push(targets, ub_at(keys, k * 2));
            ub_push(targets, ub_at(keys, k * 2 + 1));
            k = k + 1;
        }
        k = 0;
        map_collect_keys(sh:m_namerefs, keys);
        while (k < ub_len(keys) / 2) {
            ub_push(targets, ub_at(keys, k * 2));
            ub_push(targets, ub_at(keys, k * 2 + 1));
            k = k + 1;
        }
        sort_key_pairs(targets);
    } else {
        u64 k = i;
        while (k < na) {
            ub_push(targets, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(targets, arg_len(args, k));
            k = k + 1;
        }
    }
    if (1) {
        u64 has_a = 0;
        u64 has_A = 0;
        u64 has_n = 0;
        u64 has_r = 0;
        u64 has_x = 0;
        u64 m = 0;
        u64 last_name_p = 0;
        u64 last_name_l = 0;
        u64 dedup_prev = 0;
        while (m < sb_len(attrs)) {
            u8 c = sb_byte(attrs, m);
            if (c == 97) { has_a = 1; }
            if (c == 65) { has_A = 1; }
            if (c == 110) { has_n = 1; }
            if (c == 114) { has_r = 1; }
            if (c == 120) { has_x = 1; }
            m = m + 1;
        }
        m = 0;
        while (m < ub_len(targets) / 2) {
            u64 tp = ub_at(targets, m * 2);
            u64 tl = ub_at(targets, m * 2 + 1);
            u64 eq = 18446744073709551615;
            u64 kk = 0;
            u64 np3 = tp;
            u64 nl3 = tl;
            u64 vp = dup_bytes((u64)"", 0);
            u64 vl = 0;
            u64 has_eq = 0;
            if (dedup_prev == 1 && last_name_l == tl && (tl == 0 || memcmp((u8*)last_name_p, (u8*)tp, tl) == 0) && i >= na) {
                m = m + 1;
                continue;
            }
            last_name_p = tp;
            last_name_l = tl;
            dedup_prev = 1;
            while (kk < tl) {
                if (byte_at(tp, kk) == 61) { eq = kk; break; }
                kk = kk + 1;
            }
            if (eq != 18446744073709551615) {
                has_eq = 1;
                nl3 = eq;
                vp = tp + eq + 1;
                vl = tl - eq - 1;
            }
            if (print == 0) {
                u64 ak = 0;
                if (has_n == 1) {
                    map_set(sh:m_namerefs, np3, nl3, vp, vl);
                }
                while (ak < sb_len(attrs)) {
                    u8 c = sb_byte(attrs, ak);
                    if (c == 97 || c == 65 || c == 99 || c == 105 || c == 108 || c == 117 || c == 110 || c == 114 || c == 120) {
                        vars_add_attr(np3, nl3, (u64)c);
                    }
                    ak = ak + 1;
                }
                apply_var_attrs_sb(np3, nl3, vp, vl);
                vp = sh:aa_vptr;
                vl = sh:aa_vlen;
                if (has_a == 1 || has_A == 1) {
                    if (has_A == 1) {
                        if (map_get(sh:m_assoc_names, np3, nl3) == 0) {
                            map_set(sh:m_assoc_names, np3, nl3, (u64)"1", 1);
                        }
                    } else if (arr_has_name(np3, nl3) == 0) {
                        vars_set_array(np3, nl3, ub_new());
                    }
                    if (vl >= 2 && byte_at(vp, 0) == 40 && byte_at(vp, vl - 1) == 41) {
                        u64 innerp = vp + 1;
                        u64 innerl = vl - 2;
                        if (has_A == 1) {
                            u64 elems = ub_new();
                            u64 cur = sb_new();
                            u64 mm = 0;
                            while (mm <= innerl) {
                                u8 c = 0;
                                if (mm < innerl) { c = byte_at(innerp, mm); }
                                if (mm == innerl || c == 32 || c == 9 || c == 10 || c == 13) {
                                    if (sb_len(cur) > 0) {
                                        ub_push(elems, dup_bytes(sb_ptr(cur), sb_len(cur)));
                                        ub_push(elems, sb_len(cur));
                                        store_u64_at((u8*)cur, 1, 0);
                                    }
                                } else {
                                    sb_putc(cur, c);
                                }
                                mm = mm + 1;
                            }
                            mm = 0;
                            while (mm < ub_len(elems) / 2) {
                                u64 ep = ub_at(elems, mm * 2);
                                u64 el = ub_at(elems, mm * 2 + 1);
                                if (el > 0 && byte_at(ep, 0) == 91) {
                                    u64 eql = 18446744073709551615;
                                    u64 kk2 = 1;
                                    while (kk2 + 1 < el) {
                                        if (byte_at(ep, kk2) == 93 && byte_at(ep, kk2 + 1) == 61) { eql = kk2; break; }
                                        kk2 = kk2 + 1;
                                    }
                                    if (eql != 18446744073709551615) {
                                        u64 vv2 = ep + eql + 2;
                                        u64 vvl = el - eql - 2;
                                        while (vvl > 0 && byte_at(vv2, vvl - 1) == 41) { vvl = vvl - 1; }
                                        while (vvl > 0 && byte_at(vv2, 0) == 34 && byte_at(vv2, vvl - 1) == 34) {
                                            vv2 = vv2 + 1;
                                            vvl = vvl - 2;
                                        }
                                        assoc_set_elem(np3, nl3, ep + 1, eql - 1, vv2, vvl);
                                    }
                                }
                                mm = mm + 1;
                            }
                        } else {
                            u64 elems = ub_new();
                            u64 cur2 = sb_new();
                            u64 mm2 = 0;
                            while (mm2 <= innerl) {
                                u8 c2 = 0;
                                if (mm2 < innerl) { c2 = byte_at(innerp, mm2); }
                                if (mm2 == innerl || c2 == 32 || c2 == 9 || c2 == 10 || c2 == 13) {
                                    if (sb_len(cur2) > 0) {
                                        ub_push(elems, dup_bytes(sb_ptr(cur2), sb_len(cur2)));
                                        ub_push(elems, sb_len(cur2));
                                        store_u64_at((u8*)cur2, 1, 0);
                                    }
                                } else {
                                    sb_putc(cur2, c2);
                                }
                                mm2 = mm2 + 1;
                            }
                            vars_set_array(np3, nl3, elems);
                        }
                    } else if (vl > 0) {
                        if (has_A == 1) {
                            assoc_set_elem(np3, nl3, (u64)"0", 1, vp, vl);
                        } else {
                            vars_set_array_elem(np3, nl3, 0, vp, vl);
                        }
                    }
                } else if (has_n == 0) {
                    vars_get_wrapped(np3, nl3);
                    if (has_eq == 1 || sh:vg_found == 0) {
                        vars_set(np3, nl3, vp, vl, has_x);
                    }
                    if (has_x == 1) {
                        vars_export_name(np3, nl3);
                    }
                }
                if (has_r == 1) {
                    vars_mark_readonly(np3, nl3);
                }
            }
            if (print == 1) {
                vars_get_wrapped(np3, nl3);
                if (sh:vg_found == 0 && arr_has_name(np3, nl3) == 0 && map_get(sh:m_assoc_names, np3, nl3) == 0) {
                    eprint("declare: ");
                    eprint_n(np3, nl3);
                    eprint(": not found\n");
                    return(1);
                }
                if (1) {
                    u64 line = declare_repr2(np3, nl3);
                    out_write((u8*)sb_ptr(line), sb_len(line));
                    out_char(10);
                }
            }
            m = m + 1;
        }
    }
    return(0);
}

fn declare_runtime_local(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    u64 attrs = sb_new();
    if (sh:v_funcdepth == 0) {
        eprint("sfsh: local: can only be used in a function\n");
        return(1);
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "--") == 1) { i = i + 1; break; }
        if (l > 1 && byte_at(p, 0) == 45) {
            u64 k = 1;
            while (k < l) {
                sb_putc(attrs, byte_at(p, k));
                k = k + 1;
            }
            i = i + 1;
            continue;
        }
        break;
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 eq = 18446744073709551615;
        u64 k = 0;
        u64 np3 = p;
        u64 nl3 = l;
        u64 vp = dup_bytes((u64)"", 0);
        u64 vl = 0;
        while (k < l) {
            if (byte_at(p, k) == 61) { eq = k; break; }
            k = k + 1;
        }
        if (eq != 18446744073709551615) {
            nl3 = eq;
            vp = p + eq + 1;
            vl = l - eq - 1;
        }
        if (1) {
            u64 has_n = 0;
            u64 has_a = 0;
            u64 has_A = 0;
            u64 has_i = 0;
            u64 has_u = 0;
            u64 has_l = 0;
            u64 has_c = 0;
            u64 ak = 0;
            while (ak < sb_len(attrs)) {
                u8 ac = sb_byte(attrs, ak);
                if (ac == 110) { has_n = 1; }
                if (ac == 97) { has_a = 1; }
                if (ac == 65) { has_A = 1; }
                if (ac == 105) { has_i = 1; }
                if (ac == 117) { has_u = 1; }
                if (ac == 108) { has_l = 1; }
                if (ac == 99) { has_c = 1; }
                ak = ak + 1;
            }
            if (has_n == 1) {
                vars_local_set(np3, nl3, dup_bytes((u64)"", 0), 0);
                map_set(sh:m_namerefs, np3, nl3, vp, vl);
                i = i + 1;
                continue;
            }
            ak = 0;
            while (ak < sb_len(attrs)) {
                vars_add_attr(np3, nl3, (u64)sb_byte(attrs, ak));
                ak = ak + 1;
            }
            if ((has_a == 1 || has_A == 1) && vl > 1 && byte_at(vp, 0) == 40 && byte_at(vp, vl - 1) == 41) {
                u64 elems = ub_new();
                u64 cur = sb_new();
                u64 m = 1;
                u64 has = 0;
                while (m < vl - 1) {
                    u8 c = byte_at(vp, m);
                    if (c == 32 || c == 9) {
                        if (has == 1) {
                            ub_push(elems, dup_bytes(sb_ptr(cur), sb_len(cur)));
                            ub_push(elems, sb_len(cur));
                            store_u64_at((u8*)cur, 1, 0);
                            has = 0;
                        }
                    } else {
                        sb_putc(cur, c);
                        has = 1;
                    }
                    m = m + 1;
                }
                if (has == 1) {
                    ub_push(elems, dup_bytes(sb_ptr(cur), sb_len(cur)));
                    ub_push(elems, sb_len(cur));
                }
                if (has_A == 1) {
                    u64 e2 = 0;
                    vars_local_set(np3, nl3, dup_bytes((u64)"", 0), 0);
                    while (e2 < ub_len(elems) / 2) {
                        u64 ep = ub_at(elems, e2 * 2);
                        u64 el = ub_at(elems, e2 * 2 + 1);
                        u64 eq2 = 18446744073709551615;
                        u64 k3 = 0;
                        while (k3 < el) {
                            if (byte_at(ep, k3) == 61) { eq2 = k3; break; }
                            k3 = k3 + 1;
                        }
                        if (eq2 != 18446744073709551615) {
                            assoc_set_elem(np3, nl3, ep, eq2, ep + eq2 + 1, el - eq2 - 1);
                        }
                        e2 = e2 + 1;
                    }
                } else {
                    vars_set_array(np3, nl3, elems);
                    if (1) {
                        vars_local_set(np3, nl3, dup_bytes((u64)"", 0), 0);
                    }
                }
                i = i + 1;
                continue;
            }
            if (has_i == 1) {
                u64 ob = sb_new();
                eval_arith_sb(ob, vp, vl);
                vp = dup_bytes(sb_ptr(ob), sb_len(ob));
                vl = sb_len(ob);
            }
            if (has_u == 1 || has_l == 1 || has_c == 1) {
                apply_var_attrs_sb(np3, nl3, vp, vl);
                vp = sh:aa_vptr;
                vl = sh:aa_vlen;
            }
            vars_local_set(np3, nl3, vp, vl);
        }
        i = i + 1;
    }
    return(0);
}

fn test_find_infix(u64 args, u64 off, u64 cnt, u8* op) -> i64 {
    i64 depth = 0;
    u64 i = 1;
    while (i < cnt) {
        u64 idx = off + i;
        if (arg_eq(args, idx, "(") == 1) { depth = depth + 1; }
        else if (arg_eq(args, idx, ")") == 1) { depth = depth - 1; }
        else if (depth == 0 && str_eq_lit(arg_ptr(args, idx), arg_len(args, idx), op) == 1) { return((i64)i); }
        i = i + 1;
    }
    return(-1);
}

fn test_expr(u64 args, u64 off, u64 cnt) -> i64 {
    i64 r = 1;
    i64 ii = 0;
    u64 idx = 0;
    if (cnt == 0) { return(1); }
    if (arg_eq(args, off, "!") == 1) {
        r = test_expr(args, off + 1, cnt - 1);
        if (r == 0) { return(1); }
        return(0);
    }
    ii = test_find_infix(args, off, cnt, "-o");
    if (ii >= 0) {
        if (test_expr(args, off, (u64)ii) == 0) { return(0); }
        if (test_expr(args, off + (u64)ii + 1, cnt - (u64)ii - 1) == 0) { return(0); }
        return(1);
    }
    ii = test_find_infix(args, off, cnt, "-a");
    if (ii >= 0) {
        if (test_expr(args, off, (u64)ii) != 0) { return(1); }
        if (test_expr(args, off + (u64)ii + 1, cnt - (u64)ii - 1) != 0) { return(1); }
        return(0);
    }
    if (arg_eq(args, off, "(") == 1) {
        i64 depth = 1;
        u64 end = 1;
        while (end < cnt && depth > 0) {
            if (arg_eq(args, off + end, "(") == 1) { depth = depth + 1; }
            else if (arg_eq(args, off + end, ")") == 1) { depth = depth - 1; }
            end = end + 1;
        }
        r = test_expr(args, off + 1, end - 2);
        if (end < cnt && arg_eq(args, off + end, "-a") == 1) {
            if (r != 0) { return(1); }
            if (test_expr(args, off + end + 1, cnt - end - 1) != 0) { return(1); }
            return(0);
        }
        if (end < cnt && arg_eq(args, off + end, "-o") == 1) {
            if (r == 0) { return(0); }
            if (test_expr(args, off + end + 1, cnt - end - 1) == 0) { return(0); }
            return(1);
        }
        return(r);
    }
    if (cnt == 1) {
        if (arg_len(args, off) == 0) { return(1); }
        return(0);
    }
    if (cnt == 2) {
        u64 op = arg_ptr(args, off);
        u64 oplen = arg_len(args, off);
        u64 ap = arg_ptr(args, off + 1);
        u64 al = arg_len(args, off + 1);
        if (str_eq_lit(op, oplen, "-o") == 1) {
            if (set_option_char_of(ap, al) == 0) { return(2); }
            if (sh:soc_char == 110) {
                if (sh:v_noexec == 1) { return(0); }
                return(1);
            }
            if (vars_get_opt(sh:soc_char) == 1) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, "-z") == 1 || str_eq_lit(op, oplen, "-n") == 1 || str_eq_lit(op, oplen, "-e") == 1 || str_eq_lit(op, oplen, "-f") == 1 || str_eq_lit(op, oplen, "-d") == 1 || str_eq_lit(op, oplen, "-h") == 1 || str_eq_lit(op, oplen, "-L") == 1 || str_eq_lit(op, oplen, "-s") == 1 || str_eq_lit(op, oplen, "-r") == 1 || str_eq_lit(op, oplen, "-w") == 1 || str_eq_lit(op, oplen, "-x") == 1 || str_eq_lit(op, oplen, "-b") == 1 || str_eq_lit(op, oplen, "-c") == 1 || str_eq_lit(op, oplen, "-p") == 1 || str_eq_lit(op, oplen, "-S") == 1 || str_eq_lit(op, oplen, "-u") == 1 || str_eq_lit(op, oplen, "-g") == 1 || str_eq_lit(op, oplen, "-k") == 1 || str_eq_lit(op, oplen, "-G") == 1 || str_eq_lit(op, oplen, "-O") == 1 || str_eq_lit(op, oplen, "-N") == 1 || str_eq_lit(op, oplen, "-t") == 1) {
            if (eval_cond_unary(op, oplen, ap, al) == 1) { return(0); }
            return(1);
        }
        eprint("test: unknown operator: ");
        eprint_n(op, oplen);
        eprint("\n");
        return(2);
    }
    if (cnt == 3) {
        u64 xp = arg_ptr(args, off);
        u64 xl = arg_len(args, off);
        u64 op = arg_ptr(args, off + 1);
        u64 oplen = arg_len(args, off + 1);
        u64 yp = arg_ptr(args, off + 2);
        u64 yl = arg_len(args, off + 2);
        if (str_eq_lit(op, oplen, "=") == 1 || str_eq_lit(op, oplen, "==") == 1) {
            if (xl == yl && (xl == 0 || memcmp((u8*)xp, (u8*)yp, xl) == 0)) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, "!=") == 1) {
            if (xl != yl || (xl != 0 && memcmp((u8*)xp, (u8*)yp, xl) != 0)) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, "<") == 1) {
            if (str_cmp_bytes(xp, xl, yp, yl) < 0) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, ">") == 1) {
            if (str_cmp_bytes(xp, xl, yp, yl) > 0) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, "-nt") == 1 || str_eq_lit(op, oplen, "-ot") == 1 || str_eq_lit(op, oplen, "-ef") == 1) {
            u64 ba = stat_buf(xp, xl, 1);
            u64 fa = sh:st_found;
            u64 bb = stat_buf(yp, yl, 1);
            u64 fb = sh:st_found;
            if (str_eq_lit(op, oplen, "-ef") == 1) {
                if (fa == 1 && fb == 1 && stat_u64_at(ba, 0) == stat_u64_at(bb, 0) && stat_u64_at(ba, 8) == stat_u64_at(bb, 8)) { return(0); }
                return(1);
            }
            if (str_eq_lit(op, oplen, "-nt") == 1) {
                if (fa == 1 && fb == 1) {
                    if (stat_u64_at(ba, 64) > stat_u64_at(bb, 64)) { return(0); }
                    return(1);
                }
                if (fa == 1 && fb == 0) { return(0); }
                return(1);
            }
            if (fa == 1 && fb == 1) {
                if (stat_u64_at(ba, 64) < stat_u64_at(bb, 64)) { return(0); }
                return(1);
            }
            if (fa == 0 && fb == 1) { return(0); }
            return(1);
        }
        if (str_eq_lit(op, oplen, "-eq") == 1 || str_eq_lit(op, oplen, "-ne") == 1 || str_eq_lit(op, oplen, "-gt") == 1 || str_eq_lit(op, oplen, "-ge") == 1 || str_eq_lit(op, oplen, "-lt") == 1 || str_eq_lit(op, oplen, "-le") == 1 || str_eq_lit(op, oplen, "-ge") == 1) {
            i64 xv = 0;
            i64 yv = 0;
            u64 xok = strict_i64(xp, xl);
            u64 yok = strict_i64(yp, yl);
            if (xok == 1) { xv = parse_i64_dec(xp, xl); }
            if (yok == 1) { yv = parse_i64_dec(yp, yl); }
            if (xok == 0 || yok == 0) { return(2); }
            if (str_eq_lit(op, oplen, "-eq") == 1) {
                if (xv == yv) { return(0); }
                return(1);
            }
            if (str_eq_lit(op, oplen, "-ne") == 1) {
                if (xv != yv) { return(0); }
                return(1);
            }
            if (str_eq_lit(op, oplen, "-gt") == 1) {
                if (xv > yv) { return(0); }
                return(1);
            }
            if (str_eq_lit(op, oplen, "-ge") == 1) {
                if (xv >= yv) { return(0); }
                return(1);
            }
            if (str_eq_lit(op, oplen, "-lt") == 1) {
                if (xv < yv) { return(0); }
                return(1);
            }
            if (xv <= yv) { return(0); }
            return(1);
        }
    }
    if (cnt >= 3) {
        idx = off + 1;
        if (arg_eq(args, idx, "-a") == 1) {
            if (test_expr(args, off, 1) == 0 && test_expr(args, off + 2, cnt - 2) == 0) { return(0); }
            return(1);
        }
        if (arg_eq(args, idx, "-o") == 1) {
            if (test_expr(args, off, 1) == 0 || test_expr(args, off + 2, cnt - 2) == 0) { return(0); }
            return(1);
        }
    }
    return(1);
}

fn builtin_test(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 off = 1;
    u64 cnt = na - 1;
    if (na > 0 && arg_eq(args, 0, "[") == 1) {
        if (na >= 1 && arg_eq(args, na - 1, "]") == 1) {
            cnt = na - 2;
        } else {
            eprint("[: missing ]\n");
            return(2);
        }
    }
    if (cnt == 0) { return(1); }
    return(test_expr(args, off, cnt));
}

fn is_shell_builtin_name(u64 p, u64 l) -> u64 {
    u8* names = (u8*)"cd,exit,export,unset,alias,unalias,source,.,eval,exec,builtin,set,shift,read,local,test,[,hash,type,umask,trap,wait,fg,bg,jobs,disown,return,break,continue,:,echo,true,false,printf,pwd,command,readonly,times,getopts,getopt,lem,pushd,popd,dirs,declare,typeset,shopt,mapfile,readarray,time,coproc,caller,ulimit,let,kill";
    u64 cur = sb_new();
    u64 k = 0;
    u64 nl = strlen(names);
    while (k <= nl) {
        if (k == nl || names[k] == 44) {
            if (sb_len(cur) == l && (l == 0 || memcmp((u8*)sb_ptr(cur), (u8*)p, l) == 0)) { return(1); }
            store_u64_at((u8*)cur, 1, 0);
        } else {
            sb_putc(cur, names[k]);
        }
        k = k + 1;
    }
    return(0);
}

// ---------- printf / time builtins ----------
fn pf_trim_range(u64 pptr, u64 plen) -> u64 {
    u64 a = 0;
    u64 b = plen;
    while (a < b && (byte_at(pptr, a) == 32 || byte_at(pptr, a) == 9 || byte_at(pptr, a) == 10 || byte_at(pptr, a) == 13)) { a = a + 1; }
    while (b > a && (byte_at(pptr, b - 1) == 32 || byte_at(pptr, b - 1) == 9 || byte_at(pptr, b - 1) == 10 || byte_at(pptr, b - 1) == 13)) { b = b - 1; }
    sh:pf_off = a;
    return(b - a);
}

fn pf_parse_mag(u64 pptr, u64 plen, u64 radix) -> u64 {
    u64 v = 0;
    u64 i = 0;
    u64 ok = 1;
    while (i < plen) {
        u8 c = byte_at(pptr, i);
        u64 d = 0;
        if (c >= 48 && c <= 57) { d = (u64)(c - 48); }
        else if (c >= 97 && c <= 102) { d = (u64)(c - 87); }
        else if (c >= 65 && c <= 70) { d = (u64)(c - 55); }
        else { ok = 0; break; }
        if (d >= radix) { ok = 0; break; }
        v = v * radix + d;
        i = i + 1;
    }
    if (ok == 0) { return(18446744073709551615); }
    return(v);
}

fn pf_parse_int(u64 pptr, u64 plen) -> i64 {
    u64 tl = pf_trim_range(pptr, plen);
    u64 s = pptr + sh:pf_off;
    u64 i = 0;
    u64 neg = 0;
    u64 mag = 0;
    if (tl == 0) { return(0); }
    if (byte_at(s, 0) == 34 || byte_at(s, 0) == 39) {
        if (tl > 1) { return((i64)byte_at(s, 1)); }
        return(0);
    }
    if (byte_at(s, 0) == 45) { neg = 1; i = 1; }
    else if (byte_at(s, 0) == 43) { i = 1; }
    if (tl - i >= 2 && byte_at(s, i) == 48 && (byte_at(s, i + 1) == 120 || byte_at(s, i + 1) == 88)) {
        mag = pf_parse_mag(s + i + 2, tl - i - 2, 16);
        if (mag == 18446744073709551615) { mag = 0; }
    } else if (tl - i > 1 && byte_at(s, i) == 48) {
        mag = pf_parse_mag(s + i + 1, tl - i - 1, 8);
        if (mag == 18446744073709551615) {
            mag = pf_parse_mag(s + i, tl - i, 10);
            if (mag == 18446744073709551615) { mag = 0; }
        }
    } else {
        mag = pf_parse_mag(s + i, tl - i, 10);
        if (mag == 18446744073709551615) { mag = 0; }
    }
    if (neg == 1) { return((i64)(0 - mag)); }
    return((i64)mag);
}

fn pf_parse_float(u64 pptr, u64 plen) -> f64 {
    u64 tl = pf_trim_range(pptr, plen);
    u64 s = pptr + sh:pf_off;
    f64 v = 0.0;
    u64 i = 0;
    u64 neg = 0;
    u64 frac_digits = 0;
    if (tl == 0) { return(0.0); }
    if (byte_at(s, 0) == 34 || byte_at(s, 0) == 39) {
        if (tl > 1) { return((f64)byte_at(s, 1)); }
        return(0.0);
    }
    if (str_eq_lit(s, tl, "inf") == 1 || str_eq_lit(s, tl, "Infinity") == 1) { return(1.0 / 0.0); }
    if (str_eq_lit(s, tl, "-inf") == 1 || str_eq_lit(s, tl, "-Infinity") == 1) { return(0.0 - 1.0 / 0.0); }
    if (str_eq_lit(s, tl, "nan") == 1 || str_eq_lit(s, tl, "NaN") == 1) { return(0.0 / 0.0); }
    if (byte_at(s, 0) == 45) { neg = 1; i = 1; }
    else if (byte_at(s, 0) == 43) { i = 1; }
    if (i >= tl || byte_at(s, i) < 48 || byte_at(s, i) > 57) {
        return((f64)pf_parse_int(pptr, plen));
    }
    while (i < tl && byte_at(s, i) >= 48 && byte_at(s, i) <= 57) {
        v = v * 10.0 + (f64)(byte_at(s, i) - 48);
        i = i + 1;
    }
    if (i < tl && byte_at(s, i) == 46) {
        i = i + 1;
        while (i < tl && byte_at(s, i) >= 48 && byte_at(s, i) <= 57) {
            v = v * 10.0 + (f64)(byte_at(s, i) - 48);
            frac_digits = frac_digits + 1;
            i = i + 1;
        }
        if (1) {
            f64 scale = 1.0;
            u64 k = 0;
            while (k < frac_digits) { scale = scale * 10.0; k = k + 1; }
            v = v / scale;
        }
    }
    if (i < tl && (byte_at(s, i) == 101 || byte_at(s, i) == 69)) {
        i64 ev = 0;
        u64 eneg = 0;
        u64 k = 0;
        i = i + 1;
        if (i < tl && byte_at(s, i) == 45) { eneg = 1; i = i + 1; }
        else if (i < tl && byte_at(s, i) == 43) { i = i + 1; }
        while (i < tl && byte_at(s, i) >= 48 && byte_at(s, i) <= 57) {
            ev = ev * 10 + (i64)(byte_at(s, i) - 48);
            i = i + 1;
        }
        while (k < (u64)ev) {
            if (eneg == 1) { v = v / 10.0; } else { v = v * 10.0; }
            k = k + 1;
        }
    }
    if (neg == 1) { v = 0.0 - v; }
    return(v);
}

fn pf_uint_base_sb(u64 sb, u64 val, u64 base, u64 upper) {
    u8 rev[32];
    u64 n = 0;
    u64 hd = (u64)"0123456789abcdef";
    u64 v = val;
    if (v == 0) {
        sb_putc(sb, 48);
        return;
    }
    while (v != 0) {
        u64 d = v % base;
        u8 c = byte_at(hd, d);
        if (upper == 1 && c >= 97 && c <= 102) { c = c - 32; }
        rev[n] = c;
        n = n + 1;
        v = v / base;
    }
    while (n > 0) {
        n = n - 1;
        sb_putc(sb, rev[n]);
    }
}

fn pf_pad_num(u64 outb, u64 signp, u64 signl, u64 prefp, u64 prefl, u64 bodyp, u64 bodyl, u64 left, u64 zeroflag, u64 width, u64 has_prec) {
    u64 total = signl + prefl + bodyl;
    u64 pad = 0;
    u64 k = 0;
    if (total >= width) {
        sb_putn(outb, signp, signl);
        sb_putn(outb, prefp, prefl);
        sb_putn(outb, bodyp, bodyl);
        return;
    }
    pad = width - total;
    if (left == 1) {
        sb_putn(outb, signp, signl);
        sb_putn(outb, prefp, prefl);
        sb_putn(outb, bodyp, bodyl);
        while (k < pad) { sb_putc(outb, 32); k = k + 1; }
        return;
    }
    if (zeroflag == 1 && has_prec == 0) {
        sb_putn(outb, signp, signl);
        sb_putn(outb, prefp, prefl);
        while (k < pad) { sb_putc(outb, 48); k = k + 1; }
        sb_putn(outb, bodyp, bodyl);
        return;
    }
    while (k < pad) { sb_putc(outb, 32); k = k + 1; }
    sb_putn(outb, signp, signl);
    sb_putn(outb, prefp, prefl);
    sb_putn(outb, bodyp, bodyl);
}

fn pf_fmt_int(u64 outb, i64 val, u64 base, u64 upper, u64 fl_plus, u64 fl_space, u64 width, u64 has_width, u64 prec, u64 has_prec) {
    u64 negative = 0;
    u64 abs = 0;
    u64 body = sb_new();
    u64 bodyl = 0;
    u64 signp = (u64)"";
    u64 signl = 0;
    u64 effprec = 1;
    u64 padded = sb_new();
    u64 k = 0;
    if (val < 0) {
        negative = 1;
        abs = (u64)(0 - val);
    } else {
        abs = (u64)val;
    }
    pf_uint_base_sb(body, abs, base, upper);
    if (has_prec == 1) { effprec = prec; }
    if (has_prec == 1 && effprec == 0 && abs == 0) {
        store_u64_at((u8*)body, 1, 0);
    }
    while (sb_len(body) > 0 && sb_len(body) < effprec) {
        sb_putc(padded, 48);
        sb_putc(padded, 0);
        store_u64_at((u8*)padded, 1, sb_len(padded) - 1);
        if (1) {
            u64 nb2 = sb_new();
            u64 m = 0;
            sb_putc(nb2, 48);
            while (m < sb_len(body)) {
                sb_putc(nb2, sb_byte(body, m));
                m = m + 1;
            }
            body = nb2;
        }
        k = k + 1;
        if (k > 1000) { break; }
    }
    bodyl = sb_len(body);
    if (negative == 1) {
        signp = (u64)"-";
        signl = 1;
    } else if (fl_plus == 1) {
        signp = (u64)"+";
        signl = 1;
    } else if (fl_space == 1) {
        signp = (u64)" ";
        signl = 1;
    }
    pf_pad_num(outb, signp, signl, (u64)"", 0, sb_ptr(body), bodyl, sh:pf_left, sh:pf_zero, width, has_prec);
}

fn pf_fmt_uint(u64 outb, u64 val, u64 base, u64 upper, u64 fl_alt, u64 width, u64 prec, u64 has_prec) {
    u64 body = sb_new();
    u64 effprec = 1;
    u64 prefp = (u64)"";
    u64 prefl = 0;
    u64 k = 0;
    pf_uint_base_sb(body, val, base, upper);
    if (has_prec == 1) { effprec = prec; }
    if (has_prec == 1 && effprec == 0 && val == 0) {
        store_u64_at((u8*)body, 1, 0);
    }
    while (sb_len(body) > 0 && sb_len(body) < effprec) {
        u64 nb2 = sb_new();
        u64 m = 0;
        sb_putc(nb2, 48);
        while (m < sb_len(body)) {
            sb_putc(nb2, sb_byte(body, m));
            m = m + 1;
        }
        body = nb2;
        k = k + 1;
        if (k > 1000) { break; }
    }
    if (fl_alt == 1 && val != 0) {
        if (base == 16 && upper == 1) { prefp = (u64)"0X"; prefl = 2; }
        else if (base == 16) { prefp = (u64)"0x"; prefl = 2; }
        else if (base == 8 && (sb_len(body) == 0 || sb_byte(body, 0) != 48)) { prefp = (u64)"0"; prefl = 1; }
    } else if (fl_alt == 1 && base == 8 && has_prec == 1 && effprec == 0) {
        prefp = (u64)"0";
        prefl = 1;
    }
    pf_pad_num(outb, (u64)"", 0, prefp, prefl, sb_ptr(body), sb_len(body), sh:pf_left, sh:pf_zero, width, has_prec);
}

fn pf_fmt_string(u64 outb, u64 pptr, u64 plen, u64 width, u64 prec, u64 has_prec) {
    u64 use_len = plen;
    u64 pad = 0;
    u64 k = 0;
    u64 clen = 0;
    u64 i = 0;
    if (has_prec == 1 && prec < use_len) { use_len = prec; }
    while (i < use_len) {
        if ((byte_at(sb_ptr(outb), 0) & 192) != 128) { clen = clen + 1; }
        i = i + 1;
    }
    if (clen < width) { pad = width - clen; }
    if (sh:pf_left == 1) {
        sb_putn(outb, pptr, use_len);
        while (k < pad) { sb_putc(outb, 32); k = k + 1; }
        return;
    }
    while (k < pad) { sb_putc(outb, 32); k = k + 1; }
    sb_putn(outb, pptr, use_len);
}


fn load_f64_bits(u8* base, u64 idx) -> f64 {
    f64* p*i = base + idx * 8;
    return(p);
}

fn store_f64_bits(u8* base, u64 idx, f64 v) {
    f64* p*o = base + idx * 8;
    p = v;
}


fn pf_fmt_float(u64 outb, f64 val, u64 fl_plus, u64 fl_space, u64 width, u64 prec, u64 has_prec) {
    u64 effprec = 6;
    u64 neg = 0;
    f64 abs = val;
    u64 body = sb_new();
    u64 signp = (u64)"";
    u64 signl = 0;
    u64 total = 0;
    u64 pad = 0;
    u64 k = 0;
    if (has_prec == 1) { effprec = prec; }
    neg = 0;
    if (val < 0.0) { neg = 1; abs = 0.0 - val; }
    if (1) {
        u8 vb[8];
        u64 bits = 0;
        u64 expo = 0;
        u64 mant = 0;
        store_f64_bits(vb*adr, 0, val);
        bits = load_u64_at(vb*adr, 0);
        expo = (bits >> 52) & 2047;
        mant = bits & 4503599627370495;
        sh:pf_isnan = 0;
        sh:pf_isinf = 0;
        if (expo == 2047 && mant != 0) { sh:pf_isnan = 1; }
        if (expo == 2047 && mant == 0) { sh:pf_isinf = 1; }
    }
    if (sh:pf_isnan == 1) {
        neg = 0;
        sb_puts(body, "nan");
        sh:pf_isnan = 1;
        sh:pf_isinf = 0;
    } else if (sh:pf_isinf == 1) {
        sb_puts(body, "inf");
        sh:pf_isinf = 1;
        sh:pf_isnan = 0;
    } else {
        sh:pf_isnan = 0;
        sh:pf_isinf = 0;
        if (1) {
            f64 pow10 = 1.0;
            f64 rounded = 0.0;
            f64 intpart = 0.0;
            f64 fracpart = 0.0;
            u64 m = 0;
            while (m < effprec) { pow10 = pow10 * 10.0; m = m + 1; }
            if (1) {
                f64 scaled = abs * pow10;
                u64 fl = (u64)scaled;
                f64 frac = scaled - (f64)fl;
                u64 up = 0;
                if (frac > 0.5) { up = 1; }
                else if (frac == 0.5 && (fl & 1) == 1) { up = 1; }
                if (up == 1) { fl = fl + 1; }
                rounded = (f64)fl;
            }
            intpart = rounded / pow10;
            intpart = (f64)(u64)intpart;
            fracpart = rounded - intpart * pow10;
            pf_uint_base_sb(body, (u64)intpart, 10, 0);
            if (effprec > 0) {
                u64 fv = (u64)fracpart;
                u64 digits_needed = effprec;
                u64 rev_used = 0;
                u8 fb[32];
                u64 fn2 = 0;
                sb_putc(body, 46);
                while (fn2 < effprec) {
                    fb[fn2] = 48;
                    fn2 = fn2 + 1;
                }
                fn2 = effprec;
                while (fv > 0 && fn2 > 0) {
                    fn2 = fn2 - 1;
                    fb[fn2] = 48 + (u8)(fv % 10);
                    fv = fv / 10;
                    rev_used = rev_used + 1;
                }
                rev_used = rev_used;
                digits_needed = digits_needed;
                if (1) {
                    u64 ek = 0;
                    while (ek < effprec) {
                        sb_putc(body, fb[ek]);
                        ek = ek + 1;
                    }
                }
            }
        }
    }
    if (neg == 1) {
        signp = (u64)"-";
        signl = 1;
    } else if (fl_plus == 1) {
        signp = (u64)"+";
        signl = 1;
    } else if (fl_space == 1) {
        signp = (u64)" ";
        signl = 1;
    }
    total = signl + sb_len(body);
    if (total < width) { pad = width - total; }
    if (sh:pf_left == 1) {
        sb_putn(outb, signp, signl);
        sb_putn(outb, sb_ptr(body), sb_len(body));
        while (k < pad) { sb_putc(outb, 32); k = k + 1; }
        return;
    }
    if (sh:pf_zero == 1 && sh:pf_isinf == 0 && sh:pf_isnan == 0) {
        sb_putn(outb, signp, signl);
        while (k < pad) { sb_putc(outb, 48); k = k + 1; }
        sb_putn(outb, sb_ptr(body), sb_len(body));
        return;
    }
    while (k < pad) { sb_putc(outb, 32); k = k + 1; }
    sb_putn(outb, signp, signl);
    sb_putn(outb, sb_ptr(body), sb_len(body));
}

fn pf_b_escapes(u64 outb, u64 pptr, u64 plen) {
    u8* s = (u8*)pptr;
    u64 i = 0;
    while (i < plen) {
        if (s[i] != 92) {
            sb_putc(outb, s[i]);
            i = i + 1;
            continue;
        }
        if (i + 1 >= plen) {
            sb_putc(outb, 92);
            break;
        }
        i = i + 1;
        u8 c = s[i];
        if (c == 110) { sb_putc(outb, 10); }
        else if (c == 116) { sb_putc(outb, 9); }
        else if (c == 114) { sb_putc(outb, 13); }
        else if (c == 92) { sb_putc(outb, 92); }
        else if (c == 97) { sb_putc(outb, 7); }
        else if (c == 98) { sb_putc(outb, 8); }
        else if (c == 102) { sb_putc(outb, 12); }
        else if (c == 118) { sb_putc(outb, 11); }
        else if (c >= 48 && c <= 55) {
            u64 val = (u64)(c - 48);
            u64 cnt = 1;
            while (cnt < 3 && i + 1 < plen && s[i + 1] >= 48 && s[i + 1] <= 55) {
                i = i + 1;
                val = val * 8 + (u64)(s[i] - 48);
                cnt = cnt + 1;
            }
            sb_putc(outb, (u8)(val & 255));
        } else if (c == 120 && i + 1 < plen && hex_val((i64)s[i + 1]) >= 0) {
            u64 val = 0;
            u64 cnt = 0;
            while (cnt < 2 && i + 1 < plen && hex_val((i64)s[i + 1]) >= 0) {
                i = i + 1;
                val = val * 16 + (u64)hex_val((i64)s[i]);
                cnt = cnt + 1;
            }
            sb_putc(outb, (u8)val);
        } else {
            sb_putc(outb, 92);
            sb_putc(outb, c);
        }
        i = i + 1;
    }
}

fn pf_shell_quote(u64 outb, u64 pptr, u64 plen) {
    u64 i = 0;
    if (plen == 0) {
        sb_puts(outb, "''");
        return;
    }
    while (i < plen) {
        u8 c = byte_at(pptr, i);
        if ((c >= 65 && c <= 90) || (c >= 97 && c <= 122) || (c >= 48 && c <= 57) || c == 95 || c == 45 || c == 46 || c == 47 || c == 58 || c == 44 || c == 64 || c == 37 || c == 43 || c == 61) {
            sb_putc(outb, c);
        } else if (c == 10) {
            sb_puts(outb, "\\n");
        } else if (c == 9) {
            sb_puts(outb, "\\t");
        } else if (c == 13) {
            sb_puts(outb, "\\r");
        } else {
            sb_putc(outb, 92);
            sb_putc(outb, c);
        }
        i = i + 1;
    }
}

fn pf_time_format(u64 outb, u64 fmtp, u64 fmtl, i64 epoch) {
    u64 days = 0;
    i64 secs = epoch;
    i64 rem = 0;
    u64 hour = 0;
    u64 min = 0;
    u64 sec = 0;
    u64 year = 0;
    u64 month = 0;
    u64 day = 0;
    u64 weekday = 0;
    u64 i = 0;
    u8 nb[24];
    if (secs >= 0) {
        days = (u64)(secs / 86400);
        rem = secs % 86400;
    } else {
        days = (u64)((secs - 86399) / 86400);
        rem = secs - (i64)days * 86400;
    }
    hour = (u64)(rem / 3600);
    min = (u64)((rem % 3600) / 60);
    sec = (u64)(rem % 60);
    weekday = (days + 4) % 7;
    if (1) {
        i64 z = (i64)days + 719468;
        i64 era = 0;
        u64 doe = 0;
        u64 yoe = 0;
        u64 y = 0;
        u64 doy = 0;
        u64 mp = 0;
        if (z >= 0) { era = z / 146097; } else { era = (z - 146096) / 146097; }
        doe = (u64)(z - era * 146097);
        yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        y = yoe + (u64)era * 400;
        doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        mp = (5 * doy + 2) / 153;
        day = doy - (153 * mp + 2) / 5 + 1;
        if (mp < 10) { month = mp + 3; } else { month = mp - 9; }
        if (month <= 2) { y = y + 1; }
        year = y;
    }
    while (i < fmtl) {
        u8 c = byte_at(fmtp, i);
        if (c != 37) {
            sb_putc(outb, c);
            i = i + 1;
            continue;
        }
        if (i + 1 >= fmtl) {
            sb_putc(outb, 37);
            break;
        }
        i = i + 1;
        c = byte_at(fmtp, i);
        if (c == 89) {
            utoa(year, nb*adr);
            sb_putn(outb, nb*adr, strlen(nb*adr));
        } else if (c == 121) {
            u64 yy = year % 100;
            if (yy < 10) { sb_putc(outb, 48); }
            utoa(yy, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 109) {
            if (month < 10) { sb_putc(outb, 48); }
            utoa(month, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 100) {
            if (day < 10) { sb_putc(outb, 48); }
            utoa(day, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 101) {
            if (day < 10) { sb_putc(outb, 32); }
            utoa(day, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 72) {
            if (hour < 10) { sb_putc(outb, 48); }
            utoa(hour, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 107) {
            u64 hh = hour % 12;
            if (hh == 0) { hh = 12; }
            if (hh < 10) { sb_putc(outb, 32); }
            utoa(hh, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 73) {
            u64 hh = hour % 12;
            if (hh == 0) { hh = 12; }
            if (hh < 10) { sb_putc(outb, 48); }
            utoa(hh, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 77) {
            if (min < 10) { sb_putc(outb, 48); }
            utoa(min, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 83) {
            if (sec < 10) { sb_putc(outb, 48); }
            utoa(sec, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 112) {
            if (hour < 12) { sb_puts(outb, "am"); } else { sb_puts(outb, "pm"); }
        } else if (c == 80) {
            if (hour < 12) { sb_puts(outb, "AM"); } else { sb_puts(outb, "PM"); }
        } else if (c == 37) {
            sb_putc(outb, 37);
        } else if (c == 98) {
            u64 names = (u64)"JanFebMarAprMayJunJulAugSepOctNovDec";
            u64 off = (month - 1) * 3;
            sb_putn(outb, names + off, 3);
        } else if (c == 66) {
            u64 names = (u64)"JanuaryFebruaryMarchAprilMayJuneJulyAugustSeptemberOctoberNovemberDecember";
            u64 off = 0;
            u64 m2 = 1;
            while (m2 < month) {
                u64 nl2 = 0;
                while (byte_at(names, off + nl2) != 0 && manually_is_month_start(names, off + nl2) == 0) { nl2 = nl2 + 1; }
                off = off + nl2;
                m2 = m2 + 1;
            }
            while (byte_at(names, off) != 0 && manually_is_month_start(names, off) == 0) {
                sb_putc(outb, byte_at(names, off));
                off = off + 1;
            }
        } else if (c == 97) {
            u64 names = (u64)"SunMonTueWedThuFriSat";
            sb_putn(outb, names + weekday * 3, 3);
        } else if (c == 65) {
            u64 names = (u64)"SundayMondayTuesdayWednesdayThursdayFridaySaturday";
            u64 off = 0;
            u64 d2 = 0;
            while (d2 < weekday) {
                while (byte_at(names, off) != 0) {
                    off = off + 1;
                    if (manually_is_month_start(names, off - 1) == 1 && byte_at(names, off - 1) >= 65 && byte_at(names, off - 1) <= 90) {
                        break;
                    }
                }
                d2 = d2 + 1;
            }
            while (byte_at(names, off) != 0) {
                sb_putc(outb, byte_at(names, off));
                off = off + 1;
                if (off > weekday * 20) { break; }
            }
        } else if (c == 119) {
            sb_putc(outb, 48 + (u8)weekday);
        } else if (c == 106) {
            u64 leap = 0;
            u64 yday = 0;
            u64 m2 = 1;
            u64 mdays = (u64)"31,28,31,30,31,30,31,31,30,31,30,31";
            u64 cur = sb_new();
            u64 kk = 0;
            u64 ml = strlen((u8*)mdays);
            if ((year % 4 == 0 && year % 100 != 0) || year % 400 == 0) { leap = 1; }
            while (kk <= ml) {
                if (kk == ml || byte_at(mdays, kk) == 44) {
                    u64 dv = parse_usize_dec(sb_ptr(cur), sb_len(cur));
                    if (m2 == 2 && leap == 1) { dv = dv + 1; }
                    if (m2 < month) { yday = yday + dv; }
                    store_u64_at((u8*)cur, 1, 0);
                    m2 = m2 + 1;
                } else {
                    sb_putc(cur, byte_at(mdays, kk));
                }
                kk = kk + 1;
            }
            yday = yday + day;
            if (yday < 100) { sb_putc(outb, 48); }
            if (yday < 10) { sb_putc(outb, 48); }
            utoa(yday, nb*adr);
            sb_puts(outb, nb*adr);
        } else if (c == 85 || c == 117 || c == 86 || c == 71) {
            sb_putc(outb, 48);
            sb_putc(outb, 48);
        } else if (c == 70) {
            sb_puts(outb, "%F");
        } else if (c == 84) {
            sb_puts(outb, "%T");
        } else if (c == 78) {
            sb_putc(outb, 10);
        } else if (c == 116) {
            sb_putc(outb, 9);
        } else {
            sb_putc(outb, 37);
            sb_putc(outb, c);
        }
        i = i + 1;
    }
}

fn manually_is_month_start(u64 p, u64 idx) -> u64 {
    return(0);
}

fn builtin_printf(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 idx = 1;
    u64 targetp = 0;
    u64 targetl = 0;
    u64 have_target = 0;
    u64 fmtp = 0;
    u64 fmtl = 0;
    u64 output = sb_new();
    u64 arg_idx = 0;
    u64 nargs = 0;
    if (na > 1 && arg_eq(args, 1, "-v") == 1) {
        have_target = 1;
        if (na > 2) {
            targetp = arg_ptr(args, 2);
            targetl = arg_len(args, 2);
        }
        idx = 3;
    }
    if (idx >= na) {
        eprint("printf: usage: printf [-v var] format [arguments...]\n");
        return(1);
    }
    fmtp = arg_ptr(args, idx);
    fmtl = arg_len(args, idx);
    nargs = na - idx - 1;
    while (1) {
        u64 start_idx = arg_idx;
        u64 i = 0;
        while (i < fmtl) {
            u8 c = byte_at(fmtp, i);
            if (c == 37) {
                u64 raw = sb_new();
                u64 fl_left = 0;
                u64 fl_plus = 0;
                u64 fl_space = 0;
                u64 fl_alt = 0;
                u64 fl_zero = 0;
                u64 width = 0;
                u64 has_width = 0;
                u64 prec = 0;
                u64 has_prec = 0;
                u64 conv = 0;
                sb_putc(raw, 37);
                i = i + 1;
                while (i < fmtl) {
                    u8 fc = byte_at(fmtp, i);
                    if (fc == 45) { fl_left = 1; }
                    else if (fc == 43) { fl_plus = 1; }
                    else if (fc == 32) { fl_space = 1; }
                    else if (fc == 35) { fl_alt = 1; }
                    else if (fc == 48) { fl_zero = 1; }
                    else { break; }
                    sb_putc(raw, fc);
                    i = i + 1;
                }
                if (i < fmtl && byte_at(fmtp, i) == 42) {
                    i64 wv = 0;
                    sb_putc(raw, 42);
                    i = i + 1;
                    if (arg_idx < nargs) {
                        wv = pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    arg_idx = arg_idx + 1;
                    if (wv < 0) {
                        fl_left = 1;
                        width = (u64)(0 - wv);
                    } else {
                        width = (u64)wv;
                    }
                    has_width = 1;
                } else {
                    while (i < fmtl && byte_at(fmtp, i) >= 48 && byte_at(fmtp, i) <= 57) {
                        width = width * 10 + (u64)(byte_at(fmtp, i) - 48);
                        sb_putc(raw, byte_at(fmtp, i));
                        has_width = 1;
                        i = i + 1;
                    }
                }
                if (i < fmtl && byte_at(fmtp, i) == 46) {
                    has_prec = 1;
                    sb_putc(raw, 46);
                    i = i + 1;
                    if (i < fmtl && byte_at(fmtp, i) == 42) {
                        i64 pv = 0;
                        sb_putc(raw, 42);
                        i = i + 1;
                        if (arg_idx < nargs) {
                            pv = pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                        }
                        arg_idx = arg_idx + 1;
                        if (pv < 0) { has_prec = 0; } else { prec = (u64)pv; }
                    } else {
                        prec = 0;
                        while (i < fmtl && byte_at(fmtp, i) >= 48 && byte_at(fmtp, i) <= 57) {
                            prec = prec * 10 + (u64)(byte_at(fmtp, i) - 48);
                            sb_putc(raw, byte_at(fmtp, i));
                            i = i + 1;
                        }
                    }
                }
                sh:pf_left = fl_left;
                sh:pf_zero = fl_zero;
                if (i >= fmtl) {
                    sb_putn(output, sb_ptr(raw), sb_len(raw));
                    break;
                }
                conv = byte_at(fmtp, i);
                i = i + 1;
                if (conv == 40) {
                    u64 tf = sb_new();
                    u64 closed = 0;
                    while (i < fmtl) {
                        u8 tc = byte_at(fmtp, i);
                        i = i + 1;
                        if (tc == 41) { closed = 1; break; }
                        sb_putc(tf, tc);
                    }
                    if (closed == 0 || i >= fmtl || byte_at(fmtp, i) != 84) {
                        sb_puts(output, "%(");
                        sb_putn(output, sb_ptr(tf), sb_len(tf));
                        if (closed == 1) { }
                        continue;
                    }
                    i = i + 1;
                    if (1) {
                        u64 tp[2];
                        i64 epoch = 0;
                        u64 have_epoch = 0;
                        u64 formatted = sb_new();
                        if (arg_idx < nargs) {
                            epoch = pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                            have_epoch = 1;
                        }
                        if (have_epoch == 0 || epoch == 0 - 1) {
                            sys_clock_gettime(0, tp*adr);
                            epoch = (i64)load_u64_at((u8*)tp*adr, 0);
                        }
                        pf_time_format(formatted, sb_ptr(tf), sb_len(tf), epoch);
                        pf_fmt_string(output, sb_ptr(formatted), sb_len(formatted), width, prec, has_prec);
                    }
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 115) {
                    u64 ap = dup_bytes((u64)"", 0);
                    u64 al2 = 0;
                    if (arg_idx < nargs) {
                        ap = arg_ptr(args, idx + 1 + arg_idx);
                        al2 = arg_len(args, idx + 1 + arg_idx);
                    }
                    pf_fmt_string(output, ap, al2, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 100 || conv == 105) {
                    i64 v = 0;
                    if (arg_idx < nargs) {
                        v = pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_int(output, v, 10, 0, fl_plus, fl_space, width, has_width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 117) {
                    u64 v = 0;
                    if (arg_idx < nargs) {
                        v = (u64)pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_uint(output, v, 10, 0, fl_alt, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 120) {
                    u64 v = 0;
                    if (arg_idx < nargs) {
                        v = (u64)pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_uint(output, v, 16, 0, fl_alt, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 88) {
                    u64 v = 0;
                    if (arg_idx < nargs) {
                        v = (u64)pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_uint(output, v, 16, 1, fl_alt, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 111) {
                    u64 v = 0;
                    if (arg_idx < nargs) {
                        v = (u64)pf_parse_int(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_uint(output, v, 8, 0, fl_alt, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 102 || conv == 70) {
                    f64 v = 0.0;
                    if (arg_idx < nargs) {
                        v = pf_parse_float(arg_ptr(args, idx + 1 + arg_idx), arg_len(args, idx + 1 + arg_idx));
                    }
                    pf_fmt_float(output, v, fl_plus, fl_space, width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 99) {
                    u64 ap = dup_bytes((u64)"", 0);
                    u64 al2 = 0;
                    if (arg_idx < nargs) {
                        ap = arg_ptr(args, idx + 1 + arg_idx);
                        al2 = arg_len(args, idx + 1 + arg_idx);
                    }
                    pf_fmt_string(output, ap, al2, width, 1, 1);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 98) {
                    u64 ap = dup_bytes((u64)"", 0);
                    u64 al2 = 0;
                    u64 decoded = sb_new();
                    if (arg_idx < nargs) {
                        ap = arg_ptr(args, idx + 1 + arg_idx);
                        al2 = arg_len(args, idx + 1 + arg_idx);
                    }
                    pf_b_escapes(decoded, ap, al2);
                    pf_fmt_string(output, sb_ptr(decoded), sb_len(decoded), width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 113) {
                    u64 ap = dup_bytes((u64)"", 0);
                    u64 al2 = 0;
                    u64 quoted = sb_new();
                    if (arg_idx < nargs) {
                        ap = arg_ptr(args, idx + 1 + arg_idx);
                        al2 = arg_len(args, idx + 1 + arg_idx);
                    }
                    pf_shell_quote(quoted, ap, al2);
                    pf_fmt_string(output, sb_ptr(quoted), sb_len(quoted), width, prec, has_prec);
                    arg_idx = arg_idx + 1;
                    continue;
                }
                if (conv == 37) {
                    sb_putc(output, 37);
                    continue;
                }
                sb_putn(output, sb_ptr(raw), sb_len(raw));
                sb_putc(output, (u8)conv);
                continue;
            }
            if (c == 92) {
                if (i + 1 >= fmtl) {
                    sb_putc(output, 92);
                    break;
                }
                i = i + 1;
                c = byte_at(fmtp, i);
                if (c == 110) { sb_putc(output, 10); }
                else if (c == 116) { sb_putc(output, 9); }
                else if (c == 114) { sb_putc(output, 13); }
                else if (c == 92) { sb_putc(output, 92); }
                else if (c == 97) { sb_putc(output, 7); }
                else if (c == 98) { sb_putc(output, 8); }
                else if (c == 102) { sb_putc(output, 12); }
                else if (c == 118) { sb_putc(output, 11); }
                else if (c == 48) {
                    u64 val = 0;
                    u64 cnt = 0;
                    while (cnt < 3 && i + 1 < fmtl && byte_at(fmtp, i + 1) >= 48 && byte_at(fmtp, i + 1) <= 55) {
                        i = i + 1;
                        val = val * 8 + (u64)(byte_at(fmtp, i) - 48);
                        cnt = cnt + 1;
                    }
                    sb_putc(output, (u8)(val & 255));
                } else if (c == 120) {
                    u64 cnt = 0;
                    u64 val = 0;
                    u64 okh = 0;
                    while (cnt < 2 && i + 1 < fmtl && hex_val((i64)byte_at(fmtp, i + 1)) >= 0) {
                        i = i + 1;
                        val = val * 16 + (u64)hex_val((i64)byte_at(fmtp, i));
                        cnt = cnt + 1;
                        okh = 1;
                    }
                    if (okh == 1) {
                        sb_putc(output, (u8)val);
                    } else {
                        sb_putc(output, 92);
                        sb_putc(output, 120);
                    }
                } else if (c >= 49 && c <= 55) {
                    u64 val = (u64)(c - 48);
                    u64 cnt = 1;
                    while (cnt < 3 && i + 1 < fmtl && byte_at(fmtp, i + 1) >= 48 && byte_at(fmtp, i + 1) <= 55) {
                        i = i + 1;
                        val = val * 8 + (u64)(byte_at(fmtp, i) - 48);
                        cnt = cnt + 1;
                    }
                    sb_putc(output, (u8)(val & 255));
                } else {
                    sb_putc(output, 92);
                    sb_putc(output, c);
                }
                i = i + 1;
                continue;
            }
            sb_putc(output, c);
            i = i + 1;
        }
        if (arg_idx == start_idx || arg_idx >= nargs) { break; }
    }
    if (have_target == 1) {
        vars_set(targetp, targetl, sb_ptr(output), sb_len(output), 0);
    } else {
        out_write((u8*)sb_ptr(output), sb_len(output));
    }
    return(0);
}

fn builtin_time(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 tp0[2];
    u64 tp1[2];
    i64 code = 0;
    u64 line = sb_new();
    u64 i = 1;
    u8 nb[24];
    u64 sec0 = 0;
    u64 nsec0 = 0;
    u64 sec1 = 0;
    u64 nsec1 = 0;
    u64 total_ms = 0;
    u64 mins = 0;
    u64 rem_ms = 0;
    u64 secs = 0;
    u64 ms = 0;
    sys_clock_gettime(1, tp0*adr);
    sec0 = load_u64_at((u8*)tp0*adr, 0);
    nsec0 = load_u64_at((u8*)tp0*adr, 1);
    if (na > 1) {
        while (i < na) {
            if (i > 1) { sb_putc(line, 32); }
            sb_putn(line, arg_ptr(args, i), arg_len(args, i));
            i = i + 1;
        }
        code = (i64)execute_script_text(sb_ptr(line), sb_len(line));
    }
    sys_clock_gettime(1, tp1*adr);
    sec1 = load_u64_at((u8*)tp1*adr, 0);
    nsec1 = load_u64_at((u8*)tp1*adr, 1);
    if (sec1 >= sec0) {
        total_ms = (sec1 - sec0) * 1000 + (nsec1 + 999999 - nsec0) / 1000000;
        if (nsec1 < nsec0) {
            total_ms = (sec1 - sec0 - 1) * 1000 + (nsec1 + 1000000000 - nsec0) / 1000000;
        }
    }
    mins = total_ms / 60000;
    rem_ms = total_ms % 60000;
    secs = rem_ms / 1000;
    ms = rem_ms % 1000;
    eprint("\nreal\t");
    utoa(mins, nb*adr);
    eprint(nb*adr);
    eprint("m");
    if (secs < 10) { eprint("0"); }
    utoa(secs, nb*adr);
    eprint(nb*adr);
    eprint(".");
    if (ms < 100) { eprint("0"); }
    if (ms < 10) { eprint("0"); }
    utoa(ms, nb*adr);
    eprint(nb*adr);
    eprint("s\n");
    return(code);
}

// ---------- read builtin, job table, traps ----------
fn jobs_tab_init() {
    if (sh:jobtab == 0) {
        sh:jobtab = ub_new();
        sh:job_next = 1;
    }
}

fn jobs_add2(u64 pgid, u64 pids_ub, u64 cmdp, u64 cmdlen) -> u64 {
    u64 id = 0;
    jobs_tab_init();
    id = sh:job_next;
    sh:job_next = id + 1;
    ub_push(sh:jobtab, id);
    ub_push(sh:jobtab, pgid);
    ub_push(sh:jobtab, pids_ub);
    ub_push(sh:jobtab, dup_bytes(cmdp, cmdlen));
    ub_push(sh:jobtab, cmdlen);
    ub_push(sh:jobtab, 0);
    ub_push(sh:jobtab, 0);
    ub_push(sh:jobtab, 0);
    return(id);
}

fn args_join_from(u64 args, u64 start) -> u64 {
    u64 sb = sb_new();
    u64 i = start;
    while (i < argc_of(args)) {
        if (i > start) { sb_putc(sb, 32); }
        sb_putn(sb, arg_ptr(args, i), arg_len(args, i));
        i = i + 1;
    }
    return(sb);
}

fn jobs_find_slot(u64 id) -> i64 {
    u64 i = 0;
    jobs_tab_init();
    while (i < ub_len(sh:jobtab) / 8) {
        if (ub_at(sh:jobtab, i * 8) == id) { return((i64)i); }
        i = i + 1;
    }
    return(-1);
}

fn jobs_remove_slot(u64 slot) {
    u64 total = ub_len(sh:jobtab) / 8;
    u64 i = slot;
    u64 base = load_u64_at((u8*)sh:jobtab, 0);
    while (i + 1 < total) {
        u64 k = 0;
        while (k < 8) {
            store_u64_at((u8*)base, (i * 8 + k), load_u64_at((u8*)base, (i + 1) * 8 + k));
            k = k + 1;
        }
        i = i + 1;
    }
    store_u64_at((u8*)sh:jobtab, 1, (total - 1) * 8);
}

fn jobs_poll_all() {
    u64 i = 0;
    jobs_tab_init();
    while (i < ub_len(sh:jobtab) / 8) {
        u64 done = ub_at(sh:jobtab, i * 8 + 5);
        u64 pids = ub_at(sh:jobtab, i * 8 + 2);
        u64 all_done = 1;
        u64 any_stopped = 0;
        u64 last_status = 0;
        u64 pi = 0;
        if (done == 0) {
            while (pi < ub_len(pids)) {
                u64 pid = ub_at(pids, pi);
                u32 status = 0;
                u64 pid_done = 0;
                while (pid_done == 0) {
                    u64 r = sys_wait4(pid, status*adr, 3, 0);
                    if (syscall_error(r) == 1) {
                        u64 e = 0 - r;
                        if (e == 4) { continue; }
                        if (e == 10) { pid_done = 1; break; }
                        all_done = 0;
                        pid_done = 1;
                        break;
                    }
                    if (r == 0) {
                        all_done = 0;
                        pid_done = 1;
                        break;
                    }
                    if ((u64)status == 65535) { continue; }
                    if ((status & 127) == 0) {
                        last_status = (u64)((status >> 8) & 255);
                    } else if ((status & 255) == 127) {
                        any_stopped = 1;
                        last_status = 128 + (u64)((status >> 8) & 255);
                    } else {
                        last_status = 128 + (u64)(status & 127);
                    }
                    pid_done = 1;
                }
                pi = pi + 1;
            }
            if (any_stopped == 1) {
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), i * 8 + 6, 1);
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), i * 8 + 7, last_status);
            } else if (all_done == 1) {
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), i * 8 + 5, 1);
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), i * 8 + 6, 0);
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), i * 8 + 7, last_status);
            }
        }
        i = i + 1;
    }
}

fn jobs_max_id() -> u64 {
    u64 i = 0;
    u64 mx = 0;
    jobs_tab_init();
    while (i < ub_len(sh:jobtab) / 8) {
        if (ub_at(sh:jobtab, i * 8) > mx) { mx = ub_at(sh:jobtab, i * 8); }
        i = i + 1;
    }
    return(mx);
}

fn jobs_min_id() -> u64 {
    u64 i = 0;
    u64 mn = 0;
    jobs_tab_init();
    while (i < ub_len(sh:jobtab) / 8) {
        u64 id = ub_at(sh:jobtab, i * 8);
        if (mn == 0 || id < mn) { mn = id; }
        i = i + 1;
    }
    return(mn);
}

fn job_spec_id(u64 args, u64 idx, u64 dflt_max) -> u64 {
    u64 id = 0;
    if (idx >= argc_of(args)) {
        if (dflt_max == 1) { return(jobs_max_id()); }
        return(0);
    }
    id = id;
    if (arg_len(args, idx) > 0 && byte_at(arg_ptr(args, idx), 0) == 37) {
        if (arg_len(args, idx) > 1 && is_all_digits(arg_ptr(args, idx) + 1, arg_len(args, idx) - 1) == 1) {
            return(parse_usize_dec(arg_ptr(args, idx) + 1, arg_len(args, idx) - 1));
        }
        return(0);
    }
    if (is_all_digits(arg_ptr(args, idx), arg_len(args, idx)) == 1) {
        return(parse_usize_dec(arg_ptr(args, idx), arg_len(args, idx)));
    }
    return(0);
}

fn builtin_jobs() -> i64 {
    u64 i = 0;
    jobs_tab_init();
    jobs_poll_all();
    while (i < ub_len(sh:jobtab) / 8) {
        if (ub_at(sh:jobtab, i * 8 + 5) == 1) {
            jobs_remove_slot(i);
        } else {
            i = i + 1;
        }
    }
    i = 0;
    while (i < ub_len(sh:jobtab) / 8) {
        u8 nb[24];
        out_char(91);
        utoa(ub_at(sh:jobtab, i * 8), nb*adr);
        out_str(nb*adr);
        out_str("] ");
        if (ub_at(sh:jobtab, i * 8 + 6) == 1) { out_str("Stopped"); }
        else if (ub_at(sh:jobtab, i * 8 + 5) == 1) { out_str("Done"); }
        else { out_str("Running"); }
        out_char(32);
        out_write((u8*)ub_at(sh:jobtab, i * 8 + 3), ub_at(sh:jobtab, i * 8 + 4));
        out_char(10);
        i = i + 1;
    }
    return(0);
}

fn builtin_disown(u64 args) -> i64 {
    u64 na = argc_of(args);
    i64 slot = -1;
    jobs_tab_init();
    if (na == 1) {
        slot = jobs_find_slot(jobs_max_id());
    } else if (arg_eq(args, 1, "-a") == 1) {
        sh:jobtab = ub_new();
        return(0);
    } else {
        slot = jobs_find_slot(job_spec_id(args, 1, 0));
    }
    if (slot >= 0) { jobs_remove_slot((u64)slot); }
    return(0);
}

fn wait_raw_blocking(u64 pid, u64 opts) -> u64 {
    u32 status = 0;
    sh:wr_kind = 0;
    sh:wr_code = 0;
    while (1) {
        u64 r = sys_wait4(pid, status*adr, opts, 0);
        if (syscall_error(r) == 1) {
            u64 e = 0 - r;
            if (e == 4) { run_pending_traps(); continue; }
            sh:wr_kind = 0;
            sh:wr_code = e;
            return(0);
        }
        if (r == 0) {
            sh:wr_kind = 0;
            return(0);
        }
        if ((u64)status == 65535) { continue; }
        if ((status & 127) == 0) {
            sh:wr_kind = 1;
            sh:wr_code = (u64)((status >> 8) & 255);
            return(1);
        }
        if ((status & 255) == 127) {
            sh:wr_kind = 3;
            sh:wr_code = 128 + (u64)((status >> 8) & 255);
            return(1);
        }
        sh:wr_kind = 2;
        sh:wr_code = 128 + (u64)(status & 127);
        return(1);
    }
}

fn nanosleep_ms(u64 ms) {
    u64 tp[2];
    tp[0] = ms / 1000;
    tp[1] = (ms % 1000) * 1000000;
    sys_nanosleep(tp*adr, 0);
}

fn builtin_wait(u64 args) -> i64 {
    u64 na = argc_of(args);
    if (na == 1) {
        i64 last = 0;
        jobs_poll_all();
        if (1) {
            u64 i = 0;
            u64 mx = 0;
            jobs_tab_init();
            while (i < ub_len(sh:jobtab) / 8) {
                if (ub_at(sh:jobtab, i * 8 + 5) == 1 && ub_at(sh:jobtab, i * 8) >= mx) {
                    mx = ub_at(sh:jobtab, i * 8);
                    last = (i64)ub_at(sh:jobtab, i * 8 + 7);
                }
                i = i + 1;
            }
        }
        while (1) {
            u32 status = 0;
            u64 r = sys_wait4(18446744073709551615, status*adr, 1, 0);
            u64 any_alive = 0;
            u64 i = 0;
            if (syscall_error(r) == 1) {
                u64 e = 0 - r;
                if (e == 4) { continue; }
                break;
            }
            if (r == 0) {
                jobs_poll_all();
                i = 0;
                jobs_tab_init();
                while (i < ub_len(sh:jobtab) / 8) {
                    if (ub_at(sh:jobtab, i * 8 + 5) == 0) { any_alive = 1; }
                    i = i + 1;
                }
                if (any_alive == 0) { break; }
                nanosleep_ms(5);
                continue;
            }
            if ((status & 127) == 0) { last = (i64)((status >> 8) & 255); }
            else if ((status & 255) == 127) { last = 128 + (i64)((status >> 8) & 255); }
            else { last = 128 + (i64)(status & 127); }
        }
        return(last);
    }
    if (1) {
        u64 specp = arg_ptr(args, 1);
        u64 specl = arg_len(args, 1);
        if (specl > 1 && byte_at(specp, 0) == 37 && is_all_digits(specp + 1, specl - 1) == 1) {
            u64 id = parse_usize_dec(specp + 1, specl - 1);
            i64 slot = jobs_find_slot(id);
            jobs_poll_all();
            slot = jobs_find_slot(id);
            if (slot >= 0) {
                u64 base = load_u64_at((u8*)sh:jobtab, 0);
                if (ub_at(sh:jobtab, (u64)slot * 8 + 5) == 1) {
                    i64 st = (i64)ub_at(sh:jobtab, (u64)slot * 8 + 7);
                    jobs_remove_slot((u64)slot);
                    return(st);
                }
                if (wait_raw_blocking(ub_at(sh:jobtab, (u64)slot * 8 + 1), 0) == 1) {
                    i64 st = (i64)sh:wr_code;
                    store_u64_at((u8*)base, (u64)slot * 8 + 5, 1);
                    store_u64_at((u8*)base, (u64)slot * 8 + 7, (u64)st);
                    return(st);
                }
                return(0);
            }
            return(0);
        }
        if (strict_i64(specp, specl) == 1) {
            i64 pidv = parse_i64_dec(specp, specl);
            if (pidv > 0) {
                u64 i = 0;
                jobs_poll_all();
                jobs_tab_init();
                while (i < ub_len(sh:jobtab) / 8) {
                    u64 pids = ub_at(sh:jobtab, i * 8 + 2);
                    u64 pi = 0;
                    while (pi < ub_len(pids)) {
                        if (ub_at(pids, pi) == (u64)pidv && ub_at(sh:jobtab, i * 8 + 5) == 1) {
                            i64 st = (i64)ub_at(sh:jobtab, i * 8 + 7);
                            jobs_remove_slot(i);
                            return(st);
                        }
                        pi = pi + 1;
                    }
                    i = i + 1;
                }
                if (wait_raw_blocking((u64)pidv, 0) == 1) {
                    return((i64)sh:wr_code);
                }
                return(0);
            }
            if (pidv == 0 - 1) {
                u64 sub = ub_new();
                ub_push(sub, dup_bytes(arg_ptr(args, 0), arg_len(args, 0)));
                ub_push(sub, arg_len(args, 0));
                return(builtin_wait(sub));
            }
        }
    }
    return(0);
}

fn builtin_fg(u64 args) -> i64 {
    u64 id = job_spec_id(args, 1, 1);
    i64 slot = jobs_find_slot(id);
    u64 pgid = 0;
    u64 cmdp = 0;
    u64 cmdl = 0;
    if (slot >= 0 && ub_at(sh:jobtab, (u64)slot * 8 + 5) == 1) {
        i64 st = (i64)ub_at(sh:jobtab, (u64)slot * 8 + 7);
        jobs_remove_slot((u64)slot);
        return(st);
    }
    if (slot < 0) {
        eprint("fg: ");
        if (argc_of(args) > 1) {
            eprint_n(arg_ptr(args, 1), arg_len(args, 1));
        } else {
            eprint("current");
        }
        eprint(": no such job\n");
        return(1);
    }
    pgid = ub_at(sh:jobtab, (u64)slot * 8 + 1);
    cmdp = ub_at(sh:jobtab, (u64)slot * 8 + 3);
    cmdl = ub_at(sh:jobtab, (u64)slot * 8 + 4);
    out_write((u8*)cmdp, cmdl);
    out_char(10);
    out_flush();
    jobctl_give_term(pgid);
    sys_kill(pgid, 18);
    if (wait_raw_blocking(pgid, 2) == 1) {
        u64 wcode = sh:wr_code;
        u64 wkind = sh:wr_kind;
        jobctl_reclaim();
        slot = jobs_find_slot(id);
        if (wkind == 3) {
            if (slot >= 0) {
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), (u64)slot * 8 + 6, 1);
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), (u64)slot * 8 + 7, wcode);
            }
            if (sh:jobctl_on == 1) {
                u8 nb[24];
                out_char(91);
                utoa(id, nb*adr);
                out_str(nb*adr);
                out_str("] Stopped ");
                out_write((u8*)cmdp, cmdl);
                out_char(10);
                out_flush();
            }
            return(0);
        }
        if (slot >= 0) { jobs_remove_slot((u64)slot); }
        return((i64)wcode);
    }
    jobctl_reclaim();
    return(0);
}

fn builtin_bg(u64 args) -> i64 {
    u64 id = job_spec_id(args, 1, 1);
    i64 slot = jobs_find_slot(id);
    if (slot < 0) {
        eprint("bg: no such job\n");
        return(1);
    }
    store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), (u64)slot * 8 + 6, 0);
    sys_kill(ub_at(sh:jobtab, (u64)slot * 8 + 1), 18);
    return(0);
}

fn get_trap_command2(u64 p, u64 l) -> u64 {
    if (map_get(sh:m_traps, p, l) == 0) {
        sh:trap_cmdp = 0;
        sh:trap_cmdl = 0;
        return(0);
    }
    sh:trap_cmdp = dup_bytes(sh:gm_vptr, sh:gm_vlen);
    sh:trap_cmdl = sh:gm_vlen;
    return(1);
}

fn run_trap_command(u64 p, u64 l) {
    u64 saved = sh:v_status;
    if (get_trap_command2(p, l) == 0) { return; }
    execute_script_text(sh:trap_cmdp, sh:trap_cmdl);
    sh:v_status = saved;
}

fn run_hook_trap2(u64 p, u64 l, u64 which) {
    u64 saved = sh:v_status;
    u64 cmdp = 0;
    u64 cmdl = 0;
    if (get_trap_command2(p, l) == 0) { return; }
    cmdp = sh:trap_cmdp;
    cmdl = sh:trap_cmdl;
    if (which == 1) {
        if (sh:trap_g_debug == 1) { return; }
        sh:trap_g_debug = 1;
    } else if (which == 2) {
        if (sh:trap_g_return == 1) { return; }
        sh:trap_g_return = 1;
    } else {
        if (sh:trap_g_err == 1) { return; }
        sh:trap_g_err = 1;
    }
    execute_script_text(cmdp, cmdl);
    sh:v_status = saved;
    if (which == 1) { sh:trap_g_debug = 0; }
    else if (which == 2) { sh:trap_g_return = 0; }
    else { sh:trap_g_err = 0; }
}

fn run_exit_trap_once() {
    if (sh:trap_exit_done == 1) { return; }
    sh:trap_exit_done = 1;
    run_trap_command((u64)"EXIT", 4);
}

fn maybe_run_err_trap2(i64 status) {
    u64 saved = 0;
    u64 cmdp = 0;
    u64 cmdl = 0;
    if (status == 0 || sh:v_suppress == 1 || sh:trap_exit_done == 1) { return; }
    if (get_trap_command2((u64)"ERR", 3) == 0) { return; }
    if (sh:trap_g_err == 1) { return; }
    cmdp = sh:trap_cmdp;
    cmdl = sh:trap_cmdl;
    sh:trap_g_err = 1;
    saved = sh:v_status;
    sh:v_status = (u64)status;
    execute_script_text(cmdp, cmdl);
    sh:v_status = saved;
    sh:trap_g_err = 0;
}


fn sfsh_sig_handler(u64 sig) -> u64 {
    if (sig >= 1 && sig <= 64) {
        sh:sig_pending = sh:sig_pending | (1 << (sig - 1));
    }
    return(0);
}

fn sig_get_restorer() -> u64 {
    u64 page = 0;
    if (sh:sig_page != 0) { return(sh:sig_page); }
    page = sys_mmap(0, 4096, 7, 34, 18446744073709551615, 0);
    if (syscall_error(page) == 1) { return(0); }
    if (1) {
        u8* pb = (u8*)page;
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
    sh:sig_page = page;
    return(page);
}

fn sig_install(u64 signum, u64 use_handler) {
    u8 act[64];
    u64 page = 0;
    memset(act*adr, 0, 64);
    if (use_handler == 1) {
        page = sig_get_restorer();
        store_u64_at(act*adr, 0, (u64)sfsh_sig_handler*adr);
        store_u64_at(act*adr, 1, 67108864);
        store_u64_at(act*adr, 2, page);
    } else {
        store_u64_at(act*adr, 0, 0);
        store_u64_at(act*adr, 1, 67108864);
        store_u64_at(act*adr, 2, sig_get_restorer());
    }
    sys_rt_sigaction(signum, act*adr, 0, 8);
}

fn sig_ignore(u64 signum) {
    u8 act[64];
    memset(act*adr, 0, 64);
    store_u64_at(act*adr, 0, 1);
    store_u64_at(act*adr, 1, 67108864);
    store_u64_at(act*adr, 2, sig_get_restorer());
    sys_rt_sigaction(signum, act*adr, 0, 8);
}

fn tcgetpgrp0() -> u64 {
    u32 cell[1];
    u64 r = 0;
    cell[0] = 0;
    r = sys_ioctl(0, 21519, cell*adr);
    if (syscall_error(r) == 1) { return(0); }
    return((u64)cell[0]);
}

fn tcsetpgrp0(u64 pgid) -> u64 {
    u32 cell[1];
    u64 r = 0;
    cell[0] = (u32)pgid;
    r = sys_ioctl(0, 21520, cell*adr);
    if (syscall_error(r) == 1) { return(0); }
    return(1);
}

fn jobctl_child_reset() {
    sig_install(2, 0);
    sig_install(3, 0);
    sig_install(20, 0);
    sig_install(21, 0);
    sig_install(22, 0);
}

fn jobctl_init() {
    u64 mypid = 0;
    u64 got = 0;
    if (sh:jobctl_on == 1) { return; }
    if (fd_isatty(0) == 0) { return; }
    sig_ignore(20);
    sig_ignore(21);
    sig_ignore(22);
    sys_setpgid(0, 0);
    mypid = sys_getpid();
    sh:shell_pgid = mypid;
    if (tcsetpgrp0(mypid) == 1) {
        got = tcgetpgrp0();
        if (got == mypid) { sh:jobctl_on = 1; }
    }
}

fn jobctl_give_term(u64 pgid) {
    if (sh:jobctl_on == 1) { tcsetpgrp0(pgid); }
}

fn jobctl_reclaim() {
    if (sh:jobctl_on == 1 && sh:shell_pgid != 0) { tcsetpgrp0(sh:shell_pgid); }
}

fn run_pending_traps() {
    u64 saved = 0;
    u64 bits = 0;
    u64 sig = 1;
    if (sh:sig_pending == 0) { return; }
    saved = sh:v_status;
    bits = sh:sig_pending;
    sh:sig_pending = 0;
    while (sig <= 64) {
        if ((bits & (1 << (sig - 1))) != 0) {
            u64 found = 0;
            if (signal_name_of(sig) == 1) {
                found = get_trap_command2(sh:signame_p, sh:signame_l);
            } else {
                u64 ds = dec_dup(sig);
                found = get_trap_command2(ds, strlen((u8*)ds));
            }
            if (found == 1) {
                execute_script_text(sh:trap_cmdp, sh:trap_cmdl);
            }
        }
        sig = sig + 1;
    }
    sh:v_status = saved;
}

fn builtin_trap(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 0;
    if (na > 1 && arg_eq(args, 1, "-p") == 1) {
        if (na == 2) {
            u64 keys = sorted_keys_of(sh:m_traps);
            u64 k = 0;
            while (k < ub_len(keys) / 2) {
                u64 kp = ub_at(keys, k * 2);
                u64 kl = ub_at(keys, k * 2 + 1);
                out_str("trap -- '");
                if (map_get(sh:m_traps, kp, kl) == 1) {
                    out_write((u8*)sh:gm_vptr, sh:gm_vlen);
                }
                out_str("' ");
                out_write((u8*)kp, kl);
                out_char(10);
                k = k + 1;
            }
        } else {
            i = 2;
            while (i < na) {
                if (map_get(sh:m_traps, arg_ptr(args, i), arg_len(args, i)) == 1) {
                    out_str("trap -- '");
                    out_write((u8*)sh:gm_vptr, sh:gm_vlen);
                    out_str("' ");
                    out_write((u8*)arg_ptr(args, i), arg_len(args, i));
                    out_char(10);
                }
                i = i + 1;
            }
        }
        return(0);
    }
    if (na == 1) {
        u64 keys = sorted_keys_of(sh:m_traps);
        u64 k = 0;
        while (k < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, k * 2);
            u64 kl = ub_at(keys, k * 2 + 1);
            out_str("trap -- '");
            if (map_get(sh:m_traps, kp, kl) == 1) {
                out_write((u8*)sh:gm_vptr, sh:gm_vlen);
            }
            out_str("' ");
            out_write((u8*)kp, kl);
            out_char(10);
            k = k + 1;
        }
        return(0);
    }
    if (na == 2 && arg_eq(args, 1, "-") == 1) {
        u64 keys9 = ub_new();
        u64 kk9 = 0;
        map_collect_keys(sh:m_traps, keys9);
        while (kk9 < ub_len(keys9) / 2) {
            if (parse_signal_spec2(ub_at(keys9, kk9 * 2), ub_at(keys9, kk9 * 2 + 1)) == 1) {
                if (sh:sig_num >= 1 && sh:sig_num <= 64 && sh:sig_num != 17) { sig_install(sh:sig_num, 0); }
            }
            kk9 = kk9 + 1;
        }
        sh:m_traps = map_new();
        return(0);
    }
    if (1) {
        u64 sigp = arg_ptr(args, na - 1);
        u64 sigl = arg_len(args, na - 1);
        u64 removing = arg_eq(args, 1, "-");
        u64 cmd = args_join_from(args, 1);
        u64 cmd_cut_len = sb_len(cmd);
        u64 pseudo = 0;
        if (str_eq_lit(sigp, sigl, "EXIT") == 1 || str_eq_lit(sigp, sigl, "0") == 1 || str_eq_lit(sigp, sigl, "ERR") == 1 || str_eq_lit(sigp, sigl, "DEBUG") == 1 || str_eq_lit(sigp, sigl, "RETURN") == 1) {
            pseudo = 1;
        }
        if (pseudo == 0 && parse_signal_spec2(sigp, sigl) == 0) {
            eprint("sfsh: trap: ");
            eprint_n(sigp, sigl);
            eprint(": invalid signal\n");
            return(1);
        }
        if (removing == 1) {
            map_remove(sh:m_traps, sigp, sigl);
            if (pseudo == 0 && parse_signal_spec2(sigp, sigl) == 1) {
                if (sh:sig_num >= 1 && sh:sig_num <= 64 && sh:sig_num != 17) { sig_install(sh:sig_num, 0); }
            }
            return(0);
        }
        if (1) {
            u64 rawlen = 0;
            u64 k2 = 1;
            u64 total = 0;
            while (k2 < na - 1) {
                total = total + arg_len(args, k2) + 1;
                k2 = k2 + 1;
            }
            if (total > 0) { cmd_cut_len = total - 1; } else { cmd_cut_len = 0; }
            rawlen = cmd_cut_len;
            map_set(sh:m_traps, dup_bytes(sigp, sigl), sigl, dup_bytes(sb_ptr(cmd), rawlen), rawlen);
            if (pseudo == 0 && parse_signal_spec2(sigp, sigl) == 1) {
                if (sh:sig_num >= 1 && sh:sig_num <= 64 && sh:sig_num != 17) { sig_install(sh:sig_num, 1); }
            }
        }
    }
    return(0);
}

fn signal_number_of(u64 p, u64 len) -> u64 {
    u64 c = 0;
    sh:sig_num = 0;
    if (str_eq_lit(p, len, "HUP") == 1) { c = 1; }
    else if (str_eq_lit(p, len, "INT") == 1) { c = 2; }
    else if (str_eq_lit(p, len, "QUIT") == 1) { c = 3; }
    else if (str_eq_lit(p, len, "ILL") == 1) { c = 4; }
    else if (str_eq_lit(p, len, "TRAP") == 1) { c = 5; }
    else if (str_eq_lit(p, len, "ABRT") == 1 || str_eq_lit(p, len, "IOT") == 1) { c = 6; }
    else if (str_eq_lit(p, len, "BUS") == 1) { c = 7; }
    else if (str_eq_lit(p, len, "FPE") == 1) { c = 8; }
    else if (str_eq_lit(p, len, "KILL") == 1) { c = 9; }
    else if (str_eq_lit(p, len, "USR1") == 1) { c = 10; }
    else if (str_eq_lit(p, len, "SEGV") == 1) { c = 11; }
    else if (str_eq_lit(p, len, "USR2") == 1) { c = 12; }
    else if (str_eq_lit(p, len, "PIPE") == 1) { c = 13; }
    else if (str_eq_lit(p, len, "ALRM") == 1) { c = 14; }
    else if (str_eq_lit(p, len, "TERM") == 1) { c = 15; }
    else if (str_eq_lit(p, len, "STKFLT") == 1) { c = 16; }
    else if (str_eq_lit(p, len, "CHLD") == 1) { c = 17; }
    else if (str_eq_lit(p, len, "CONT") == 1) { c = 18; }
    else if (str_eq_lit(p, len, "STOP") == 1) { c = 19; }
    else if (str_eq_lit(p, len, "TSTP") == 1) { c = 20; }
    else if (str_eq_lit(p, len, "TTIN") == 1) { c = 21; }
    else if (str_eq_lit(p, len, "TTOU") == 1) { c = 22; }
    else if (str_eq_lit(p, len, "URG") == 1) { c = 23; }
    else if (str_eq_lit(p, len, "XCPU") == 1) { c = 24; }
    else if (str_eq_lit(p, len, "XFSZ") == 1) { c = 25; }
    else if (str_eq_lit(p, len, "VTALRM") == 1) { c = 26; }
    else if (str_eq_lit(p, len, "PROF") == 1) { c = 27; }
    else if (str_eq_lit(p, len, "WINCH") == 1) { c = 28; }
    else if (str_eq_lit(p, len, "IO") == 1) { c = 29; }
    else if (str_eq_lit(p, len, "PWR") == 1) { c = 30; }
    else if (str_eq_lit(p, len, "SYS") == 1) { c = 31; }
    sh:sig_num = c;
    return(c != 0);
}

fn signal_name_of(u64 n) -> u64 {
    u64 names = (u64)"HUP,INT,QUIT,ILL,TRAP,ABRT,BUS,FPE,KILL,USR1,SEGV,USR2,PIPE,ALRM,TERM,STKFLT,CHLD,CONT,STOP,TSTP,TTIN,TTOU,URG,XCPU,XFSZ,VTALRM,PROF,WINCH,IO,PWR,SYS";
    u64 cur = sb_new();
    u64 idx = 1;
    u64 k = 0;
    u64 nl = strlen((u8*)names);
    sh:signame_p = 0;
    sh:signame_l = 0;
    if (n < 1 || n > 31) { return(0); }
    while (k <= nl) {
        if (k == nl || byte_at(names, k) == 44) {
            if (idx == n) {
                sh:signame_p = dup_bytes(sb_ptr(cur), sb_len(cur));
                sh:signame_l = sb_len(cur);
                return(1);
            }
            idx = idx + 1;
            store_u64_at((u8*)cur, 1, 0);
        } else {
            sb_putc(cur, byte_at(names, k));
        }
        k = k + 1;
    }
    return(0);
}

fn parse_signal_spec2(u64 p, u64 len) -> u64 {
    u64 up = lower_dup(p, len);
    u64 i = 0;
    u64 a = 0;
    u64 b = len;
    u8* s = (u8*)up;
    u64 upb = sb_new();
    sh:sig_num = 0;
    if (strict_i64(p, len) == 1) {
        sh:sig_num = (u64)parse_i64_dec(p, len);
        return(1);
    }
    while (i < len) {
        u8 c = s[i];
        if (c >= 97 && c <= 122) { c = c - 32; }
        sb_putc(upb, c);
        i = i + 1;
    }
    a = 0;
    up = dup_bytes(sb_ptr(upb), sb_len(upb));
    if (len >= 3 && byte_at(up, 0) == 83 && byte_at(up, 1) == 73 && byte_at(up, 2) == 71) {
        a = 3;
    }
    b = len - a;
    return(signal_number_of(up + a, b));
}

fn builtin_read(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 names = ub_new();
    u64 raw = 0;
    u64 promptp = 0;
    u64 promptl = 0;
    u64 have_prompt = 0;
    u64 n_chars = 0;
    u64 have_n = 0;
    u64 exact_chars = 0;
    u64 delim = 10;
    u64 array_namep = 0;
    u64 array_namel = 0;
    u64 have_array = 0;
    u64 fd = 0;
    u64 i = 1;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-s") == 1) {
        } else if (str_eq_lit(p, l, "-r") == 1) {
            raw = 1;
        } else if (str_eq_lit(p, l, "-a") == 1) {
            i = i + 1;
            if (i < na) {
                array_namep = arg_ptr(args, i);
                array_namel = arg_len(args, i);
                have_array = 1;
            }
        } else if (str_eq_lit(p, l, "-p") == 1) {
            i = i + 1;
            if (i < na) {
                promptp = arg_ptr(args, i);
                promptl = arg_len(args, i);
                have_prompt = 1;
            }
        } else if (str_eq_lit(p, l, "-n") == 1) {
            i = i + 1;
            if (i < na && is_all_digits(arg_ptr(args, i), arg_len(args, i)) == 1) {
                n_chars = parse_usize_dec(arg_ptr(args, i), arg_len(args, i));
                have_n = 1;
            }
        } else if (str_eq_lit(p, l, "-N") == 1) {
            i = i + 1;
            if (i < na && is_all_digits(arg_ptr(args, i), arg_len(args, i)) == 1) {
                n_chars = parse_usize_dec(arg_ptr(args, i), arg_len(args, i));
                have_n = 1;
            }
            exact_chars = 1;
        } else if (str_eq_lit(p, l, "-d") == 1) {
            i = i + 1;
            if (i < na && arg_len(args, i) > 0) {
                delim = (u64)byte_at(arg_ptr(args, i), 0);
            } else {
                delim = 0;
            }
        } else if (str_eq_lit(p, l, "-u") == 1) {
            i = i + 1;
            if (i < na && strict_i64(arg_ptr(args, i), arg_len(args, i)) == 1) {
                fd = (u64)parse_i64_dec(arg_ptr(args, i), arg_len(args, i));
            }
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 112) {
            promptp = p + 2;
            promptl = l - 2;
            have_prompt = 1;
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 110) {
            if (is_all_digits(p + 2, l - 2) == 1) {
                n_chars = parse_usize_dec(p + 2, l - 2);
                have_n = 1;
            }
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 78) {
            if (is_all_digits(p + 2, l - 2) == 1) {
                n_chars = parse_usize_dec(p + 2, l - 2);
                have_n = 1;
            }
            exact_chars = 1;
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 100) {
            delim = (u64)byte_at(p, 2);
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 117) {
            if (strict_i64(p + 2, l - 2) == 1) {
                fd = (u64)parse_i64_dec(p + 2, l - 2);
            }
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 97) {
            array_namep = p + 2;
            array_namel = l - 2;
            have_array = 1;
        } else {
            ub_push(names, dup_bytes(p, l));
            ub_push(names, l);
        }
        i = i + 1;
    }
    if (have_prompt == 1) {
        write_all(2, promptp, promptl);
    }
    if (ub_len(names) == 0) {
        ub_push(names, dup_bytes((u64)"REPLY", 5));
        ub_push(names, 5);
    }
    if (1) {
        u64 line = sb_new();
        u64 count = 0;
        u64 got_input = 0;
        u8 one[2];
        u64 failed = 0;
        while (1) {
            if (exact_chars == 1 && have_n == 1 && count >= n_chars) { break; }
            i64 r = sys_read(fd, one*adr, 1);
            if (r < 0) {
                if ((u64)(0 - r) == 4) { continue; }
                failed = 1;
                break;
            }
            if (r == 0) { break; }
            got_input = 1;
            if (exact_chars == 0 && (u64)one[0] == delim) { break; }
            sb_putc(line, one[0]);
            count = count + 1;
        }
        if (failed == 1) { return(1); }
        if (got_input == 0) { return(1); }
        if (raw == 0) {
            u64 result = sb_new();
            u64 lp = sb_ptr(line);
            u64 ll = sb_len(line);
            u64 k = 0;
            while (k < ll) {
                u8 c = byte_at(lp, k);
                if (c == 92 && k + 1 < ll && byte_at(lp, k + 1) == 10) {
                    u8 one2[2];
                    k = k + 1;
                    while (1) {
                        i64 r2 = sys_read(fd, one2*adr, 1);
                        if (r2 <= 0) { break; }
                        sb_putc(result, one2[0]);
                        if (one2[0] == 10) { break; }
                    }
                    k = k + 1;
                    continue;
                }
                sb_putc(result, c);
                k = k + 1;
            }
            line = result;
        }
        if (have_n == 1 && exact_chars == 0) {
            u64 taken = sb_new();
            sb_take_chars(taken, sb_ptr(line), sb_len(line), n_chars);
            line = taken;
        }
        if (1) {
            u64 ifs_ptr = (u64)" \t\n";
            u64 ifs_len = 3;
            u64 fields = ub_new();
            vars_get_wrapped((u64)"IFS", 3);
            if (sh:vg_found == 1) {
                ifs_ptr = dup_bytes(sh:vg_ptr, sh:vg_len);
                ifs_len = sh:vg_len;
            }
            if (ifs_len == 0) {
                ub_push(fields, dup_bytes(sb_ptr(line), sb_len(line)));
                ub_push(fields, sb_len(line));
            } else {
                u64 cur = sb_new();
                u64 k = 0;
                u64 lp2 = sb_ptr(line);
                u64 ll2 = sb_len(line);
                while (k <= ll2) {
                    u64 is_delim = 0;
                    u64 j = 0;
                    if (k < ll2) {
                        while (j < ifs_len) {
                            if (byte_at(ifs_ptr, j) == byte_at(lp2, k)) { is_delim = 1; }
                            j = j + 1;
                        }
                    }
                    if (k == ll2 || is_delim == 1) {
                        if (sb_len(cur) > 0) {
                            ub_push(fields, dup_bytes(sb_ptr(cur), sb_len(cur)));
                            ub_push(fields, sb_len(cur));
                            store_u64_at((u8*)cur, 1, 0);
                        }
                    } else {
                        sb_putc(cur, byte_at(lp2, k));
                    }
                    k = k + 1;
                }
            }
            if (have_array == 1) {
                vars_set_array(array_namep, array_namel, fields);
            }
            if (ub_len(names) / 2 == 1) {
                vars_set(ub_at(names, 0), ub_at(names, 1), sb_ptr(line), sb_len(line), 0);
            } else {
                u64 ni = 0;
                while (ni < ub_len(names) / 2) {
                    u64 np3 = ub_at(names, ni * 2);
                    u64 nl3 = ub_at(names, ni * 2 + 1);
                    if (ni + 1 < ub_len(names) / 2) {
                        if (ni < ub_len(fields) / 2) {
                            vars_set(np3, nl3, ub_at(fields, ni * 2), ub_at(fields, ni * 2 + 1), 0);
                        } else {
                            vars_set(np3, nl3, dup_bytes((u64)"", 0), 0, 0);
                        }
                    } else {
                        u64 joined = sb_new();
                        u64 fj = ni;
                        while (fj < ub_len(fields) / 2) {
                            if (fj > ni) { sb_putc(joined, 32); }
                            sb_putn(joined, ub_at(fields, fj * 2), ub_at(fields, fj * 2 + 1));
                            fj = fj + 1;
                        }
                        vars_set(np3, nl3, sb_ptr(joined), sb_len(joined), 0);
                    }
                    ni = ni + 1;
                }
            }
        }
    }
    return(0);
}

// ---------- more builtins: umask/type/command/hash/caller/times/ulimit/getopts/mapfile/dirs/kill/coproc ----------
fn which_of(u64 pptr, u64 plen) -> u64 {
    u64 i = 0;
    u64 has_slash = 0;
    sh:which_p = 0;
    sh:which_l = 0;
    while (i < plen) {
        if (byte_at(pptr, i) == 47) { has_slash = 1; }
        i = i + 1;
    }
    if (has_slash == 1) {
        u64 st = stat_buf(pptr, plen, 1);
        if (sh:st_found == 1 && (stat_mode(st) & 61440) == 32768) {
            sh:which_p = dup_bytes(pptr, plen);
            sh:which_l = plen;
            return(1);
        }
        return(0);
    }
    vars_get_wrapped((u64)"PATH", 4);
    if (sh:vg_found == 0) { return(0); }
    if (1) {
        u64 pathp = dup_bytes(sh:vg_ptr, sh:vg_len);
        u64 pathl = sh:vg_len;
        u64 seg = 0;
        while (seg <= pathl) {
            u64 send = seg;
            u64 cand = sb_new();
            u64 st = 0;
            while (send < pathl && byte_at(pathp, send) != 58) { send = send + 1; }
            if (send > seg) {
                sb_putn(cand, pathp + seg, send - seg);
                sb_putc(cand, 47);
            }
            sb_putn(cand, pptr, plen);
            st = stat_buf(sb_ptr(cand), sb_len(cand), 1);
            if (sh:st_found == 1 && (stat_mode(st) & 61440) == 32768 && (stat_mode(st) & 73) != 0) {
                sh:which_p = dup_bytes(sb_ptr(cand), sb_len(cand));
                sh:which_l = sb_len(cand);
                return(1);
            }
            if (send >= pathl) { break; }
            seg = send + 1;
        }
    }
    return(0);
}

fn builtin_type(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 all = 0;
    u64 terse = 0;
    u64 rc = 0;
    u64 i = 1;
    while (i < na) {
        if (arg_eq(args, i, "-a") == 1) { all = 1; }
        if (arg_eq(args, i, "-t") == 1) { terse = 1; }
        i = i + 1;
    }
    i = 1;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 found = 0;
        i = i + 1;
        if (arg_eq(args, i - 1, "-a") == 1 || arg_eq(args, i - 1, "-t") == 1) { continue; }
        if (l > 0 && byte_at(p, 0) == 45) { continue; }
        if (map_get(sh:m_alias, p, l) == 1) {
            if (terse == 1) {
                out_str("alias\n");
            } else {
                out_write((u8*)p, l);
                out_str(" is an alias for ");
                out_write((u8*)sh:gm_vptr, sh:gm_vlen);
                out_char(10);
            }
            found = 1;
            if (all == 0) { continue; }
        }
        if (func_lookup(p, l) != 18446744073709551615) {
            if (terse == 1) {
                out_str("function\n");
            } else {
                out_write((u8*)p, l);
                out_str(" is a shell function\n");
            }
            found = 1;
            if (all == 0) { continue; }
        }
        if (is_shell_builtin_name(p, l) == 1) {
            if (terse == 1) {
                out_str("builtin\n");
            } else {
                out_write((u8*)p, l);
                out_str(" is a shell builtin\n");
            }
            found = 1;
            if (all == 0) { continue; }
        }
        if (which_of(p, l) == 1) {
            if (terse == 1) {
                out_str("file\n");
            } else {
                out_write((u8*)p, l);
                out_str(" is ");
                out_write((u8*)sh:which_p, sh:which_l);
                out_char(10);
            }
            found = 1;
        }
        if (found == 0) {
            if (terse == 0) {
                eprint("type: ");
                eprint_n(p, l);
                eprint(": not found\n");
            }
            rc = 1;
        }
    }
    return(rc);
}

fn builtin_umask(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 mask = 0;
    u8 nb[24];
    if (na == 1) {
        u64 rev[8];
        u64 n = 0;
        u64 v = 0;
        mask = sys_umask(0);
        sys_umask(mask);
        v = mask;
        while (n < 4) {
            rev[n] = v & 7;
            v = v >> 3;
            n = n + 1;
        }
        n = 4;
        while (n > 0) {
            n = n - 1;
            out_char(48 + (u8)rev[n]);
        }
        out_char(10);
        return(0);
    }
    if (arg_eq(args, 1, "-S") == 1) {
        u64 parts[3];
        u64 pi = 0;
        mask = sys_umask(0);
        sys_umask(mask);
        parts[0] = ((mask >> 6) & 7) ^ 7;
        parts[1] = ((mask >> 3) & 7) ^ 7;
        parts[2] = (mask & 7) ^ 7;
        out_str("u=");
        while (pi < 3) {
            u64 val = parts[pi];
            if (val & 4) { out_char(114); } else { out_char(45); }
            if (val & 2) { out_char(119); } else { out_char(45); }
            if (val & 1) { out_char(120); } else { out_char(45); }
            if (pi == 0) { out_str(",g="); }
            if (pi == 1) { out_str(",o="); }
            pi = pi + 1;
        }
        out_char(10);
        return(0);
    }
    if (1) {
        u64 p = arg_ptr(args, 1);
        u64 l = arg_len(args, 1);
        u64 v = 18446744073709551615;
        u64 mag = pf_parse_mag(p, l, 8);
        nb[0] = 0;
        if (mag != 18446744073709551615) {
            v = mag;
            sys_umask(v);
            return(0);
        }
        eprint("umask: invalid mode\n");
        return(1);
    }
}

fn builtin_command(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 i = 1;
    u64 verbose = 0;
    u64 verbose_v = 0;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-v") == 1 || str_eq_lit(p, l, "-V") == 1) {
            verbose = 1;
            if (str_eq_lit(p, l, "-V") == 1) { verbose_v = 1; }
        } else if (str_eq_lit(p, l, "-p") == 1) {
        } else if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            break;
        } else if (l > 1 && byte_at(p, 0) == 45) {
            eprint("command: invalid option: ");
            eprint_n(p, l);
            eprint("\n");
            return(2);
        } else {
            break;
        }
        i = i + 1;
    }
    if (i >= na) { return(0); }
    if (verbose == 1) {
        u64 rc = 0;
        while (i < na) {
            u64 p = arg_ptr(args, i);
            u64 l = arg_len(args, i);
            i = i + 1;
            if (verbose_v == 1) {
                if (map_get(sh:m_alias, p, l) == 1) {
                    out_write((u8*)p, l);
                    out_str(" is aliased to ");
                    out_shell_quote(sh:gm_vptr, sh:gm_vlen);
                    out_char(10);
                    continue;
                }
                if (func_lookup(p, l) != 18446744073709551615) {
                    out_write((u8*)p, l);
                    out_str(" is a function\n");
                    continue;
                }
                if (is_shell_builtin_name(p, l) == 1) {
                    out_write((u8*)p, l);
                    out_str(" is a shell builtin\n");
                    continue;
                }
                if (which_of(p, l) == 1) {
                    out_write((u8*)p, l);
                    out_str(" is ");
                    out_write((u8*)sh:which_p, sh:which_l);
                    out_char(10);
                    continue;
                }
                rc = 1;
                continue;
            }
            if (map_get(sh:m_alias, p, l) == 1) {
                out_str("alias ");
                out_write((u8*)p, l);
                out_char(61);
                out_shell_quote(sh:gm_vptr, sh:gm_vlen);
                out_char(10);
                continue;
            }
            if (func_lookup(p, l) != 18446744073709551615) {
                out_write((u8*)p, l);
                out_char(10);
                continue;
            }
            if (is_shell_builtin_name(p, l) == 1) {
                out_write((u8*)p, l);
                out_char(10);
                continue;
            }
            if (which_of(p, l) == 1) {
                out_write((u8*)sh:which_p, sh:which_l);
                out_char(10);
                continue;
            }
            rc = 1;
        }
        return(rc);
    }
    if (1) {
        u64 sub = ub_new();
        u64 k = i;
        u64 r = 0;
        while (k < na) {
            ub_push(sub, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(sub, arg_len(args, k));
            k = k + 1;
        }
        if (is_shell_builtin_name(arg_ptr(args, i), arg_len(args, i)) == 1 && arg_eq(args, i, "command") == 0) {
            r = run_builtin(sub);
            if (ex_kind(r) == 2 || ex_kind(r) == 3) { return(0); }
            return(ex_valr(r));
        }
        sh:ext_cmd_err = 1;
        r = execute_external(sub, ub_new(), 0, 0, 0, 0);
        sh:ext_cmd_err = 0;
        return(ex_valr(r));
    }
}

fn builtin_hash(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 listing = 0;
    u64 rc = 0;
    u64 i = 1;
    u8 nb[24];
    if (na == 1) { listing = 1; }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-r") == 1) {
            sh:m_hash = map_new();
            sh:m_hash_hits = map_new();
        } else if (str_eq_lit(p, l, "-p") == 1) {
            u64 pathp = 0;
            u64 pathl = 0;
            u64 namep = 0;
            u64 namel = 0;
            i = i + 1;
            if (i < na) {
                pathp = arg_ptr(args, i);
                pathl = arg_len(args, i);
                i = i + 1;
                if (i < na) {
                    namep = arg_ptr(args, i);
                    namel = arg_len(args, i);
                    map_set(sh:m_hash, namep, namel, pathp, pathl);
                    map_set(sh:m_hash_hits, namep, namel, (u64)"0", 1);
                } else {
                    rc = 1;
                }
            } else {
                rc = 1;
            }
        } else if (str_eq_lit(p, l, "-t") == 1) {
            i = i + 1;
            if (i < na && map_get(sh:m_hash, arg_ptr(args, i), arg_len(args, i)) == 1) {
                out_write((u8*)sh:gm_vptr, sh:gm_vlen);
                out_char(10);
            } else {
                rc = 1;
            }
        } else if (str_eq_lit(p, l, "-l") == 1) {
            u64 keys = sorted_keys_of(sh:m_hash);
            u64 k = 0;
            listing = 1;
            while (k < ub_len(keys) / 2) {
                utoa(k, nb*adr);
                out_str(nb*adr);
                out_char(32);
                out_write((u8*)ub_at(keys, k * 2), ub_at(keys, k * 2 + 1));
                out_char(10);
                k = k + 1;
            }
        } else if (str_eq_lit(p, l, "-v") == 1) {
            listing = 1;
        } else if (which_of(p, l) == 1) {
            u64 hits = 0;
            if (map_get(sh:m_hash_hits, p, l) == 1 && is_all_digits(sh:gm_vptr, sh:gm_vlen) == 1) {
                hits = parse_usize_dec(sh:gm_vptr, sh:gm_vlen);
            }
            if (map_get(sh:m_hash, p, l) == 0) {
                map_set(sh:m_hash, p, l, sh:which_p, sh:which_l);
            }
            hits = hits + 1;
            map_set(sh:m_hash_hits, p, l, dec_dup(hits), strlen((u8*)dec_dup(hits)));
        } else {
            rc = 1;
        }
        i = i + 1;
    }
    if (listing == 1) {
        u64 keys = sorted_keys_of(sh:m_hash);
        u64 k = 0;
        out_str("hits\tcommand\n");
        while (k < ub_len(keys) / 2) {
            u64 kp = ub_at(keys, k * 2);
            u64 kl = ub_at(keys, k * 2 + 1);
            u64 hits = 0;
            if (map_get(sh:m_hash_hits, kp, kl) == 1 && is_all_digits(sh:gm_vptr, sh:gm_vlen) == 1) {
                hits = parse_usize_dec(sh:gm_vptr, sh:gm_vlen);
            }
            if (map_get(sh:m_hash, kp, kl) == 1) {
                u64 hp = sh:gm_vptr;
                u64 hl = sh:gm_vlen;
                u8 hb[24];
                u64 hs = sb_new();
                utoa(hits, hb*adr);
                sb_puts(hs, hb*adr);
                while (sb_len(hs) < 4) {
                    u64 nsb = sb_new();
                    sb_putc(nsb, 32);
                    sb_putn(nsb, sb_ptr(hs), sb_len(hs));
                    hs = nsb;
                }
                out_write((u8*)sb_ptr(hs), sb_len(hs));
                out_char(9);
                out_write((u8*)hp, hl);
                out_char(10);
            }
            k = k + 1;
        }
    }
    return(rc);
}

fn builtin_caller(u64 args) -> i64 {
    u64 na = argc_of(args);
    u8 nb[24];
    if (sh:v_funcdepth == 0) { return(1); }
    if (na < 2) {
        if (sh:v_funcdepth == 1) {
            out_str("1 NULL\n");
        } else {
            out_str("1 ");
            out_write((u8*)sh:v_argv0, sh:v_argv0len);
            out_char(10);
        }
        return(0);
    }
    if (1) {
        u64 frame = 0;
        if (is_all_digits(arg_ptr(args, 1), arg_len(args, 1)) == 1) {
            frame = parse_usize_dec(arg_ptr(args, 1), arg_len(args, 1));
        }
        if (sh:v_funcdepth < 2 || frame >= sh:v_funcdepth - 1) { return(1); }
        if (1) {
            u64 bottom = sh:v_funcdepth - 2 - frame;
            out_str("1 ");
            if (bottom < sh:fn_n) {
                out_write((u8*)load_u64_at((u8*)sh:fn_ptr, bottom * 2), load_u64_at((u8*)sh:fn_len, bottom));
            }
            out_char(32);
            out_write((u8*)sh:v_argv0, sh:v_argv0len);
            out_char(10);
        }
    }
    return(0);
}

fn builtin_times() -> i64 {
    u8* buf = malloc(32);
    u64 r = 0;
    u64 tick = 100;
    u64 ep = sh:auxv_ptr;
    u64 vals[4];
    u64 li = 0;
    u64 ci = 0;
    if (buf == null) { return(1); }
    memset(buf, 0, 32);
    r = syscall1(98, (u64)buf);
    if (syscall_error(r) == 1) {
        eprint("times: ");
        eprint_oserr2(0 - r);
        eprint("\n");
        return(1);
    }
    if (ep != 0) {
        u64 i = 0;
        while (load_u64_at((u8*)ep, i) != 0) { i = i + 1; }
        i = i + 1;
        while (1) {
            u64 ty = load_u64_at((u8*)ep, i);
            u64 vv = load_u64_at((u8*)ep, i + 1);
            if (ty == 0) { break; }
            if (ty == 16) {
                if (vv > 0) { tick = vv; }
                break;
            }
            i = i + 2;
        }
    }
    while (li < 4) {
        vals[li] = load_u64_at(buf, li);
        li = li + 1;
    }
    while (ci < 2) {
        u64 a1 = vals[ci * 2];
        u64 a2 = vals[ci * 2 + 1];
        u64 ms1 = (a1 * 1000 + tick / 2) / tick;
        u64 ms2 = (a2 * 1000 + tick / 2) / tick;
        u64 m1 = ms1 / 60000;
        u64 r1 = ms1 % 60000;
        u64 m2 = ms2 / 60000;
        u64 r2 = ms2 % 60000;
        u8 nb[24];
        utoa(m1, nb*adr);
        out_str(nb*adr);
        out_char(109);
        utoa(r1 / 1000, nb*adr);
        out_str(nb*adr);
        out_char(46);
        if (r1 % 1000 < 100) { out_char(48); }
        if (r1 % 1000 < 10) { out_char(48); }
        utoa(r1 % 1000, nb*adr);
        out_str(nb*adr);
        out_char(115);
        out_char(32);
        utoa(m2, nb*adr);
        out_str(nb*adr);
        out_char(109);
        utoa(r2 / 1000, nb*adr);
        out_str(nb*adr);
        out_char(46);
        if (r2 % 1000 < 100) { out_char(48); }
        if (r2 % 1000 < 10) { out_char(48); }
        utoa(r2 % 1000, nb*adr);
        out_str(nb*adr);
        out_char(115);
        out_char(10);
        ci = ci + 1;
    }
    return(0);
}

fn ulimit_value_str(u64 resource, u64 hard) -> u64 {
    u8* buf = malloc(16);
    u64 r = 0;
    u64 v = 0;
    u8 nb[24];
    u64 sb = sb_new();
    if (buf == null) {
        sb_putc(sb, 48);
        return(dup_bytes(sb_ptr(sb), sb_len(sb)));
    }
    memset(buf, 0, 16);
    r = sys_getrlimit(resource, buf);
    if (syscall_error(r) == 1) {
        sb_putc(sb, 48);
        return(dup_bytes(sb_ptr(sb), sb_len(sb)));
    }
    if (hard == 1) { v = load_u64_at(buf, 1); } else { v = load_u64_at(buf, 0); }
    if (v == 18446744073709551615) {
        sb_puts(sb, "unlimited");
    } else {
        utoa(v, nb*adr);
        sb_puts(sb, nb*adr);
    }
    return(dup_bytes(sb_ptr(sb), sb_len(sb)));
}

fn ulimit_print_line(u64 label, u64 hard, u64 resource) {
    u64 v = ulimit_value_str(resource, hard);
    out_str(label);
    out_write((u8*)v, strlen((u8*)v));
    out_char(10);
}

fn builtin_ulimit(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 hard = 0;
    u64 soft = 0;
    u64 resource = 7;
    u64 i = 1;
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        i = i + 1;
        if (str_eq_lit(p, l, "-H") == 1) { hard = 1; continue; }
        if (str_eq_lit(p, l, "-S") == 1) { soft = 1; continue; }
        if (str_eq_lit(p, l, "-a") == 1) {
            ulimit_print_line("real-time non-blocking time  (microseconds, -R) ", hard, 15);
            ulimit_print_line("core file size              (blocks, -c) ", hard, 4);
            ulimit_print_line("data seg size               (kbytes, -d) ", hard, 2);
            ulimit_print_line("scheduling priority                 (-e) ", hard, 13);
            ulimit_print_line("file size                   (blocks, -f) ", hard, 1);
            ulimit_print_line("pending signals                     (-i) ", hard, 11);
            ulimit_print_line("max locked memory           (kbytes, -l) ", hard, 8);
            ulimit_print_line("max memory size             (kbytes, -m) ", hard, 5);
            ulimit_print_line("open files                          (-n) ", hard, 7);
            out_str("pipe size                (512 bytes, -p) 8\n");
            ulimit_print_line("POSIX message queues         (bytes, -q) ", hard, 12);
            ulimit_print_line("real-time priority                  (-r) ", hard, 14);
            ulimit_print_line("stack size                  (kbytes, -s) ", hard, 3);
            ulimit_print_line("cpu time                   (seconds, -t) ", hard, 0);
            ulimit_print_line("max user processes                  (-u) ", hard, 6);
            ulimit_print_line("virtual memory              (kbytes, -v) ", hard, 9);
            ulimit_print_line("file locks                          (-x) ", hard, 10);
            return(0);
        }
        if (str_eq_lit(p, l, "-n") == 1) { resource = 7; continue; }
        if (str_eq_lit(p, l, "-c") == 1) { resource = 4; continue; }
        if (str_eq_lit(p, l, "-d") == 1) { resource = 2; continue; }
        if (str_eq_lit(p, l, "-f") == 1) { resource = 1; continue; }
        if (str_eq_lit(p, l, "-s") == 1) { resource = 3; continue; }
        if (str_eq_lit(p, l, "-v") == 1) { resource = 9; continue; }
        if (1) {
            u64 isnum = 0;
            u64 mag = 18446744073709551615;
            if (l > 0) {
                u64 off = 0;
                if (byte_at(p, 0) == 43) { off = 1; }
                if (l > off && is_all_digits(p + off, l - off) == 1) {
                    isnum = 1;
                    mag = parse_usize_dec(p + off, l - off);
                }
            }
            if (isnum == 1) {
                u8* buf = malloc(16);
                u64 r = 0;
                if (buf == null) { return(1); }
                memset(buf, 0, 16);
                r = sys_getrlimit(resource, buf);
                if (syscall_error(r) == 1) { return(1); }
                if (hard == 1 || soft == 0) {
                    store_u64_at(buf, 1, mag);
                } else {
                    store_u64_at(buf, 0, mag);
                }
                r = sys_setrlimit(resource, buf);
                if (syscall_error(r) == 1) { return(1); }
                return(0);
            }
        }
    }
    if (1) {
        u64 v = ulimit_value_str(resource, hard);
        out_write((u8*)v, strlen((u8*)v));
        out_char(10);
    }
    return(0);
}

fn getopts_set_var(u64 p, u64 l, u64 vp, u64 vl) {
    vars_set(p, l, vp, vl, 0);
}

fn builtin_getopts(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 optstringp = 0;
    u64 optstringl = 0;
    u64 varp = 0;
    u64 varl = 0;
    u64 params = ub_new();
    u64 optind = 1;
    u64 pos = 1;
    u64 again = 1;
    u64 ret = 1;
    if (na < 3) { return(1); }
    optstringp = arg_ptr(args, 1);
    optstringl = arg_len(args, 1);
    varp = arg_ptr(args, 2);
    varl = arg_len(args, 2);
    if (na > 3) {
        u64 k = 3;
        while (k < na) {
            ub_push(params, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(params, arg_len(args, k));
            k = k + 1;
        }
    } else {
        params = positional_snapshot();
    }
    vars_get_wrapped((u64)"OPTIND", 6);
    if (sh:vg_found == 1 && is_all_digits(sh:vg_ptr, sh:vg_len) == 1) {
        optind = parse_usize_dec(sh:vg_ptr, sh:vg_len);
    }
    if (optind < 1) { optind = 1; }
    vars_get_wrapped((u64)("__SFSH_OPTPOS"), 13);
    if (sh:vg_found == 1 && is_all_digits(sh:vg_ptr, sh:vg_len) == 1) {
        pos = parse_usize_dec(sh:vg_ptr, sh:vg_len);
    }
    while (again == 1) {
        u64 again_next = 0;
        u64 idx = 0;
        u64 argp = 0;
        u64 argl = 0;
        u64 optc = 0;
        u64 found = 0;
        u64 has_arg = 0;
        u64 k = 0;
        u64 done = 0;
        if (optind == 0) { idx = 0; } else { idx = optind - 1; }
        if (idx >= ub_len(params) / 2) {
            getopts_set_var(varp, varl, dup_bytes((u64)"?", 1), 1);
            getopts_set_var((u64)"OPTIND", 6, dec_dup(optind), strlen((u8*)dec_dup(optind)));
            getopts_set_var((u64)"__SFSH_OPTPOS", 13, dup_bytes((u64)"1", 1), 1);
            return(1);
        }
        argp = ub_at(params, idx * 2);
        argl = ub_at(params, idx * 2 + 1);
        if (pos == 1) {
            if (argl == 0 || byte_at(argp, 0) != 45 || (argl == 1) || (argl == 2 && byte_at(argp, 1) == 45)) {
                if (argl == 2 && byte_at(argp, 0) == 45 && byte_at(argp, 1) == 45) {
                    optind = optind + 1;
                    getopts_set_var((u64)"OPTIND", 6, dec_dup(optind), strlen((u8*)dec_dup(optind)));
                }
                getopts_set_var(varp, varl, dup_bytes((u64)"?", 1), 1);
                getopts_set_var((u64)"__SFSH_OPTPOS", 13, dup_bytes((u64)"1", 1), 1);
                return(1);
            }
            if (argl <= 1) {
                getopts_set_var(varp, varl, dup_bytes((u64)"?", 1), 1);
                getopts_set_var((u64)"__SFSH_OPTPOS", 13, dup_bytes((u64)"1", 1), 1);
                return(1);
            }
        }
        if (pos >= argl) {
            optind = optind + 1;
            pos = 1;
            again_next = 1;
            again = again_next;
            continue;
        }
        optc = byte_at(argp, pos);
        while (k < optstringl) {
            if (byte_at(optstringp, k) == optc) {
                found = 1;
                if (k + 1 < optstringl && byte_at(optstringp, k + 1) == 58) { has_arg = 1; }
                break;
            }
            k = k + 1;
        }
        if (found == 0) {
            getopts_set_var(varp, varl, dup_bytes((u64)"?", 1), 1);
            if (optstringl > 0 && byte_at(optstringp, 0) == 58) {
                u8 one[2];
                one[0] = (u8)optc;
                one[1] = 0;
                getopts_set_var((u64)"OPTARG", 6, dup_bytes(one*adr, 1), 1);
            } else {
                vars_unset((u64)"OPTARG", 6);
            }
            if (pos + 1 < argl) { pos = pos + 1; } else { optind = optind + 1; pos = 1; }
            getopts_set_var((u64)"OPTIND", 6, dec_dup(optind), strlen((u8*)dec_dup(optind)));
            getopts_set_var((u64)"__SFSH_OPTPOS", 13, dec_dup(pos), strlen((u8*)dec_dup(pos)));
            return(0);
        }
        if (has_arg == 1) {
            u64 valp = 0;
            u64 vall = 0;
            if (pos + 1 < argl) {
                valp = argp + pos + 1;
                vall = argl - pos - 1;
                optind = optind + 1;
                pos = 1;
            } else {
                u64 nidx = 0;
                optind = optind + 1;
                pos = 1;
                if (optind == 0) { nidx = 0; } else { nidx = optind - 1; }
                if (nidx < ub_len(params) / 2) {
                    valp = ub_at(params, nidx * 2);
                    vall = ub_at(params, nidx * 2 + 1);
                    optind = optind + 1;
                } else {
                    if (optstringl > 0 && byte_at(optstringp, 0) == 58) {
                        getopts_set_var(varp, varl, dup_bytes((u64)":", 1), 1);
                        u8 one3[2];
                        one3[0] = (u8)optc;
                        one3[1] = 0;
                        getopts_set_var((u64)"OPTARG", 6, dup_bytes(one3*adr, 1), 1);
                    } else {
                        getopts_set_var(varp, varl, dup_bytes((u64)"?", 1), 1);
                        vars_unset((u64)"OPTARG", 6);
                    }
                    getopts_set_var((u64)"OPTIND", 6, dec_dup(optind), strlen((u8*)dec_dup(optind)));
                    getopts_set_var((u64)"__SFSH_OPTPOS", 13, dup_bytes((u64)"1", 1), 1);
                    return(0);
                }
            }
            getopts_set_var((u64)"OPTARG", 6, dup_bytes(valp, vall), vall);
        } else {
            vars_unset((u64)"OPTARG", 6);
            if (pos + 1 < argl) { pos = pos + 1; } else { optind = optind + 1; pos = 1; }
        }
        getopts_set_var(varp, varl, dup_bytes((u64)(argp + pos - (pos - 1)), 0), 0);
        if (1) {
            u8 one4[2];
            one4[0] = (u8)optc;
            one4[1] = 0;
            vars_set(varp, varl, dup_bytes(one4*adr, 1), 1, 0);
        }
        getopts_set_var((u64)"OPTIND", 6, dec_dup(optind), strlen((u8*)dec_dup(optind)));
        getopts_set_var((u64)"__SFSH_OPTPOS", 13, dec_dup(pos), strlen((u8*)dec_dup(pos)));
        return(0);
    }
    return(ret);
}

fn builtin_mapfile(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 strip_delim = 0;
    u64 delim = 10;
    u64 have_max = 0;
    u64 maxn = 0;
    u64 origin = 0;
    u64 skipn = 0;
    u64 namep = dup_bytes((u64)"MAPFILE", 7);
    u64 namel = 7;
    u64 cbp = 0;
    u64 cbl = 0;
    u64 have_cb = 0;
    u64 quantum = 1;
    u64 i = 1;
    u64 lines = ub_new();
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            if (i < na) {
                namep = arg_ptr(args, i);
                namel = arg_len(args, i);
            }
            break;
        }
        if (l > 1 && byte_at(p, 0) == 45) {
            u64 k = 1;
            u64 stop = 0;
            while (k < l && stop == 0) {
                u8 c = byte_at(p, k);
                if (c == 116) {
                    strip_delim = 1;
                    k = k + 1;
                    continue;
                }
                if (c == 100 || c == 110 || c == 79 || c == 115 || c == 117 || c == 67 || c == 99) {
                    u64 vp = 0;
                    u64 vl = 0;
                    if (k + 1 < l) {
                        vp = p + k + 1;
                        vl = l - k - 1;
                    } else {
                        i = i + 1;
                        if (i < na) {
                            vp = arg_ptr(args, i);
                            vl = arg_len(args, i);
                        }
                    }
                    if (c == 100) {
                        if (vl > 0) { delim = (u64)byte_at(vp, 0); }
                    } else if (c == 110) {
                        if (is_all_digits(vp, vl) == 1) {
                            maxn = parse_usize_dec(vp, vl);
                            have_max = 1;
                        }
                    } else if (c == 79) {
                        if (is_all_digits(vp, vl) == 1) { origin = parse_usize_dec(vp, vl); }
                    } else if (c == 115) {
                        if (is_all_digits(vp, vl) == 1) { skipn = parse_usize_dec(vp, vl); }
                    } else if (c == 67) {
                        cbp = vp;
                        cbl = vl;
                        have_cb = 1;
                    } else if (c == 99) {
                        if (is_all_digits(vp, vl) == 1) {
                            quantum = parse_usize_dec(vp, vl);
                            if (quantum < 1) { quantum = 1; }
                        }
                    }
                    stop = 1;
                    break;
                }
                eprint("mapfile: invalid option: -");
                eprint_n(p + k, 1);
                eprint("\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        namep = p;
        namel = l;
        break;
    }
    if (1) {
        u64 skipped = 0;
        u8 one[2];
        while (1) {
            u64 cur = sb_new();
            u64 got = 0;
            while (1) {
                i64 r = sys_read(0, one*adr, 1);
                if (r <= 0) { break; }
                got = 1;
                sb_putc(cur, one[0]);
                if ((u64)one[0] == delim) { break; }
            }
            if (got == 0) { break; }
            if (skipped < skipn) {
                skipped = skipped + 1;
                continue;
            }
            if (strip_delim == 1 && sb_len(cur) > 0 && sb_byte(cur, sb_len(cur) - 1) == (u8)delim) {
                store_u64_at((u8*)cur, 1, sb_len(cur) - 1);
            }
            ub_push(lines, dup_bytes(sb_ptr(cur), sb_len(cur)));
            ub_push(lines, sb_len(cur));
            if (have_max == 1 && ub_len(lines) / 2 >= maxn) { break; }
        }
    }
    if (1) {
        u64 off = 0;
        while (off < ub_len(lines) / 2) {
            u64 lp = ub_at(lines, off * 2);
            u64 ll = ub_at(lines, off * 2 + 1);
            if (have_cb == 1) {
                if (quantum != 0 && off % quantum == 0) {
                    u64 fcid = func_lookup(cbp, cbl);
                    if (fcid != 18446744073709551615) {
                        u64 cbargs = ub_new();
                        u64 idxstr = sb_new();
                        u8 nb[24];
                        utoa(origin + off, nb*adr);
                        sb_puts(idxstr, nb*adr);
                        ub_push(cbargs, dup_bytes(cbp, cbl));
                        ub_push(cbargs, cbl);
                        ub_push(cbargs, dup_bytes(sb_ptr(idxstr), sb_len(idxstr)));
                        ub_push(cbargs, sb_len(idxstr));
                        ub_push(cbargs, dup_bytes(lp, ll));
                        ub_push(cbargs, ll);
                        execute_builtin_or_func(cbargs, ub_new(), 0, 0, fcid);
                    }
                }
                off = off + 1;
                continue;
            }
            vars_set_array_elem(namep, namel, origin + off, lp, ll);
            off = off + 1;
        }
    }
    if (namel != 7 || memcmp((u8*)namep, (u8*)"MAPFILE", 7) != 0) {
        if (arr_has_name(namep, namel) == 1) {
            u64 vals = ub_new();
            vars_array_values(namep, namel, vals);
            vars_set_array((u64)"MAPFILE", 7, vals);
        }
    }
    return(0);
}

fn dirstack_init() {
    if (sh:dirstack_ub == 0) { sh:dirstack_ub = ub_new(); }
}

fn sync_dirstack() {
    u64 sb = sb_new();
    u64 i = 0;
    dirstack_init();
    while (i < ub_len(sh:dirstack_ub) / 2) {
        if (i > 0) { sb_putc(sb, 32); }
        sb_putn(sb, ub_at(sh:dirstack_ub, i * 2), ub_at(sh:dirstack_ub, i * 2 + 1));
        i = i + 1;
    }
    vars_set((u64)"DIRSTACK", 8, sb_ptr(sb), sb_len(sb), 0);
}

fn dirstack_push_front(u64 p, u64 l) {
    u64 nu = ub_new();
    u64 i = 0;
    dirstack_init();
    ub_push(nu, dup_bytes(p, l));
    ub_push(nu, l);
    while (i < ub_len(sh:dirstack_ub) / 2) {
        ub_push(nu, ub_at(sh:dirstack_ub, i * 2));
        ub_push(nu, ub_at(sh:dirstack_ub, i * 2 + 1));
        i = i + 1;
    }
    sh:dirstack_ub = nu;
}

fn dirstack_pop_front() -> u64 {
    u64 nu = ub_new();
    u64 i = 1;
    u64 firstp = 0;
    u64 firstl = 0;
    dirstack_init();
    if (ub_len(sh:dirstack_ub) == 0) { return(0); }
    firstp = ub_at(sh:dirstack_ub, 0);
    firstl = ub_at(sh:dirstack_ub, 1);
    sh:ds_p = dup_bytes(firstp, firstl);
    sh:ds_l = firstl;
    while (i < ub_len(sh:dirstack_ub) / 2) {
        ub_push(nu, ub_at(sh:dirstack_ub, i * 2));
        ub_push(nu, ub_at(sh:dirstack_ub, i * 2 + 1));
        i = i + 1;
    }
    sh:dirstack_ub = nu;
    return(1);
}

fn cd_common_set_pwd(u64 oldp, u64 oldl, u64 have_old) {
    u8 newbuf[4096];
    if (have_old == 1) {
        vars_set((u64)"OLDPWD", 6, oldp, oldl, 1);
    }
    if (syscall_error(sys_getcwd(newbuf*adr, 4096)) == 0) {
        vars_set((u64)"PWD", 3, newbuf*adr, strlen(newbuf*adr), 1);
    }
}

fn builtin_pushd(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 no_cd = 0;
    u64 have_dest = 0;
    u64 destp = 0;
    u64 destl = 0;
    u64 i = 1;
    u8 oldbuf[4096];
    u8 newbuf[4096];
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-n") == 1) {
            no_cd = 1;
            i = i + 1;
            continue;
        }
        if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            if (i < na) {
                destp = arg_ptr(args, i);
                destl = arg_len(args, i);
                have_dest = 1;
            }
            break;
        }
        destp = p;
        destl = l;
        have_dest = 1;
        break;
    }
    dirstack_init();
    if (have_dest == 1) {
        u64 dz = dup_bytes(destp, destl);
        if (destl == 1 && byte_at(destp, 0) == 45) {
            vars_get_wrapped((u64)"OLDPWD", 6);
            if (sh:vg_found == 1) {
                dz = dup_bytes(sh:vg_ptr, sh:vg_len);
                destp = dz;
                destl = sh:vg_len;
            } else {
                dz = dup_bytes((u64)"", 0);
                destp = dz;
                destl = 0;
            }
        }
        if (destl == 0) {
            eprint("pushd: OLDPWD not set\n");
            return(1);
        }
        if (no_cd == 1) {
            dirstack_push_front(destp, destl);
            sync_dirstack();
            return(0);
        }
        if (1) {
            u64 r0 = sys_getcwd(oldbuf*adr, 4096);
            u64 r = sys_chdir((u8*)dz);
            if (syscall_error(r0) == 1) {
                eprint("pushd: ");
                eprint_oserr2(0 - r0);
                eprint("\n");
                return(1);
            }
            if (syscall_error(r) == 1) {
                eprint("pushd: ");
                eprint_n(destp, destl);
                eprint(": ");
                eprint_oserr2(0 - r);
                eprint("\n");
                return(1);
            }
            dirstack_push_front(oldbuf*adr, strlen(oldbuf*adr));
            cd_common_set_pwd(oldbuf*adr, strlen(oldbuf*adr), 1);
            sync_dirstack();
            return(0);
        }
    }
    if (ub_len(sh:dirstack_ub) == 0) {
        eprint("pushd: directory stack empty\n");
        return(1);
    }
    if (dirstack_pop_front() == 0) { return(1); }
    if (no_cd == 1) {
        dirstack_push_front(sh:ds_p, sh:ds_l);
        sync_dirstack();
        return(0);
    }
    if (1) {
        u64 r0 = sys_getcwd(oldbuf*adr, 4096);
        u64 nz = dup_bytes(sh:ds_p, sh:ds_l);
        u64 r = sys_chdir((u8*)nz);
        if (syscall_error(r0) == 1 || syscall_error(r) == 1) {
            if (syscall_error(r0) == 1) {
                eprint("pushd: ");
                eprint_oserr2(0 - r0);
                eprint("\n");
            } else {
                eprint("pushd: ");
                eprint_n(sh:ds_p, sh:ds_l);
                eprint(": ");
                eprint_oserr2(0 - r);
                eprint("\n");
            }
            dirstack_push_front(sh:ds_p, sh:ds_l);
            sync_dirstack();
            return(1);
        }
        dirstack_push_front(oldbuf*adr, strlen(oldbuf*adr));
        cd_common_set_pwd(oldbuf*adr, strlen(oldbuf*adr), 1);
        sync_dirstack();
        return(0);
    }
}

fn builtin_popd(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 no_cd = 0;
    u64 i = 1;
    u8 oldbuf[4096];
    while (i < na) {
        if (arg_eq(args, i, "-n") == 1) {
            no_cd = 1;
            i = i + 1;
            continue;
        }
        break;
    }
    dirstack_init();
    if (ub_len(sh:dirstack_ub) == 0) {
        eprint("popd: directory stack empty\n");
        return(1);
    }
    if (dirstack_pop_front() == 0) { return(1); }
    if (no_cd == 1) {
        sync_dirstack();
        return(0);
    }
    if (1) {
        u64 have_old = 0;
        u64 r0 = sys_getcwd(oldbuf*adr, 4096);
        u64 nz = dup_bytes(sh:ds_p, sh:ds_l);
        u64 r = sys_chdir((u8*)nz);
        if (syscall_error(r) == 1) {
            eprint("popd: ");
            eprint_n(sh:ds_p, sh:ds_l);
            eprint(": ");
            eprint_oserr2(0 - r);
            eprint("\n");
            dirstack_push_front(sh:ds_p, sh:ds_l);
            sync_dirstack();
            return(1);
        }
        if (syscall_error(r0) == 0) { have_old = 1; }
        cd_common_set_pwd(oldbuf*adr, strlen(oldbuf*adr), have_old);
        sync_dirstack();
        return(0);
    }
}

fn builtin_dirs(u64 args) -> i64 {
    u8 buf[4096];
    u64 items = sb_new();
    u64 have = 0;
    u64 i = 0;
    dirstack_init();
    if (argc_of(args) > 1 && arg_eq(args, 1, "-c") == 1) {
        sh:dirstack_ub = ub_new();
        sync_dirstack();
        return(0);
    }
    if (syscall_error(sys_getcwd(buf*adr, 4096)) == 0) {
        sb_puts(items, buf*adr);
        have = 1;
    }
    while (i < ub_len(sh:dirstack_ub) / 2) {
        if (have == 1) { sb_putc(items, 32); }
        sb_putn(items, ub_at(sh:dirstack_ub, i * 2), ub_at(sh:dirstack_ub, i * 2 + 1));
        have = 1;
        i = i + 1;
    }
    out_write((u8*)sb_ptr(items), sb_len(items));
    out_char(10);
    return(0);
}

fn print_signal_table2() {
    u64 line = sb_new();
    u64 count = 0;
    u64 n = 1;
    u8 nb[24];
    while (n <= 31) {
        if (signal_name_of(n) == 1) {
            if (count == 5) {
                out_write((u8*)sb_ptr(line), sb_len(line));
                out_char(10);
                store_u64_at((u8*)line, 1, 0);
                count = 0;
            }
            if (count > 0) { sb_putc(line, 9); }
            if (n < 10) { sb_putc(line, 32); }
            utoa(n, nb*adr);
            sb_puts(line, nb*adr);
            sb_puts(line, ") SIG");
            sb_putn(line, sh:signame_p, sh:signame_l);
            count = count + 1;
        }
        n = n + 1;
    }
    if (sb_len(line) > 0) {
        out_write((u8*)sb_ptr(line), sb_len(line));
        out_char(10);
    }
}


fn errno_name_of(u64 e) -> u64 {
    u64 name = (u64)"EIO";
    if (e == 1) { name = (u64)"EPERM"; }
    else if (e == 2) { name = (u64)"ENOENT"; }
    else if (e == 3) { name = (u64)"ESRCH"; }
    else if (e == 4) { name = (u64)"EINTR"; }
    else if (e == 5) { name = (u64)"EIO"; }
    else if (e == 6) { name = (u64)"ENXIO"; }
    else if (e == 7) { name = (u64)"E2BIG"; }
    else if (e == 8) { name = (u64)"ENOEXEC"; }
    else if (e == 9) { name = (u64)"EBADF"; }
    else if (e == 11) { name = (u64)"EAGAIN"; }
    else if (e == 12) { name = (u64)"ENOMEM"; }
    else if (e == 13) { name = (u64)"EACCES"; }
    else if (e == 14) { name = (u64)"EFAULT"; }
    else if (e == 20) { name = (u64)"ENOTDIR"; }
    else if (e == 21) { name = (u64)"EISDIR"; }
    else if (e == 22) { name = (u64)"EINVAL"; }
    else if (e == 24) { name = (u64)"EMFILE"; }
    else if (e == 32) { name = (u64)"EPIPE"; }
    else if (e == 36) { name = (u64)"ENAMETOOLONG"; }
    return(name);
}

fn kill_try(u64 pidbits, i64 signum) -> u64 {
    u64 r = 0;
    if (signum == 0) {
        r = sys_kill(pidbits, 0);
        if (syscall_error(r) == 1) { return(0 - r); }
        return(0);
    }
    if (signum < 1 || signum > 31) { return(999999); }
    r = sys_kill(pidbits, (u64)signum);
    if (syscall_error(r) == 1) { return(0 - r); }
    return(0);
}

fn eprint_kill_err(u64 err) {
    if (err == 999999) {
        eprint("invalid signal");
        return;
    }
    eprint((u8*)errno_name_of(err));
    eprint(": ");
    eprint(strerror(err));
}

fn builtin_kill(u64 args) -> i64 {
    u64 na = argc_of(args);
    i64 signum = 15;
    u64 signal_specified = 0;
    u64 list_mode = 0;
    u64 i = 1;
    u64 done_opts = 0;
    while (i < na && done_opts == 0) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            break;
        }
        if (str_eq_lit(p, l, "-l") == 1 || str_eq_lit(p, l, "--list") == 1) {
            list_mode = 1;
            i = i + 1;
            continue;
        }
        if (str_eq_lit(p, l, "-L") == 1 || str_eq_lit(p, l, "--table") == 1) {
            print_signal_table2();
            return(0);
        }
        if (str_eq_lit(p, l, "-n") == 1) {
            i = i + 1;
            if (i >= na) {
                eprint("kill: -n: option requires an argument\n");
                return(2);
            }
            if (strict_i64(arg_ptr(args, i), arg_len(args, i)) == 1) {
                signum = parse_i64_dec(arg_ptr(args, i), arg_len(args, i));
                signal_specified = 1;
            } else {
                eprint("kill: invalid signal number: ");
                eprint_n(arg_ptr(args, i), arg_len(args, i));
                eprint("\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        if (str_eq_lit(p, l, "-s") == 1 || str_eq_lit(p, l, "--signal") == 1) {
            i = i + 1;
            if (i >= na) {
                eprint("kill: ");
                eprint_n(p, l);
                eprint(": option requires an argument\n");
                return(2);
            }
            if (parse_signal_spec2(arg_ptr(args, i), arg_len(args, i)) == 1) {
                signum = (i64)sh:sig_num;
                signal_specified = 1;
            } else {
                eprint("kill: invalid signal specification: ");
                eprint_n(arg_ptr(args, i), arg_len(args, i));
                eprint("\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        if (l >= 9 && memcmp((u8*)p, (u8*)"--signal=", 9) == 0) {
            if (parse_signal_spec2(p + 9, l - 9) == 1) {
                signum = (i64)sh:sig_num;
                signal_specified = 1;
            } else {
                eprint("kill: invalid signal specification: ");
                eprint_n(p + 9, l - 9);
                eprint("\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 45) {
            eprint("kill: invalid option: ");
            eprint_n(p, l);
            eprint("\n");
            return(2);
        }
        if (l > 1 && byte_at(p, 0) == 45) {
            if (is_all_digits(p + 1, l - 1) == 1) {
                if (signal_specified == 1) { break; }
                signum = (i64)parse_usize_dec(p + 1, l - 1);
                signal_specified = 1;
                i = i + 1;
                continue;
            }
            if (parse_signal_spec2(p + 1, l - 1) == 1) {
                signum = (i64)sh:sig_num;
                signal_specified = 1;
                i = i + 1;
                continue;
            }
            eprint("kill: invalid option: ");
            eprint_n(p, l);
            eprint("\n");
            return(2);
        }
        break;
    }
    if (list_mode == 1) {
        u64 rc = 0;
        u8 nb[24];
        if (i >= na) {
            print_signal_table2();
            return(0);
        }
        while (i < na) {
            if (parse_signal_spec2(arg_ptr(args, i), arg_len(args, i)) == 1) {
                if (signal_name_of(sh:sig_num) == 1) {
                    out_write((u8*)sh:signame_p, sh:signame_l);
                } else {
                    utoa(sh:sig_num, nb*adr);
                    out_str(nb*adr);
                }
                out_char(10);
            } else {
                eprint("kill: invalid signal specification: ");
                eprint_n(arg_ptr(args, i), arg_len(args, i));
                eprint("\n");
                rc = 1;
            }
            i = i + 1;
        }
        return(rc);
    }
    if (i >= na) {
        eprint("kill: usage: kill [-s sigspec | -n signum | -sigspec] pid | jobspec ...\n");
        return(2);
    }
    if (1) {
        u64 rc = 0;
        jobs_tab_init();
        while (i < na) {
            u64 p = arg_ptr(args, i);
            u64 l = arg_len(args, i);
            i = i + 1;
            if (l > 0 && byte_at(p, 0) == 37) {
                u64 id = 0;
                if (l == 1 || (l == 2 && (byte_at(p, 1) == 37 || byte_at(p, 1) == 43))) {
                    id = jobs_max_id();
                } else if (l == 2 && byte_at(p, 1) == 45) {
                    id = jobs_min_id();
                } else if (is_all_digits(p + 1, l - 1) == 1) {
                    id = parse_usize_dec(p + 1, l - 1);
                } else {
                    u64 ji = 0;
                    while (ji < ub_len(sh:jobtab) / 8) {
                        if (ub_at(sh:jobtab, ji * 8 + 4) >= l - 1 && memcmp((u8*)ub_at(sh:jobtab, ji * 8 + 3), (u8*)(p + 1), l - 1) == 0) {
                            id = ub_at(sh:jobtab, ji * 8);
                            break;
                        }
                        ji = ji + 1;
                    }
                }
                if (1) {
                    i64 slot = jobs_find_slot(id);
                    if (slot >= 0) {
                        i64 pg = 0 - (i64)ub_at(sh:jobtab, (u64)slot * 8 + 1);
                        u64 kerr = kill_try((u64)pg, signum);
                        if (kerr != 0) {
                            eprint("kill: (");
                            eprint_n(p, l);
                            eprint(") - ");
                            eprint_kill_err(kerr);
                            eprint("\n");
                            rc = 1;
                        }
                    } else {
                        eprint("kill: ");
                        eprint_n(p, l);
                        eprint(": no such job\n");
                        rc = 1;
                    }
                }
                continue;
            }
            if (strict_i64(p, l) == 0) {
                eprint("kill: ");
                eprint_n(p, l);
                eprint(": invalid pid\n");
                rc = 1;
                continue;
            }
            if (1) {
                i64 pidv = parse_i64_dec(p, l);
                u64 kerr2 = kill_try((u64)pidv, signum);
                if (kerr2 != 0) {
                    eprint("kill: (");
                    eprint_n(p, l);
                    eprint(") - ");
                    eprint_kill_err(kerr2);
                    eprint("\n");
                    rc = 1;
                }
            }
        }
        return(rc);
    }
}

fn builtin_coproc(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 parts = ub_new();
    u64 namep = 0;
    u64 namel = 0;
    u64 have_name = 0;
    u64 i = 1;
    u64 cmd = sb_new();
    u64 first = 1;
    u64 last_idx = 0;
    while (i < na) {
        ub_push(parts, dup_bytes(arg_ptr(args, i), arg_len(args, i)));
        ub_push(parts, arg_len(args, i));
        i = i + 1;
    }
    if (ub_len(parts) / 2 > 0 && str_eq_lit(ub_at(parts, 0), ub_at(parts, 1), "{") == 1) {
        u64 nu = ub_new();
        u64 k = 1;
        while (k < ub_len(parts) / 2) {
            ub_push(nu, ub_at(parts, k * 2));
            ub_push(nu, ub_at(parts, k * 2 + 1));
            k = k + 1;
        }
        parts = nu;
    }
    if (ub_len(parts) / 2 > 0 && str_eq_lit(ub_at(parts, (ub_len(parts) / 2 - 1) * 2), ub_at(parts, (ub_len(parts) / 2 - 1) * 2 + 1), "}") == 1) {
        u64 nu2 = ub_new();
        u64 k2 = 0;
        while (k2 + 1 < ub_len(parts) / 2) {
            ub_push(nu2, ub_at(parts, k2 * 2));
            ub_push(nu2, ub_at(parts, k2 * 2 + 1));
            k2 = k2 + 1;
        }
        parts = nu2;
    }
    if (ub_len(parts) / 2 > 1) {
        u64 p0 = ub_at(parts, 0);
        u64 l0 = ub_at(parts, 1);
        u64 has_eq = 0;
        u64 k3 = 0;
        while (k3 < l0) {
            if (byte_at(p0, k3) == 61) { has_eq = 1; }
            k3 = k3 + 1;
        }
        if (has_eq == 0) {
            namep = dup_bytes(p0, l0);
            namel = l0;
            have_name = 1;
            if (1) {
                u64 nu3 = ub_new();
                u64 k4 = 1;
                while (k4 < ub_len(parts) / 2) {
                    ub_push(nu3, ub_at(parts, k4 * 2));
                    ub_push(nu3, ub_at(parts, k4 * 2 + 1));
                    k4 = k4 + 1;
                }
                parts = nu3;
            }
        }
    }
    i = 0;
    while (i < ub_len(parts) / 2) {
        if (str_eq_lit(ub_at(parts, i * 2), ub_at(parts, i * 2 + 1), "{") == 1) {
            i = i + 1;
            continue;
        }
        if (first == 0) { sb_putc(cmd, 32); }
        first = 0;
        sb_putn(cmd, ub_at(parts, i * 2), ub_at(parts, i * 2 + 1));
        i = i + 1;
    }
    last_idx = last_idx;
    if (1) {
        u64 pid = fork_flush();
        u64 pids = ub_new();
        if (syscall_error(pid) == 1) { return(0); }
        if (pid == 0) {
            if (sh:jobctl_on == 1) { sys_setpgid(0, 0); }
            i64 fd = open_path_flags((u64)"/dev/null", 9, 1, 0);
            if (fd >= 0) { dup_fd_to((u64)fd, 1); }
            shell_exit((i64)execute_script_text(sb_ptr(cmd), sb_len(cmd)));
        }
        ub_push(pids, pid);
        vars_set((u64)"COPROC_PID", 10, dec_dup(pid), strlen((u8*)dec_dup(pid)), 0);
        if (have_name == 1) {
            u64 nm = sb_new();
            sb_putn(nm, namep, namel);
            sb_puts(nm, "_PID");
            vars_set(sb_ptr(nm), sb_len(nm), dec_dup(pid), strlen((u8*)dec_dup(pid)), 0);
        }
    }
    return(0);
}

// ---------- [[ =~ ]] regex engine (mirror of Rust exec.rs) ----------
fn utf8_decode_ub(u64 pptr, u64 plen, u64 offs_ub) -> u64 {
    u64 out = ub_new();
    u64 i = 0;
    if (offs_ub != 0) { ub_push(offs_ub, 0); }
    while (i < plen) {
        u8 b0 = byte_at(pptr, i);
        u64 cp = (u64)b0;
        u64 n = 1;
        if (b0 >= 194 && b0 < 224 && i + 1 < plen && (byte_at(pptr, i + 1) & 192) == 128) {
            cp = (((u64)b0) & 31) << 6 | (((u64)byte_at(pptr, i + 1)) & 63);
            n = 2;
        } else if (b0 >= 224 && b0 < 240 && i + 2 < plen && (byte_at(pptr, i + 1) & 192) == 128 && (byte_at(pptr, i + 2) & 192) == 128) {
            cp = (((u64)b0) & 15) << 12 | ((((u64)byte_at(pptr, i + 1)) & 63) << 6) | (((u64)byte_at(pptr, i + 2)) & 63);
            n = 3;
        } else if (b0 >= 240 && b0 < 248 && i + 3 < plen && (byte_at(pptr, i + 1) & 192) == 128 && (byte_at(pptr, i + 2) & 192) == 128 && (byte_at(pptr, i + 3) & 192) == 128) {
            cp = (((u64)b0) & 7) << 18 | ((((u64)byte_at(pptr, i + 1)) & 63) << 12) | ((((u64)byte_at(pptr, i + 2)) & 63) << 6) | (((u64)byte_at(pptr, i + 3)) & 63);
            n = 4;
        }
        ub_push(out, cp);
        i = i + n;
        if (offs_ub != 0) { ub_push(offs_ub, i); }
    }
    return(out);
}

fn rx_parse_class(u64 pat, u64 start) -> u64 {
    u64 len = ub_len(pat);
    u64 i = start;
    u64 negate = 0;
    u64 ranges = ub_new();
    sh:rx_cls_ok = 0;
    if (i < len && (ub_at(pat, i) == 33 || ub_at(pat, i) == 94)) {
        negate = 1;
        i = i + 1;
    }
    if (i < len && ub_at(pat, i) == 93) {
        ub_push(ranges, 93);
        ub_push(ranges, 93);
        i = i + 1;
    }
    while (i < len && ub_at(pat, i) != 93) {
        u64 sch = 0;
        u64 ech = 0;
        if (ub_at(pat, i) == 92) {
            i = i + 1;
            if (i >= len) { return(0); }
            sch = ub_at(pat, i);
        } else {
            sch = ub_at(pat, i);
        }
        i = i + 1;
        if (i + 1 < len && ub_at(pat, i) == 45 && ub_at(pat, i + 1) != 93) {
            i = i + 1;
            if (ub_at(pat, i) == 92) {
                i = i + 1;
                if (i >= len) { return(0); }
                ech = ub_at(pat, i);
            } else {
                ech = ub_at(pat, i);
            }
            i = i + 1;
            ub_push(ranges, sch);
            ub_push(ranges, ech);
        } else {
            ub_push(ranges, sch);
            ub_push(ranges, sch);
        }
    }
    if (i >= len) { return(0); }
    i = i + 1;
    sh:rx_cls_ranges = ranges;
    sh:rx_cls_neg = negate;
    sh:rx_cls_next = i;
    sh:rx_cls_ok = 1;
    return(1);
}

fn rx_parse_tokens(u64 pat) -> u64 {
    u64 len = ub_len(pat);
    u64 toks = ub_new();
    u64 stack = ub_new();
    u64 i = 0;
    u64 next_group = 0;
    sh:rx_tok = toks;
    while (i < len) {
        u64 kind = 0;
        u64 ch = 0;
        u64 gid = 0;
        u64 ranges = ub_new();
        u64 neg = 0;
        u64 c = ub_at(pat, i);
        u64 is_group = 0;
        if (c == 92) {
            i = i + 1;
            if (i >= len) { return(0); }
            kind = 0;
            ch = ub_at(pat, i);
            i = i + 1;
        } else if (c == 46) {
            kind = 1;
            i = i + 1;
        } else if (c == 91) {
            if (rx_parse_class(pat, i + 1) == 0) { return(0); }
            kind = 2;
            ranges = sh:rx_cls_ranges;
            neg = sh:rx_cls_neg;
            i = sh:rx_cls_next;
        } else if (c == 40) {
            i = i + 1;
            kind = 3;
            gid = next_group;
            next_group = next_group + 1;
            ub_push(stack, gid);
        } else if (c == 41) {
            i = i + 1;
            if (ub_len(stack) == 0) { return(0); }
            kind = 4;
            gid = ub_at(stack, ub_len(stack) - 1);
            store_u64_at((u8*)stack, 1, ub_len(stack) - 1);
        } else {
            kind = 0;
            ch = c;
            i = i + 1;
        }
        if (kind == 3 || kind == 4) { is_group = 1; }
        if (1) {
            u64 quant = 0;
            if (is_group == 0 && i < len && (ub_at(pat, i) == 42 || ub_at(pat, i) == 43 || ub_at(pat, i) == 63)) {
                quant = ub_at(pat, i);
                i = i + 1;
            }
            ub_push(toks, kind);
            ub_push(toks, ch);
            ub_push(toks, gid);
            ub_push(toks, quant);
            ub_push(toks, ranges);
            ub_push(toks, neg);
        }
    }
    return(1);
}

fn rx_match_one(u64 tok, u64 cp) -> u64 {
    u64 kind = ub_at(sh:rx_tok, tok * 6);
    u64 k = 0;
    if (kind == 0) { return(cp == ub_at(sh:rx_tok, tok * 6 + 1)); }
    if (kind == 1) { return(1); }
    if (kind == 2) {
        u64 ranges = ub_at(sh:rx_tok, tok * 6 + 4);
        u64 ok = 0;
        while (k < ub_len(ranges) / 2) {
            if (cp >= ub_at(ranges, k * 2) && cp <= ub_at(ranges, k * 2 + 1)) { ok = 1; break; }
            k = k + 1;
        }
        if (ub_at(sh:rx_tok, tok * 6 + 5) == 1) { return(ok == 0); }
        return(ok);
    }
    return(0);
}

fn rx_match_here(u64 ti, u64 si, u64 anchor_end, u64 match_start) -> u64 {
    u64 ntok = ub_len(sh:rx_tok) / 6;
    u64 tlen = ub_len(sh:rx_text);
    u64 kind = 0;
    u64 quant = 0;
    u64 gid = 0;
    if (ti == ntok) {
        if (anchor_end == 1 && si != tlen) { return(0); }
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_has, 0), 0, 1);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_s, 0), 0, match_start);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_e, 0), 0, si);
        return(1);
    }
    kind = ub_at(sh:rx_tok, ti * 6);
    quant = ub_at(sh:rx_tok, ti * 6 + 3);
    gid = ub_at(sh:rx_tok, ti * 6 + 2);
    if (kind == 3) {
        u64 slot = gid + 1;
        u64 old_has = ub_at(sh:rx_caps_has, slot);
        u64 old_s = ub_at(sh:rx_caps_s, slot);
        u64 old_e = ub_at(sh:rx_caps_e, slot);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_has, 0), slot, 1);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_s, 0), slot, si);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_e, 0), slot, si);
        if (rx_match_here(ti + 1, si, anchor_end, match_start) == 1) { return(1); }
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_has, 0), slot, old_has);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_s, 0), slot, old_s);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_e, 0), slot, old_e);
        return(0);
    }
    if (kind == 4) {
        u64 slot = gid + 1;
        u64 old_has = ub_at(sh:rx_caps_has, slot);
        u64 old_s = ub_at(sh:rx_caps_s, slot);
        u64 old_e = ub_at(sh:rx_caps_e, slot);
        if (old_has == 1) {
            store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_e, 0), slot, si);
        }
        if (rx_match_here(ti + 1, si, anchor_end, match_start) == 1) { return(1); }
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_has, 0), slot, old_has);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_s, 0), slot, old_s);
        store_u64_at((u8*)load_u64_at((u8*)sh:rx_caps_e, 0), slot, old_e);
        return(0);
    }
    if (quant == 42) {
        if (rx_match_here(ti + 1, si, anchor_end, match_start) == 1) { return(1); }
        if (si < tlen && rx_match_one(ti, ub_at(sh:rx_text, si)) == 1) {
            return(rx_match_here(ti, si + 1, anchor_end, match_start));
        }
        return(0);
    }
    if (quant == 43) {
        if (si < tlen && rx_match_one(ti, ub_at(sh:rx_text, si)) == 1) {
            if (rx_match_here(ti + 1, si + 1, anchor_end, match_start) == 1) { return(1); }
            return(rx_match_here(ti, si + 1, anchor_end, match_start));
        }
        return(0);
    }
    if (quant == 63) {
        if (rx_match_here(ti + 1, si, anchor_end, match_start) == 1) { return(1); }
        if (si < tlen && rx_match_one(ti, ub_at(sh:rx_text, si)) == 1) {
            return(rx_match_here(ti + 1, si + 1, anchor_end, match_start));
        }
        return(0);
    }
    if (si < tlen && rx_match_one(ti, ub_at(sh:rx_text, si)) == 1) {
        return(rx_match_here(ti + 1, si + 1, anchor_end, match_start));
    }
    return(0);
}

fn regex_match_into(u64 textp, u64 textl, u64 patp, u64 patl, u64 origp, u64 origl) -> u64 {
    u64 anchor_start = 0;
    u64 anchor_end = 0;
    u64 pp = patp;
    u64 pl = patl;
    u64 text_cps = 0;
    u64 pat_cps = 0;
    u64 groups = 0;
    u64 ntok = 0;
    u64 ti = 0;
    u64 matched = 0;
    u64 start = 0;
    if (pl > 0 && byte_at(pp, 0) == 94) {
        anchor_start = 1;
        pp = pp + 1;
        pl = pl - 1;
    }
    if (pl > 0 && byte_at(pp + pl - 1, 0) == 36) {
        u64 bs = 0;
        u64 kk = pl - 1;
        while (kk > 0 && byte_at(pp, kk - 1) == 92) {
            bs = bs + 1;
            kk = kk - 1;
        }
        if ((bs & 1) == 0) {
            anchor_end = 1;
            pl = pl - 1;
        }
    }
    text_cps = utf8_decode_ub(textp, textl, 0);
    pat_cps = utf8_decode_ub(pp, pl, 0);
    if (rx_parse_tokens(pat_cps) == 0) { return(0); }
    ntok = ub_len(sh:rx_tok) / 6;
    while (ti < ntok) {
        if (ub_at(sh:rx_tok, ti * 6) == 3) { groups = groups + 1; }
        ti = ti + 1;
    }
    sh:rx_text = text_cps;
    sh:rx_caps_s = ub_new();
    sh:rx_caps_e = ub_new();
    sh:rx_caps_has = ub_new();
    ti = 0;
    while (ti < groups + 1) {
        ub_push(sh:rx_caps_s, 0);
        ub_push(sh:rx_caps_e, 0);
        ub_push(sh:rx_caps_has, 0);
        ti = ti + 1;
    }
    if (anchor_start == 1) {
        if (rx_match_here(0, 0, anchor_end, 0) == 1) { matched = 1; }
    } else {
        while (start <= ub_len(text_cps)) {
            if (rx_match_here(0, start, anchor_end, start) == 1) {
                matched = 1;
                break;
            }
            start = start + 1;
        }
    }
    if (matched == 0) { return(0); }
    if (1) {
        u64 offs = ub_new();
        u64 vals = ub_new();
        u64 slot = 0;
        utf8_decode_ub(origp, origl, offs);
        while (slot < groups + 1) {
            if (ub_at(sh:rx_caps_has, slot) == 1) {
                u64 cs = ub_at(sh:rx_caps_s, slot);
                u64 ce = ub_at(sh:rx_caps_e, slot);
                u64 bs2 = ub_at(offs, cs);
                u64 be2 = ub_at(offs, ce);
                ub_push(vals, dup_bytes(origp + bs2, be2 - bs2));
                ub_push(vals, be2 - bs2);
            } else {
                ub_push(vals, dup_bytes((u64)"", 0));
                ub_push(vals, 0);
            }
            slot = slot + 1;
        }
        vars_set_array((u64)"BASH_REMATCH", 12, vals);
    }
    return(1);
}

// ---------- getopt builtin ----------
fn getopt_quote(u64 outb, u64 pptr, u64 plen) {
    u64 i = 0;
    sb_putc(outb, 39);
    while (i < plen) {
        u8 c = byte_at(pptr, i);
        if (c == 39) {
            sb_puts(outb, "'\\''");
        } else {
            sb_putc(outb, c);
        }
        i = i + 1;
    }
    sb_putc(outb, 39);
}

fn builtin_getopt(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 optstringp = dup_bytes((u64)"", 0);
    u64 optstringl = 0;
    u64 longoptsp = dup_bytes((u64)"", 0);
    u64 longoptsl = 0;
    u64 i = 1;
    u64 result = ub_new();
    u64 params = ub_new();
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "-o") == 1) {
            i = i + 1;
            if (i < na) {
                optstringp = dup_bytes(arg_ptr(args, i), arg_len(args, i));
                optstringl = arg_len(args, i);
            }
        } else if (str_eq_lit(p, l, "--long") == 1) {
            i = i + 1;
            if (i < na) {
                longoptsp = dup_bytes(arg_ptr(args, i), arg_len(args, i));
                longoptsl = arg_len(args, i);
            }
        } else if (str_eq_lit(p, l, "--") == 1) {
            i = i + 1;
            break;
        } else if (l > 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 111) {
            optstringp = dup_bytes(p + 2, l - 2);
            optstringl = l - 2;
        } else if (l >= 7 && memcmp((u8*)p, (u8*)"--long=", 7) == 0) {
            longoptsp = dup_bytes(p + 7, l - 7);
            longoptsl = l - 7;
        }
        i = i + 1;
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        if (str_eq_lit(p, l, "--") == 1) {
            ub_push(result, dup_bytes((u64)"--", 2));
            ub_push(result, 2);
            i = i + 1;
            while (i < na) {
                ub_push(params, dup_bytes(arg_ptr(args, i), arg_len(args, i)));
                ub_push(params, arg_len(args, i));
                i = i + 1;
            }
            break;
        }
        if (l >= 2 && byte_at(p, 0) == 45 && byte_at(p, 1) == 45) {
            u64 namep = p + 2;
            u64 namel = l - 2;
            u64 segs = 0;
            u64 segb = 0;
            u64 found = 0;
            u64 has_arg = 0;
            while (segb <= longoptsl) {
                u64 segend = segb;
                u64 segl = 0;
                u64 nm_len = 0;
                while (segend < longoptsl && byte_at(longoptsp, segend) != 44) { segend = segend + 1; }
                segl = segend - segb;
                nm_len = segl;
                if (nm_len > 0 && byte_at(longoptsp, segb + nm_len - 1) == 58) { nm_len = nm_len - 1; }
                if (segl > 0 && nm_len == namel && memcmp((u8*)(longoptsp + segb), (u8*)namep, namel) == 0) {
                    found = 1;
                    if (segl > nm_len) { has_arg = 1; }
                    break;
                }
                if (segend >= longoptsl) { break; }
                segb = segend + 1;
                segs = segs;
            }
            segs = segs;
            if (found == 1) {
                u64 item = sb_new();
                sb_puts(item, "--");
                sb_putn(item, namep, namel);
                ub_push(result, dup_bytes(sb_ptr(item), sb_len(item)));
                ub_push(result, sb_len(item));
                if (has_arg == 1) {
                    i = i + 1;
                    if (i < na) {
                        u64 q = sb_new();
                        getopt_quote(q, arg_ptr(args, i), arg_len(args, i));
                        ub_push(result, dup_bytes(sb_ptr(q), sb_len(q)));
                        ub_push(result, sb_len(q));
                    }
                }
            } else {
                eprint("getopt: unrecognized option '");
                eprint_n(p, l);
                eprint("'\n");
                return(1);
            }
        } else if (l > 1 && byte_at(p, 0) == 45) {
            u64 k = 1;
            u64 stop = 0;
            while (k < l && stop == 0) {
                u8 c = byte_at(p, k);
                u64 found = 0;
                u64 has_arg = 0;
                u64 oi = 0;
                while (oi < optstringl) {
                    if (byte_at(optstringp, oi) == c) {
                        found = 1;
                        if (oi + 1 < optstringl && byte_at(optstringp, oi + 1) == 58) { has_arg = 1; }
                        break;
                    }
                    oi = oi + 1;
                }
                if (found == 0) {
                    eprint("getopt: invalid option -- '");
                    eprint_n(p + k, 1);
                    eprint("'\n");
                    return(1);
                }
                if (1) {
                    u64 item2 = sb_new();
                    sb_putc(item2, 45);
                    sb_putc(item2, c);
                    ub_push(result, dup_bytes(sb_ptr(item2), sb_len(item2)));
                    ub_push(result, sb_len(item2));
                }
                if (has_arg == 1) {
                    if (k + 1 < l) {
                        u64 q2 = sb_new();
                        getopt_quote(q2, p + k + 1, l - k - 1);
                        ub_push(result, dup_bytes(sb_ptr(q2), sb_len(q2)));
                        ub_push(result, sb_len(q2));
                    } else {
                        i = i + 1;
                        if (i < na) {
                            u64 q3 = sb_new();
                            getopt_quote(q3, arg_ptr(args, i), arg_len(args, i));
                            ub_push(result, dup_bytes(sb_ptr(q3), sb_len(q3)));
                            ub_push(result, sb_len(q3));
                        }
                    }
                    stop = 1;
                    break;
                }
                k = k + 1;
            }
        } else {
            ub_push(params, dup_bytes(p, l));
            ub_push(params, l);
        }
        i = i + 1;
    }
    if (1) {
        u64 k = 0;
        u64 first = 1;
        u64 outb = sb_new();
        while (k < ub_len(result) / 2) {
            if (first == 0) { sb_putc(outb, 32); }
            first = 0;
            sb_putn(outb, ub_at(result, k * 2), ub_at(result, k * 2 + 1));
            k = k + 1;
        }
        k = 0;
        while (k < ub_len(params) / 2) {
            if (first == 0) { sb_putc(outb, 32); }
            first = 0;
            getopt_quote(outb, ub_at(params, k * 2), ub_at(params, k * 2 + 1));
            k = k + 1;
        }
        out_write((u8*)sb_ptr(outb), sb_len(outb));
        out_char(10);
    }
    return(0);
}

// ---------- lem environment manager ----------
fn lem_set_err(u64 p, u64 l) {
    sh:lem_errp = dup_bytes(p, l);
    sh:lem_errl = l;
}

fn lem_set_err_sb(u64 sb) {
    lem_set_err(sb_ptr(sb), sb_len(sb));
}

fn lem_err_named(u64 what_p, u64 what_l, u64 name_p, u64 name_l) -> u64 {
    u64 sb = sb_new();
    sb_putn(sb, what_p, what_l);
    sb_putn(sb, name_p, name_l);
    sb_putc(sb, 39);
    lem_set_err_sb(sb);
    return(0);
}

fn lem_getenv(u64 p, u64 l) -> u64 {
    if (map_get(sh:m_exported, p, l) == 1) {
        return(dup_bytes(sh:gm_vptr, sh:gm_vlen));
    }
    return(0);
}

fn lem_dir_sb() -> u64 {
    u64 sb = sb_new();
    u64 home = lem_getenv((u64)"LEM_HOME", 8);
    if (home != 0 && strlen((u8*)home) > 0) {
        sb_puts(sb, home);
        return(sb);
    }
    home = lem_getenv((u64)"HOME", 4);
    if (home != 0 && strlen((u8*)home) > 0) {
        sb_puts(sb, home);
        sb_puts(sb, "/.lem");
        return(sb);
    }
    sb_puts(sb, ".lem");
    return(sb);
}

fn lem_envs_dir_sb() -> u64 {
    u64 sb = lem_dir_sb();
    sb_puts(sb, "/envs");
    return(sb);
}

fn lem_env_path_sb(u64 np3, u64 nl3) -> u64 {
    u64 sb = lem_envs_dir_sb();
    sb_putc(sb, 47);
    sb_putn(sb, np3, nl3);
    return(sb);
}

fn lem_file_path_sb(u64 np3, u64 nl3, u8* suffix) -> u64 {
    u64 sb = lem_env_path_sb(np3, nl3);
    sb_putc(sb, 47);
    sb_puts(sb, suffix);
    return(sb);
}

fn lem_validate_name2(u64 np3, u64 nl3) -> u64 {
    u64 i = 0;
    if (nl3 == 0 || nl3 > 64) {
        return(lem_err_named((u64)"invalid environment name '", 26, np3, nl3));
    }
    if (str_eq_lit(np3, nl3, ".") == 1 || str_eq_lit(np3, nl3, "..") == 1) {
        return(lem_err_named((u64)"invalid environment name '", 26, np3, nl3));
    }
    if (byte_at(np3, 0) == 46 || byte_at(np3, 0) == 45) {
        return(lem_err_named((u64)"invalid environment name '", 26, np3, nl3));
    }
    while (i < nl3) {
        u8 c = byte_at(np3, i);
        if ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 45 || c == 46) {
        } else {
            return(lem_err_named((u64)"invalid environment name '", 26, np3, nl3));
        }
        i = i + 1;
    }
    return(1);
}

fn lem_validate_package2(u64 p, u64 l) -> u64 {
    u64 i = 0;
    if (l == 0 || l > 256) {
        return(lem_err_named((u64)"invalid package '", 17, p, l));
    }
    while (i < l) {
        u8 c = byte_at(p, i);
        if (c == 32 || c == 9 || c == 10 || c == 13 || c < 32 || c == 127) {
            return(lem_err_named((u64)"invalid package '", 17, p, l));
        }
        i = i + 1;
    }
    return(1);
}

fn lem_validate_var_name2(u64 p, u64 l) -> u64 {
    u64 i = 0;
    if (l == 0) {
        lem_set_err((u64)"empty variable name", 19);
        return(0);
    }
    if ((byte_at(p, 0) >= 65 && byte_at(p, 0) <= 90) || (byte_at(p, 0) >= 97 && byte_at(p, 0) <= 122) || byte_at(p, 0) == 95) {
    } else {
        return(lem_err_named((u64)"invalid variable name '", 23, p, l));
    }
    while (i < l) {
        u8 c = byte_at(p, i);
        if ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95) {
        } else {
            return(lem_err_named((u64)"invalid variable name '", 23, p, l));
        }
        i = i + 1;
    }
    return(1);
}

fn lem_validate_value2(u64 p, u64 l) -> u64 {
    u64 i = 0;
    while (i < l) {
        u8 c = byte_at(p, i);
        if (c == 10 || c == 13 || c == 0 || (c < 32 && c != 9) || c == 127) {
            lem_set_err((u64)"variable value contains a control character", 43);
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn lem_vars_get(u64 vars, u64 kp, u64 kl) -> u64 {
    u64 i = 0;
    while (i < ub_len(vars) / 4) {
        if (ub_at(vars, i * 4 + 1) == kl && (kl == 0 || memcmp((u8*)ub_at(vars, i * 4), (u8*)kp, kl) == 0)) {
            sh:lv_p = ub_at(vars, i * 4 + 2);
            sh:lv_l = ub_at(vars, i * 4 + 3);
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn lem_vars_set(u64 vars, u64 kp, u64 kl, u64 vp, u64 vl) {
    u64 i = 0;
    while (i < ub_len(vars) / 4) {
        if (ub_at(vars, i * 4 + 1) == kl && (kl == 0 || memcmp((u8*)ub_at(vars, i * 4), (u8*)kp, kl) == 0)) {
            store_u64_at((u8*)load_u64_at((u8*)vars, 0), i * 4 + 2, dup_bytes(vp, vl));
            store_u64_at((u8*)load_u64_at((u8*)vars, 0), i * 4 + 3, vl);
            return;
        }
        i = i + 1;
    }
    ub_push(vars, dup_bytes(kp, kl));
    ub_push(vars, kl);
    ub_push(vars, dup_bytes(vp, vl));
    ub_push(vars, vl);
}

fn lem_vars_from_env() -> u64 {
    u64 vars = ub_new();
    u64 keys = ub_new();
    u64 k = 0;
    map_collect_keys(sh:m_exported, keys);
    while (k < ub_len(keys) / 2) {
        u64 kp = ub_at(keys, k * 2);
        u64 kl = ub_at(keys, k * 2 + 1);
        if (map_get(sh:m_exported, kp, kl) == 1) {
            ub_push(vars, dup_bytes(kp, kl));
            ub_push(vars, kl);
            ub_push(vars, dup_bytes(sh:gm_vptr, sh:gm_vlen));
            ub_push(vars, sh:gm_vlen);
        }
        k = k + 1;
    }
    return(vars);
}

fn lem_mkdir_all(u64 pathp, u64 pathl) -> u64 {
    u64 i = 0;
    u64 zp = dup_bytes(pathp, pathl);
    u64 start = 0;
    if (pathl > 0 && byte_at(zp, 0) == 47) {
        start = 1;
    }
    while (i <= pathl) {
        if (i == pathl || byte_at(zp, i) == 47) {
            if (i > start || i == pathl) {
                u64 pre = dup_bytes(zp, i);
                if (strlen((u8*)pre) > 0) {
                    sys_mkdir((u8*)pre, 511);
                }
            }
            start = i + 1;
        }
        i = i + 1;
    }
    return(1);
}

fn lem_atomic_write(u64 pathp, u64 pathl, u64 contentp, u64 contentl) -> u64 {
    u64 parent = sb_new();
    u64 base = sb_new();
    u64 tmp = sb_new();
    u64 fd = 0;
    u64 i = 0;
    u64 last_slash = 18446744073709551615;
    u64 pid = sys_getpid();
    u8 nb[24];
    while (i < pathl) {
        if (byte_at(pathp, i) == 47) { last_slash = i; }
        i = i + 1;
    }
    if (last_slash == 18446744073709551615) {
        sb_puts(base, "file");
        sb_putn(base, pathp, pathl);
    } else {
        sb_putn(parent, pathp, last_slash);
        sb_putn(base, pathp + last_slash + 1, pathl - last_slash - 1);
    }
    if (sb_len(parent) > 0) {
        lem_mkdir_all(sb_ptr(parent), sb_len(parent));
        sb_putn(tmp, pathp, last_slash);
        sb_putc(tmp, 47);
    }
    sb_putc(tmp, 46);
    sb_putn(tmp, sb_ptr(base), sb_len(base));
    sb_putc(tmp, 46);
    utoa(pid, nb*adr);
    sb_puts(tmp, nb*adr);
    sb_putc(tmp, 46);
    sh:lem_tmpn = sh:lem_tmpn + 1;
    utoa(sh:lem_tmpn, nb*adr);
    sb_puts(tmp, nb*adr);
    fd = open_path_flags(sb_ptr(tmp), sb_len(tmp), (1 | 64 | 512), 384);
    if (fd < 0) {
        u64 sb2 = sb_new();
        sb_puts(sb2, "cannot create ");
        sb_putn(sb2, sb_ptr(tmp), sb_len(tmp));
        sb_puts(sb2, ": ");
        os_err_sb(sb2, sh:oe_errno);
        lem_set_err_sb(sb2);
        return(0);
    }
    if (1) {
        u64 werr = write_all((u64)fd, contentp, contentl);
        if (werr != 0) {
            u64 sb3 = sb_new();
            sys_close((u64)fd);
            sb_puts(sb3, "cannot write ");
            sb_putn(sb3, sb_ptr(tmp), sb_len(tmp));
            sb_puts(sb3, ": ");
            os_err_sb(sb3, werr);
            lem_set_err_sb(sb3);
            return(0);
        }
    }
    sys_fsync((u64)fd);
    sys_close((u64)fd);
    if (1) {
        u64 zp = dup_bytes(sb_ptr(tmp), sb_len(tmp));
        u64 dp = dup_bytes(pathp, pathl);
        u64 r = sys_rename((u8*)zp, (u8*)dp);
        if (syscall_error(r) == 1) {
            u64 sb4 = sb_new();
            sb_puts(sb4, "cannot replace ");
            sb_putn(sb4, pathp, pathl);
            sb_puts(sb4, ": ");
            os_err_sb(sb4, 0 - r);
            lem_set_err_sb(sb4);
            return(0);
        }
    }
    return(1);
}

fn lem_next_line(u64 contentp, u64 contentl, u64 pos) -> u64 {
    u64 end = pos;
    u64 linel = 0;
    while (end < contentl && byte_at(contentp, end) != 10) { end = end + 1; }
    linel = end - pos;
    if (linel > 0 && byte_at(contentp, pos + linel - 1) == 13) { linel = linel - 1; }
    sh:ll_start = pos;
    sh:ll_len = linel;
    if (end < contentl) { return(end + 1); }
    return(end);
}

fn trim_span(u64 p, u64 l) -> u64 {
    u64 a = 0;
    u64 b = l;
    while (a < b && (byte_at(p, a) == 32 || byte_at(p, a) == 9 || byte_at(p, a) == 10 || byte_at(p, a) == 13)) { a = a + 1; }
    while (b > a && (byte_at(p, b - 1) == 32 || byte_at(p, b - 1) == 9 || byte_at(p, b - 1) == 10 || byte_at(p, b - 1) == 13)) { b = b - 1; }
    sh:tr_off = a;
    return(b - a);
}

fn lem_read_entries(u64 pathp, u64 pathl) -> u64 {
    u64 out = ub_new();
    u64 content = read_file_sb(pathp, pathl);
    u64 pos = 0;
    if (content == 0) { return(out); }
    if (1) {
        u64 cp = sb_ptr(content);
        u64 cl = sb_len(content);
        while (pos < cl) {
            u64 nxt = lem_next_line(cp, cl, pos);
            u64 tl = trim_span(cp + sh:ll_start, sh:ll_len);
            u64 tp = cp + sh:ll_start + sh:tr_off;
            if (tl > 0 && byte_at(tp, 0) != 35) {
                ub_push(out, dup_bytes(tp, tl));
                ub_push(out, tl);
            }
            pos = nxt;
        }
    }
    return(out);
}

fn lem_write_entries(u64 pathp, u64 pathl, u64 entries) -> u64 {
    u64 content = sb_new();
    u64 i = 0;
    while (i < ub_len(entries) / 2) {
        if (i > 0) { sb_putc(content, 10); }
        sb_putn(content, ub_at(entries, i * 2), ub_at(entries, i * 2 + 1));
        i = i + 1;
    }
    if (sb_len(content) > 0) { sb_putc(content, 10); }
    return(lem_atomic_write(pathp, pathl, sb_ptr(content), sb_len(content)));
}

fn lem_invalidate_cache(u64 np3, u64 nl3) {
    u64 path = lem_file_path_sb(np3, nl3, (u8*)"cache");
    u64 zp = dup_bytes(sb_ptr(path), sb_len(path));
    sys_unlink((u8*)zp);
}

fn lem_expand_dollar(u64 vars, u64 outb, u64 pptr, u64 plen, u64 idx) -> u64 {
    u64 braced = 0;
    u64 var = sb_new();
    if (idx < plen && byte_at(pptr, idx) == 36) {
        sb_putc(outb, 36);
        return(idx + 1);
    }
    if (idx < plen && byte_at(pptr, idx) == 123) {
        braced = 1;
        idx = idx + 1;
    }
    while (idx < plen) {
        u8 c = byte_at(pptr, idx);
        idx = idx + 1;
        if (braced == 1 && c == 125) { break; }
        if (braced == 0 && ((c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95) == 0) {
            sb_putc(outb, c);
            break;
        }
        sb_putc(var, c);
    }
    if (lem_validate_var_name2(sb_ptr(var), sb_len(var)) == 1) {
        if (lem_vars_get(vars, sb_ptr(var), sb_len(var)) == 1) {
            sb_putn(outb, sh:lv_p, sh:lv_l);
        }
    } else {
        sb_putc(outb, 36);
        if (braced == 1) {
            sb_putc(outb, 123);
            sb_putn(outb, sb_ptr(var), sb_len(var));
            sb_putc(outb, 125);
        } else {
            sb_putn(outb, sb_ptr(var), sb_len(var));
        }
    }
    return(idx);
}

fn lem_expand_refs(u64 vars, u64 pptr, u64 plen) -> u64 {
    u64 outb = sb_new();
    u64 i = 0;
    while (i < plen) {
        u8 c = byte_at(pptr, i);
        i = i + 1;
        if (c == 36) {
            i = lem_expand_dollar(vars, outb, pptr, plen, i);
        } else {
            sb_putc(outb, c);
        }
    }
    return(outb);
}

fn lem_parse_value(u64 rawp, u64 rawl, u64 vars) -> u64 {
    u64 tl = trim_span(rawp, rawl);
    u64 rp = rawp + sh:tr_off;
    u64 outb = sb_new();
    sh:pv_p = 0;
    sh:pv_l = 0;
    if (tl >= 2 && byte_at(rp, 0) == 39 && byte_at(rp, tl - 1) == 39) {
        u64 i = 1;
        while (i < tl - 1) {
            u8 c = byte_at(rp, i);
            i = i + 1;
            if (c == 92) {
                if (i < tl - 1) {
                    u8 nc = byte_at(rp, i);
                    i = i + 1;
                    if (nc == 39 || nc == 92) {
                        sb_putc(outb, nc);
                    } else {
                        sb_putc(outb, 92);
                        sb_putc(outb, nc);
                    }
                } else {
                    sb_putc(outb, 92);
                }
            } else {
                sb_putc(outb, c);
            }
        }
        if (lem_validate_value2(sb_ptr(outb), sb_len(outb)) == 0) { return(0); }
        sh:pv_p = dup_bytes(sb_ptr(outb), sb_len(outb));
        sh:pv_l = sb_len(outb);
        return(1);
    }
    if (tl >= 2 && byte_at(rp, 0) == 34 && byte_at(rp, tl - 1) == 34) {
        u64 i = 1;
        while (i < tl - 1) {
            u8 c = byte_at(rp, i);
            i = i + 1;
            if (c == 92) {
                if (i < tl - 1) {
                    u8 nc = byte_at(rp, i);
                    i = i + 1;
                    if (nc == 116) { sb_putc(outb, 9); }
                    else if (nc == 34) { sb_putc(outb, 34); }
                    else if (nc == 92) { sb_putc(outb, 92); }
                    else if (nc == 36) { sb_putc(outb, 36); }
                    else {
                        sb_putc(outb, 92);
                        sb_putc(outb, nc);
                    }
                } else {
                    sb_putc(outb, 92);
                }
            } else if (c == 36) {
                i = lem_expand_dollar(vars, outb, rp, tl - 1, i);
            } else {
                sb_putc(outb, c);
            }
        }
        if (lem_validate_value2(sb_ptr(outb), sb_len(outb)) == 0) { return(0); }
        sh:pv_p = dup_bytes(sb_ptr(outb), sb_len(outb));
        sh:pv_l = sb_len(outb);
        return(1);
    }
    outb = lem_expand_refs(vars, rp, tl);
    if (lem_validate_value2(sb_ptr(outb), sb_len(outb)) == 0) { return(0); }
    sh:pv_p = dup_bytes(sb_ptr(outb), sb_len(outb));
    sh:pv_l = sb_len(outb);
    return(1);
}

fn lem_parse_var_lines(u64 contentp, u64 contentl, u64 current) -> u64 {
    u64 overlay = ub_new();
    u64 pos = 0;
    u64 lineno = 1;
    while (pos < contentl) {
        u64 nxt = lem_next_line(contentp, contentl, pos);
        u64 tl = trim_span(contentp + sh:ll_start, sh:ll_len);
        u64 tp = contentp + sh:ll_start + sh:tr_off;
        if (tl > 0 && byte_at(tp, 0) != 35) {
            u64 tp2 = tp;
            u64 tl2 = tl;
            u64 eq = 18446744073709551615;
            u64 k = 0;
            u8 nb[24];
            if (tl2 > 7 && memcmp((u8*)tp2, (u8*)"export ", 7) == 0) {
                tp2 = tp2 + 7;
                tl2 = tl2 - 7;
                while (tl2 > 0 && (byte_at(tp2, 0) == 32 || byte_at(tp2, 0) == 9)) {
                    tp2 = tp2 + 1;
                    tl2 = tl2 - 1;
                }
            }
            while (k < tl2) {
                if (byte_at(tp2, k) == 61) { eq = k; break; }
                k = k + 1;
            }
            if (eq == 18446744073709551615) {
                u64 sb2 = sb_new();
                sb_puts(sb2, "vars line ");
                utoa(lineno, nb*adr);
                sb_puts(sb2, nb*adr);
                sb_puts(sb2, ": expected KEY=VALUE");
                lem_set_err_sb(sb2);
                return(0);
            }
            if (1) {
                u64 kl = trim_span(tp2, eq);
                u64 kp = tp2 + sh:tr_off;
                u64 vl = trim_span(tp2 + eq + 1, tl2 - eq - 1);
                u64 vp = tp2 + eq + 1 + sh:tr_off;
                if (lem_validate_var_name2(kp, kl) == 0) { return(0); }
                if (lem_parse_value(vp, vl, current) == 0) { return(0); }
                lem_vars_set(current, kp, kl, sh:pv_p, sh:pv_l);
                lem_vars_set(overlay, kp, kl, sh:pv_p, sh:pv_l);
            }
        }
        pos = nxt;
        lineno = lineno + 1;
    }
    sh:lem_overlay = overlay;
    return(1);
}

fn lem_read_config(u64 np3, u64 nl3) -> u64 {
    u64 map = map_new();
    u64 path = lem_file_path_sb(np3, nl3, (u8*)"config");
    u64 content = read_file_sb(sb_ptr(path), sb_len(path));
    u64 pos = 0;
    if (content == 0) { return(map); }
    if (1) {
        u64 cp = sb_ptr(content);
        u64 cl = sb_len(content);
        while (pos < cl) {
            u64 nxt = lem_next_line(cp, cl, pos);
            u64 tl = trim_span(cp + sh:ll_start, sh:ll_len);
            u64 tp = cp + sh:ll_start + sh:tr_off;
            if (tl > 0 && byte_at(tp, 0) != 35) {
                u64 eq = 18446744073709551615;
                u64 k = 0;
                while (k < tl) {
                    if (byte_at(tp, k) == 61) { eq = k; break; }
                    k = k + 1;
                }
                if (eq != 18446744073709551615) {
                    u64 kl = trim_span(tp, eq);
                    u64 kp = tp + sh:tr_off;
                    u64 vl = trim_span(tp + eq + 1, tl - eq - 1);
                    u64 vp = tp + eq + 1 + sh:tr_off;
                    map_set(map, dup_bytes(kp, kl), kl, dup_bytes(vp, vl), vl);
                }
            }
            pos = nxt;
        }
    }
    return(map);
}

fn lem_is_nixos() -> u64 {
    u64 st = stat_buf((u64)"/run/current-system", 19, 1);
    return(sh:st_found);
}

fn lem_is_gentoo() -> u64 {
    u64 st = stat_buf((u64)"/etc/gentoo-release", 19, 1);
    return(sh:st_found);
}

fn lem_backend_str(u64 backend) -> u64 {
    if (backend == 0) { return((u64)"nix-shell"); }
    if (backend == 1) { return((u64)"nix-flake"); }
    if (backend == 2) { return((u64)"gentoo"); }
    return((u64)"generic");
}

fn lem_backend_for(u64 config) -> u64 {
    u64 bv = lem_getenv_map(config, (u64)"backend", 7);
    u64 b = 3;
    if (bv == 0) {
        if (lem_is_nixos() == 1) { b = 0; }
        else if (lem_is_gentoo() == 1) { b = 2; }
        else { b = 3; }
        sh:lem_backend = b;
        return(1);
    }
    if (str_eq_lit(bv, strlen((u8*)bv), "nix") == 1 || str_eq_lit(bv, strlen((u8*)bv), "nix-shell") == 1) { b = 0; }
    else if (str_eq_lit(bv, strlen((u8*)bv), "flake") == 1 || str_eq_lit(bv, strlen((u8*)bv), "nix-flake") == 1) { b = 1; }
    else if (str_eq_lit(bv, strlen((u8*)bv), "gentoo") == 1) { b = 2; }
    else if (str_eq_lit(bv, strlen((u8*)bv), "generic") == 1 || str_eq_lit(bv, strlen((u8*)bv), "none") == 1) { b = 3; }
    else {
        u64 sb = sb_new();
        sb_puts(sb, "unknown lem backend '");
        sb_puts(sb, bv);
        sb_putc(sb, 39);
        lem_set_err_sb(sb);
        return(0);
    }
    sh:lem_backend = b;
    return(1);
}

fn lem_getenv_map(u64 config, u64 kp, u64 kl) -> u64 {
    if (map_get(config, kp, kl) == 1) {
        return(dup_bytes(sh:gm_vptr, sh:gm_vlen));
    }
    return(0);
}

fn lem_manifest_hash(u64 np3, u64 nl3) -> u64 {
    u64 data = sb_new();
    u64 names[3];
    u64 ni = 0;
    u64 h = 14695981039346656037;
    u8* hd = (u8*)"0123456789abcdef";
    u64 outb = sb_new();
    u8 rev[16];
    u64 rn = 0;
    names[0] = (u64)"config";
    names[1] = (u64)"packages";
    names[2] = (u64)"vars";
    while (ni < 3) {
        u64 path = lem_file_path_sb(np3, nl3, (u8*)names[ni]);
        u64 content = read_file_sb(sb_ptr(path), sb_len(path));
        if (content != 0) {
            u64 k = 0;
            while (k < sb_len(content)) {
                h = h ^ (u64)sb_byte(content, k);
                h = h * 1099511628211;
                k = k + 1;
            }
        }
        h = h ^ 0;
        h = h * 1099511628211;
        ni = ni + 1;
    }
    if (h == 0) {
        sb_puts(outb, "0000000000000000");
        return(dup_bytes(sb_ptr(outb), sb_len(outb)));
    }
    while (h != 0) {
        rev[rn] = hd[h & 15];
        rn = rn + 1;
        h = h >> 4;
    }
    while (rn < 16) {
        sb_putc(outb, 48);
        rn = rn + 1;
    }
    while (rn > 0) {
        rn = rn - 1;
        sb_putc(outb, rev[rn]);
    }
    return(dup_bytes(sb_ptr(outb), sb_len(outb)));
}

fn lem_read_cache(u64 np3, u64 nl3, u64 expected) -> u64 {
    u64 path = lem_file_path_sb(np3, nl3, (u8*)"cache");
    u64 content = read_file_sb(sb_ptr(path), sb_len(path));
    u64 vars = ub_new();
    u64 pos = 0;
    u64 first = 1;
    if (content == 0) { return(0); }
    if (1) {
        u64 cp = sb_ptr(content);
        u64 cl = sb_len(content);
        while (pos < cl) {
            u64 nxt = lem_next_line(cp, cl, pos);
            u64 lp = cp + sh:ll_start;
            u64 ll = sh:ll_len;
            if (first == 1) {
                first = 0;
                if (ll < 15 || memcmp((u8*)lp, (u8*)"# lem-cache-v2:", 15) != 0) { return(0); }
                if (memcmp((u8*)(lp + 15), (u8*)expected, strlen((u8*)expected)) != 0 || ll - 15 != strlen((u8*)expected)) { return(0); }
            } else if (ll == 0 || byte_at(lp, 0) == 35) {
            } else {
                u64 eq = 18446744073709551615;
                u64 k = 0;
                while (k < ll) {
                    if (byte_at(lp, k) == 61) { eq = k; break; }
                    k = k + 1;
                }
                if (eq == 18446744073709551615) { return(0); }
                if (lem_validate_var_name2(lp, eq) == 0) { return(0); }
                if (lem_validate_value2(lp + eq + 1, ll - eq - 1) == 0) { return(0); }
                lem_vars_set(vars, lp, eq, lp + eq + 1, ll - eq - 1);
            }
            pos = nxt;
        }
        if (first == 1) { return(0); }
    }
    return(vars);
}

fn lem_write_cache(u64 np3, u64 nl3, u64 hashp, u64 vars) -> u64 {
    u64 content = sb_new();
    u64 path = lem_file_path_sb(np3, nl3, (u8*)"cache");
    u64 i = 0;
    sb_puts(content, "# lem-cache-v2:");
    sb_puts(content, hashp);
    sb_putc(content, 10);
    while (i < ub_len(vars) / 4) {
        sb_putn(content, ub_at(vars, i * 4), ub_at(vars, i * 4 + 1));
        sb_putc(content, 61);
        sb_putn(content, ub_at(vars, i * 4 + 2), ub_at(vars, i * 4 + 3));
        sb_putc(content, 10);
        i = i + 1;
    }
    return(lem_atomic_write(sb_ptr(path), sb_len(path), sb_ptr(content), sb_len(content)));
}

fn lem_want_nix_var(u64 kp, u64 kl) -> u64 {
    u64 names = ub_new();
    u64 prefixes = ub_new();
    u64 i = 0;
    u64 lst = (u64)"PATH,LD_LIBRARY_PATH,LIBRARY_PATH,PKG_CONFIG_PATH,PKG_CONFIG_LIBDIR,PKG_CONFIG_SYSROOT_DIR,MANPATH,INFOPATH,CPATH,C_INCLUDE_PATH,CPLUS_INCLUDE_PATH,CFLAGS,CXXFLAGS,CPPFLAGS,LDFLAGS,RUSTFLAGS,PYTHONPATH,PERL5LIB,NODE_PATH,GEM_HOME,GEM_PATH,CARGO_HOME,RUSTUP_HOME,CC,CXX,AR,RANLIB,LD,STRIP,TARGET,SYSROOT,CROSS_COMPILE";
    u64 cur = sb_new();
    u64 k = 0;
    u64 ll = strlen((u8*)lst);
    if (lem_validate_var_name2(kp, kl) == 0) { return(0); }
    while (k <= ll) {
        if (k == ll || byte_at(lst, k) == 44) {
            ub_push(names, dup_bytes(sb_ptr(cur), sb_len(cur)));
            ub_push(names, sb_len(cur));
            store_u64_at((u8*)cur, 1, 0);
        } else {
            sb_putc(cur, byte_at(lst, k));
        }
        k = k + 1;
    }
    while (i < ub_len(names) / 2) {
        if (ub_at(names, i * 2 + 1) == kl && (kl == 0 || memcmp((u8*)ub_at(names, i * 2), (u8*)kp, kl) == 0)) { return(1); }
        i = i + 1;
    }
    ub_push(prefixes, dup_bytes((u64)"NIX_", 4));
    ub_push(prefixes, dup_bytes((u64)"CARGO_", 6));
    ub_push(prefixes, dup_bytes((u64)"RUST_", 5));
    ub_push(prefixes, dup_bytes((u64)"GCC_", 4));
    ub_push(prefixes, dup_bytes((u64)"CLANG_", 6));
    ub_push(prefixes, dup_bytes((u64)"LLVM_", 5));
    ub_push(prefixes, dup_bytes((u64)"PKG_CONFIG_", 11));
    ub_push(prefixes, dup_bytes((u64)"PYTHON_", 7));
    ub_push(prefixes, dup_bytes((u64)"CONDA_", 6));
    ub_push(prefixes, dup_bytes((u64)"CMAKE_", 6));
    ub_push(prefixes, dup_bytes((u64)"MESON_", 6));
    ub_push(prefixes, dup_bytes((u64)"MAKEFLAGS", 9));
    i = 0;
    while (i < ub_len(prefixes)) {
        u64 pp = ub_at(prefixes, i);
        u64 pl2 = strlen((u8*)pp);
        if (kl >= pl2 && memcmp((u8*)kp, (u8*)pp, pl2) == 0) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn lem_parse_env_output(u64 contentp, u64 contentl) -> u64 {
    u64 vars = ub_new();
    u64 pos = 0;
    while (pos < contentl) {
        u64 nxt = lem_next_line(contentp, contentl, pos);
        u64 lp = contentp + sh:ll_start;
        u64 ll = sh:ll_len;
        if (ll == 0 || byte_at(lp, 0) == 35) {
            pos = nxt;
            continue;
        }
        if (1) {
            u64 eq = 18446744073709551615;
            u64 k = 0;
            while (k < ll) {
                if (byte_at(lp, k) == 61) { eq = k; break; }
                k = k + 1;
            }
            if (eq != 18446744073709551615 && lem_want_nix_var(lp, eq) == 1) {
                lem_vars_set(vars, lp, eq, lp + eq + 1, ll - eq - 1);
            }
        }
        pos = nxt;
    }
    return(vars);
}

fn lem_run_capture(u64 argv_ub) -> u64 {
    u64 out_pipe = malloc(16);
    u64 err_pipe = malloc(16);
    u64 pid = 0;
    u64 outb = sb_new();
    u64 errb = sb_new();
    u8 buf[4096];
    u64 status = 0;
    u32 wstatus = 0;
    if (out_pipe == null || err_pipe == null) { return(0); }
    if (syscall_error(sys_pipe(out_pipe)) == 1) { return(0); }
    if (syscall_error(sys_pipe(err_pipe)) == 1) { return(0); }
    pid = fork_flush();
    if (syscall_error(pid) == 1) { return(0); }
    if (pid == 0) {
        u64 arr = malloc((ub_len(argv_ub) / 2 + 1) * 8);
        u64 j = 0;
        sys_close(pipe_fd0(out_pipe));
        sys_close(pipe_fd0(err_pipe));
        sys_dup2(pipe_fd1(out_pipe), 1);
        sys_dup2(pipe_fd1(err_pipe), 2);
        sys_close(pipe_fd1(out_pipe));
        sys_close(pipe_fd1(err_pipe));
        while (j < ub_len(argv_ub) / 2) {
            store_u64_at((u8*)arr, j, dup_bytes(ub_at(argv_ub, j * 2), ub_at(argv_ub, j * 2 + 1)));
            j = j + 1;
        }
        store_u64_at((u8*)arr, j, 0);
        if (which_of(ub_at(argv_ub, 0), ub_at(argv_ub, 1)) == 1) {
            sys_execve((u8*)dup_bytes(sh:which_p, sh:which_l), arr, build_envp(ub_new()));
        } else {
            sys_execve((u8*)dup_bytes(ub_at(argv_ub, 0), ub_at(argv_ub, 1)), arr, build_envp(ub_new()));
        }
        sys_exit_group(127);
    }
    sys_close(pipe_fd1(out_pipe));
    sys_close(pipe_fd1(err_pipe));
    while (1) {
        i64 n = sys_read(pipe_fd0(out_pipe), buf*adr, 4096);
        if (n <= 0) { break; }
        sb_putn(outb, buf*adr, (u64)n);
    }
    sys_close(pipe_fd0(out_pipe));
    while (1) {
        i64 n = sys_read(pipe_fd0(err_pipe), buf*adr, 4096);
        if (n <= 0) { break; }
        sb_putn(errb, buf*adr, (u64)n);
    }
    sys_close(pipe_fd0(err_pipe));
    sys_wait4(pid, wstatus*adr, 0, 0);
    status = (u64)wstatus;
    sh:cap_status = status;
    sh:cap_out = outb;
    sh:cap_err = errb;
    return(1);
}

fn lem_last_line_trimmed(u64 pptr, u64 plen) -> u64 {
    u64 tl = trim_span(pptr, plen);
    u64 tp = pptr + sh:tr_off;
    u64 last_start = sh:tr_off;
    u64 i = 0;
    u64 last_len = tl;
    u64 start = 0;
    while (i < tl) {
        if (byte_at(tp, i) == 10) {
            last_start = sh:tr_off + i + 1;
            start = i + 1;
        }
        i = i + 1;
    }
    last_len = tl - start;
    return(dup_bytes(tp + start, last_len));
}

fn lem_run_nix_shell(u64 packages) -> u64 {
    u64 argv = ub_new();
    u64 i = 0;
    u64 prog = dup_bytes((u64)"nix-shell", 9);
    u64 found = 0;
    u64 errtxt = 0;
    sh:lem_resolved = ub_new();
    if (which_of(prog, 9) == 0) {
        u64 sb = sb_new();
        sb_puts(sb, "cannot run nix-shell: ");
        os_err_sb(sb, 2);
        lem_set_err_sb(sb);
        return(0);
    }
    ub_push(argv, prog);
    ub_push(argv, 9);
    while (i < ub_len(packages) / 2) {
        ub_push(argv, dup_bytes((u64)"-p", 2));
        ub_push(argv, 2);
        ub_push(argv, ub_at(packages, i * 2));
        ub_push(argv, ub_at(packages, i * 2 + 1));
        i = i + 1;
    }
    ub_push(argv, dup_bytes((u64)"--run", 5));
    ub_push(argv, 5);
    ub_push(argv, dup_bytes((u64)"env", 3));
    ub_push(argv, 3);
    if (lem_run_capture(argv) == 0) {
        lem_set_err((u64)"cannot run nix-shell: No such file or directory (os error 2)", 60);
        return(0);
    }
    if ((sh:cap_status & 127) != 0 || ((sh:cap_status >> 8) & 255) != 0) {
        errtxt = lem_last_line_trimmed(sb_ptr(sh:cap_err), sb_len(sh:cap_err));
        if (strlen((u8*)errtxt) == 0) {
            errtxt = dup_bytes((u64)"unknown error", 13);
        }
        if (1) {
            u64 sb2 = sb_new();
            sb_puts(sb2, "nix-shell failed: ");
            sb_puts(sb2, errtxt);
            lem_set_err_sb(sb2);
        }
        return(0);
    }
    found = 1;
    found = found;
    sh:lem_resolved = lem_parse_env_output(sb_ptr(sh:cap_out), sb_len(sh:cap_out));
    return(1);
}

fn lem_run_nix_develop(u64 config) -> u64 {
    u64 argv = ub_new();
    u64 prog = dup_bytes((u64)"nix", 3);
    u64 flake = lem_getenv_map(config, (u64)"flake", 5);
    u64 errtxt = 0;
    sh:lem_resolved = ub_new();
    if (which_of(prog, 3) == 0) {
        u64 sb = sb_new();
        sb_puts(sb, "cannot run nix develop: ");
        os_err_sb(sb, 2);
        lem_set_err_sb(sb);
        return(0);
    }
    ub_push(argv, prog);
    ub_push(argv, 3);
    ub_push(argv, dup_bytes((u64)"develop", 7));
    ub_push(argv, 7);
    if (flake != 0) {
        ub_push(argv, flake);
        ub_push(argv, strlen((u8*)flake));
    }
    ub_push(argv, dup_bytes((u64)"--command", 9));
    ub_push(argv, 9);
    ub_push(argv, dup_bytes((u64)"env", 3));
    ub_push(argv, 3);
    if (lem_run_capture(argv) == 0) {
        lem_set_err((u64)"cannot run nix develop: No such file or directory (os error 2)", 62);
        return(0);
    }
    if ((sh:cap_status & 127) != 0 || ((sh:cap_status >> 8) & 255) != 0) {
        errtxt = lem_last_line_trimmed(sb_ptr(sh:cap_err), sb_len(sh:cap_err));
        if (strlen((u8*)errtxt) == 0) {
            errtxt = dup_bytes((u64)"unknown error", 13);
        }
        if (1) {
            u64 sb2 = sb_new();
            sb_puts(sb2, "nix develop failed: ");
            sb_puts(sb2, errtxt);
            lem_set_err_sb(sb2);
        }
        return(0);
    }
    sh:lem_resolved = lem_parse_env_output(sb_ptr(sh:cap_out), sb_len(sh:cap_out));
    return(1);
}

fn lem_gentoo_base(u64 p, u64 l) -> u64 {
    u64 a = 0;
    u64 b = l;
    u64 i = 0;
    u64 last_dash = 18446744073709551615;
    while (a < b) {
        u8 c = byte_at(p, a);
        if (c == 61 || c == 62 || c == 60 || c == 126 || c == 33) { a = a + 1; } else { break; }
    }
    while (i < b) {
        if (byte_at(p + a, i) == 58) { b = a + i; break; }
        i = i + 1;
    }
    i = a;
    while (i < b) {
        if (byte_at(p, i) == 45) { last_dash = i; }
        i = i + 1;
    }
    if (last_dash != 18446744073709551615 && last_dash + 1 < b) {
        u8 nc = byte_at(p, last_dash + 1);
        if (nc >= 48 && nc <= 57) { b = last_dash; }
    }
    sh:gb_p = dup_bytes(p + a, b - a);
    sh:gb_l = b - a;
    return(1);
}

fn lem_read_dir_names(u64 pathp, u64 pathl) -> u64 {
    u64 out = ub_new();
    u8 buf[8192];
    u64 zp = dup_bytes(pathp, pathl);
    i64 fd = (i64)sys_open((u8*)zp, 0, 0);
    if (fd < 0) { return(out); }
    while (1) {
        i64 n = sys_getdents64((u64)fd, buf*adr, 8192);
        if (n <= 0) { break; }
        if (1) {
            u64 off = 0;
            u64 total = (u64)n;
            while (off + 19 <= total) {
                u64 reclen = (u64)byte_at(buf*adr, off + 16) | (((u64)byte_at(buf*adr, off + 17)) << 8);
                u64 dtype = (u64)byte_at(buf*adr, off + 18);
                u64 nlen = 0;
                if (reclen == 0) { break; }
                while (off + 19 + nlen < off + reclen && byte_at(buf*adr, off + 19 + nlen) != 0) { nlen = nlen + 1; }
                ub_push(out, dup_bytes(buf*adr + off + 19, nlen));
                ub_push(out, nlen);
                ub_push(out, dtype);
                off = off + reclen;
                if (off >= total) { break; }
            }
        }
    }
    sys_close((u64)fd);
    return(out);
}

fn lem_check_gentoo(u64 p, u64 l) -> u64 {
    u64 slash = 18446744073709551615;
    u64 i = 0;
    lem_gentoo_base(p, l);
    while (i < sh:gb_l) {
        if (byte_at(sh:gb_p, i) == 47) { slash = i; break; }
        i = i + 1;
    }
    if (slash == 18446744073709551615) { return(0); }
    if (1) {
        u64 catdir = sb_new();
        u64 entries = 0;
        u64 ei = 0;
        sb_puts(catdir, "/var/db/pkg/");
        sb_putn(catdir, sh:gb_p, slash);
        entries = lem_read_dir_names(sb_ptr(catdir), sb_len(catdir));
        while (ei < ub_len(entries) / 3) {
            u64 ep = ub_at(entries, ei * 3);
            u64 el = ub_at(entries, ei * 3 + 1);
            u64 namelen = sh:gb_l - slash - 1;
            u64 namep = sh:gb_p + slash + 1;
            if (str_eq_lit(ep, el, ".") == 1 || str_eq_lit(ep, el, "..") == 1) {
                ei = ei + 1;
                continue;
            }
            if (el == namelen && memcmp((u8*)ep, (u8*)namep, el) == 0) { return(1); }
            if (el > namelen + 1 && memcmp((u8*)ep, (u8*)namep, namelen) == 0 && byte_at(ep, namelen) == 45) { return(1); }
            ei = ei + 1;
        }
    }
    return(0);
}

fn lem_apply_user_vars(u64 np3, u64 nl3, u64 overlay) -> u64 {
    u64 current = lem_vars_from_env();
    u64 i = 0;
    u64 path = lem_file_path_sb(np3, nl3, (u8*)"vars");
    u64 content = read_file_sb(sb_ptr(path), sb_len(path));
    while (i < ub_len(overlay) / 4) {
        lem_vars_set(current, ub_at(overlay, i * 4), ub_at(overlay, i * 4 + 1), ub_at(overlay, i * 4 + 2), ub_at(overlay, i * 4 + 3));
        i = i + 1;
    }
    if (content != 0) {
        if (lem_parse_var_lines(sb_ptr(content), sb_len(content), current) == 0) { return(0); }
        i = 0;
        while (i < ub_len(sh:lem_overlay) / 4) {
            lem_vars_set(overlay, ub_at(sh:lem_overlay, i * 4), ub_at(sh:lem_overlay, i * 4 + 1), ub_at(sh:lem_overlay, i * 4 + 2), ub_at(sh:lem_overlay, i * 4 + 3));
            i = i + 1;
        }
    }
    sh:lem_built = overlay;
    return(1);
}

fn lem_build_env_vars(u64 np3, u64 nl3) -> u64 {
    u64 envpath = lem_env_path_sb(np3, nl3);
    u64 config = 0;
    u64 backend = 3;
    u64 pkgs = 0;
    u64 st = 0;
    sh:lem_built = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0); }
    st = stat_buf(sb_ptr(envpath), sb_len(envpath), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3));
    }
    config = lem_read_config(np3, nl3);
    if (lem_backend_for(config) == 0) { return(0); }
    backend = sh:lem_backend;
    if (1) {
        u64 pkpath = lem_file_path_sb(np3, nl3, (u8*)"packages");
        pkgs = lem_read_entries(sb_ptr(pkpath), sb_len(pkpath));
    }
    if (backend == 0 || backend == 1) {
        u64 hashp = lem_manifest_hash(np3, nl3);
        u64 cached = lem_read_cache(np3, nl3, hashp);
        u64 resolved = 0;
        if (cached != 0) {
            return(lem_apply_user_vars(np3, nl3, cached));
        }
        if (backend == 0) {
            if (lem_run_nix_shell(pkgs) == 0) { return(0); }
        } else {
            if (lem_run_nix_develop(config) == 0) { return(0); }
        }
        resolved = sh:lem_resolved;
        if (lem_write_cache(np3, nl3, hashp, resolved) == 0) { return(0); }
        return(lem_apply_user_vars(np3, nl3, resolved));
    }
    if (1) {
        u64 overlay = ub_new();
        u64 i = 0;
        u64 pathv = lem_getenv((u64)"PATH", 4);
        if (pathv == 0) {
            pathv = dup_bytes((u64)"/usr/bin:/bin", 13);
        }
        lem_vars_set(overlay, (u64)"PATH", 4, pathv, strlen((u8*)pathv));
        if (backend == 2) {
            while (i < ub_len(pkgs) / 2) {
                if (lem_check_gentoo(ub_at(pkgs, i * 2), ub_at(pkgs, i * 2 + 1)) == 0) {
                    lem_gentoo_base(ub_at(pkgs, i * 2), ub_at(pkgs, i * 2 + 1));
                    eprint("lem: '");
                    eprint_n(ub_at(pkgs, i * 2), ub_at(pkgs, i * 2 + 1));
                    eprint("' is not installed; try: emerge ");
                    eprint_n(sh:gb_p, sh:gb_l);
                    eprint("\n");
                }
                i = i + 1;
            }
        } else if (ub_len(pkgs) > 0) {
            eprint("lem: backend '");
            eprint(lem_backend_str(backend));
            eprint("' cannot resolve packages; only vars are applied\n");
        }
        return(lem_apply_user_vars(np3, nl3, overlay));
    }
}

fn lem_with_env(u64 np3, u64 nl3, u64 vars) -> u64 {
    lem_vars_set(vars, (u64)"LEM_ENV", 7, np3, nl3);
    return(vars);
}

fn lem_shell_quote_sb(u64 outb, u64 p, u64 l) {
    u64 i = 0;
    sb_putc(outb, 39);
    while (i < l) {
        u8 c = byte_at(p, i);
        if (c == 39) {
            sb_puts(outb, "'\\''");
        } else {
            sb_putc(outb, c);
        }
        i = i + 1;
    }
    sb_putc(outb, 39);
}

fn lem_export_env(u64 np3, u64 nl3) -> i64 {
    u64 vars = 0;
    u64 i = 0;
    if (lem_build_env_vars(np3, nl3) == 0) { return(0 - 1); }
    vars = lem_with_env(np3, nl3, sh:lem_built);
    while (i < ub_len(vars) / 4) {
        if (lem_validate_var_name2(ub_at(vars, i * 4), ub_at(vars, i * 4 + 1)) == 1) {
            out_str("export ");
            out_write((u8*)ub_at(vars, i * 4), ub_at(vars, i * 4 + 1));
            out_char(61);
            if (1) {
                u64 q = sb_new();
                lem_shell_quote_sb(q, ub_at(vars, i * 4 + 2), ub_at(vars, i * 4 + 3));
                out_write((u8*)sb_ptr(q), sb_len(q));
            }
            out_char(10);
        }
        i = i + 1;
    }
    return(0);
}

fn lem_is_executable(u64 p, u64 l) -> u64 {
    u64 st = stat_buf(p, l, 1);
    if (sh:st_found == 0) { return(0); }
    if ((stat_mode(st) & 61440) != 32768) { return(0); }
    return((stat_mode(st) & 73) != 0);
}

fn lem_resolve_program(u64 progp, u64 progl, u64 vars) -> u64 {
    u64 i = 0;
    u64 has_slash = 0;
    u64 pathv = 0;
    u64 pathl = 0;
    sh:lem_resolved_p = 0;
    sh:lem_resolved_l = 0;
    while (i < progl) {
        if (byte_at(progp, i) == 47) { has_slash = 1; }
        i = i + 1;
    }
    if (has_slash == 1) {
        if (lem_is_executable(progp, progl) == 1) {
            sh:lem_resolved_p = dup_bytes(progp, progl);
            sh:lem_resolved_l = progl;
            return(1);
        }
        u64 sb = sb_new();
        sb_puts(sb, "command not executable: ");
        sb_putn(sb, progp, progl);
        lem_set_err_sb(sb);
        return(0);
    }
    if (lem_vars_get(vars, (u64)"PATH", 4) == 1) {
        pathv = dup_bytes(sh:lv_p, sh:lv_l);
        pathl = sh:lv_l;
    } else {
        pathv = lem_getenv((u64)"PATH", 4);
        if (pathv == 0) { pathv = dup_bytes((u64)"", 0); }
        pathl = strlen((u8*)pathv);
    }
    if (1) {
        u64 seg = 0;
        while (seg <= pathl) {
            u64 send = seg;
            u64 cand = sb_new();
            while (send < pathl && byte_at(pathv, send) != 58) { send = send + 1; }
            if (send == seg) {
                sb_puts(cand, "./");
            } else {
                sb_putn(cand, pathv + seg, send - seg);
                sb_putc(cand, 47);
            }
            sb_putn(cand, progp, progl);
            if (lem_is_executable(sb_ptr(cand), sb_len(cand)) == 1) {
                sh:lem_resolved_p = dup_bytes(sb_ptr(cand), sb_len(cand));
                sh:lem_resolved_l = sb_len(cand);
                return(1);
            }
            if (send >= pathl) { break; }
            seg = send + 1;
        }
    }
    if (1) {
        u64 sb2 = sb_new();
        sb_puts(sb2, "command not found: ");
        sb_putn(sb2, progp, progl);
        lem_set_err_sb(sb2);
    }
    return(0);
}

fn lem_envp_from_vars(u64 vars, u64 np3, u64 nl3) -> u64 {
    u64 assigns = ub_new();
    u64 i = 0;
    while (i < ub_len(vars) / 4) {
        ub_push(assigns, ub_at(vars, i * 4));
        ub_push(assigns, ub_at(vars, i * 4 + 1));
        ub_push(assigns, ub_at(vars, i * 4 + 2));
        ub_push(assigns, ub_at(vars, i * 4 + 3));
        i = i + 1;
    }
    ub_push(assigns, dup_bytes((u64)"LEM_ENV", 7));
    ub_push(assigns, 7);
    ub_push(assigns, dup_bytes(np3, nl3));
    ub_push(assigns, nl3);
    return(build_envp(assigns));
}

fn lem_enter_env(u64 np3, u64 nl3) -> i64 {
    u64 vars = 0;
    u64 exe = sb_new();
    u64 pid = 0;
    i64 code = 0;
    u32 wstatus = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    if (lem_build_env_vars(np3, nl3) == 0) { return(0 - 1); }
    vars = lem_with_env(np3, nl3, sh:lem_built);
    if (1) {
        u8 buf[4096];
        i64 n = sys_readlink("/proc/self/exe", buf*adr, 4096);
        if (n < 0) {
            u64 sb = sb_new();
            sb_puts(sb, "cannot find sfsh: ");
            os_err_sb(sb, (u64)(0 - n));
            lem_set_err_sb(sb);
            return(0 - 1);
        }
        sb_putn(exe, buf*adr, (u64)n);
    }
    pid = fork_flush();
    if (syscall_error(pid) == 1) {
        u64 sb2 = sb_new();
        sb_puts(sb2, "cannot start sfsh: ");
        os_err_sb(sb2, 0 - pid);
        lem_set_err_sb(sb2);
        return(0 - 1);
    }
    if (pid == 0) {
        u8* av[2];
        u64 zp = dup_bytes(sb_ptr(exe), sb_len(exe));
        av[0] = (u8*)zp;
        av[1] = null;
        sys_execve((u8*)zp, av*adr, lem_envp_from_vars(vars, np3, nl3));
        sys_exit_group(127);
    }
    sys_wait4(pid, wstatus*adr, 0, 0);
    if ((wstatus & 127) == 0) { code = (i64)((wstatus >> 8) & 255); } else { code = 0; }
    return(code);
}

fn lem_exec_in_env(u64 np3, u64 nl3, u64 cmdargs, u64 cmd_start) -> i64 {
    u64 vars = 0;
    u64 pid = 0;
    u32 wstatus = 0;
    i64 code = 0;
    u64 na = argc_of(cmdargs);
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    if (cmd_start >= na) {
        lem_set_err((u64)"no command specified", 20);
        return(0 - 1);
    }
    if (lem_build_env_vars(np3, nl3) == 0) { return(0 - 1); }
    vars = lem_with_env(np3, nl3, sh:lem_built);
    if (lem_resolve_program(arg_ptr(cmdargs, cmd_start), arg_len(cmdargs, cmd_start), vars) == 0) { return(0 - 1); }
    pid = fork_flush();
    if (syscall_error(pid) == 1) {
        u64 sb = sb_new();
        sb_puts(sb, "cannot execute '");
        sb_putn(sb, arg_ptr(cmdargs, cmd_start), arg_len(cmdargs, cmd_start));
        sb_puts(sb, "': ");
        os_err_sb(sb, 0 - pid);
        lem_set_err_sb(sb);
        return(0 - 1);
    }
    if (pid == 0) {
        u64 arr = malloc((na - cmd_start + 1) * 8);
        u64 j = cmd_start;
        u64 k = 0;
        store_u64_at((u8*)arr, 0, dup_bytes(sh:lem_resolved_p, sh:lem_resolved_l));
        k = 1;
        j = j + 1;
        while (j < na) {
            store_u64_at((u8*)arr, k, dup_bytes(arg_ptr(cmdargs, j), arg_len(cmdargs, j)));
            k = k + 1;
            j = j + 1;
        }
        store_u64_at((u8*)arr, k, 0);
        sys_execve((u8*)dup_bytes(sh:lem_resolved_p, sh:lem_resolved_l), arr, lem_envp_from_vars(vars, np3, nl3));
        sys_exit_group(127);
    }
    sys_wait4(pid, wstatus*adr, 0, 0);
    if ((wstatus & 127) == 0) { code = (i64)((wstatus >> 8) & 255); } else { code = 0; }
    return(code);
}

fn lem_list_envs() -> u64 {
    u64 out = ub_new();
    u64 dirp = lem_envs_dir_sb();
    u64 entries = lem_read_dir_names(sb_ptr(dirp), sb_len(dirp));
    u64 i = 0;
    while (i < ub_len(entries) / 3) {
        u64 ep = ub_at(entries, i * 3);
        u64 el = ub_at(entries, i * 3 + 1);
        if (str_eq_lit(ep, el, ".") == 0 && str_eq_lit(ep, el, "..") == 0) {
            u64 full = sb_new();
            u64 st = 0;
            sb_putn(full, sb_ptr(dirp), sb_len(dirp));
            sb_putc(full, 47);
            sb_putn(full, ep, el);
            st = stat_buf(sb_ptr(full), sb_len(full), 1);
            if (sh:st_found == 1 && (stat_mode(st) & 61440) == 16384) {
                if (lem_validate_name2(ep, el) == 1) {
                    ub_push(out, dup_bytes(ep, el));
                    ub_push(out, el);
                }
            }
        }
        i = i + 1;
    }
    sort_key_pairs(out);
    return(out);
}

fn lem_print_list() -> i64 {
    u64 envs = lem_list_envs();
    u64 active = lem_getenv((u64)"LEM_ENV", 7);
    u64 i = 0;
    if (ub_len(envs) == 0) {
        out_str("no environments\n");
        return(0);
    }
    while (i < ub_len(envs) / 2) {
        u64 np3 = ub_at(envs, i * 2);
        u64 nl3 = ub_at(envs, i * 2 + 1);
        if (active != 0 && nl3 == strlen((u8*)active) && memcmp((u8*)np3, (u8*)active, nl3) == 0) {
            out_str("* ");
        } else {
            out_str("  ");
        }
        out_write((u8*)np3, nl3);
        out_char(10);
        i = i + 1;
    }
    return(0);
}

fn lem_create_env(u64 np3, u64 nl3, u64 packages) -> i64 {
    u64 dirp = lem_envs_dir_sb();
    u64 i = 0;
    u64 pkpath = 0;
    u64 varspath = 0;
    u64 configpath = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    while (i < ub_len(packages) / 2) {
        if (lem_validate_package2(ub_at(packages, i * 2), ub_at(packages, i * 2 + 1)) == 0) { return(0 - 1); }
        i = i + 1;
    }
    lem_mkdir_all(sb_ptr(dirp), sb_len(dirp));
    if (1) {
        u64 envp2 = lem_env_path_sb(np3, nl3);
        u64 zp = dup_bytes(sb_ptr(envp2), sb_len(envp2));
        u64 r = sys_mkdir((u8*)zp, 511);
        if (syscall_error(r) == 1) {
            u64 sb = sb_new();
            sb_puts(sb, "cannot create environment '");
            sb_putn(sb, np3, nl3);
            sb_puts(sb, "': ");
            os_err_sb(sb, 0 - r);
            lem_set_err_sb(sb);
            return(0 - 1);
        }
    }
    pkpath = lem_file_path_sb(np3, nl3, (u8*)"packages");
    varspath = lem_file_path_sb(np3, nl3, (u8*)"vars");
    configpath = lem_file_path_sb(np3, nl3, (u8*)"config");
    if (lem_write_entries(sb_ptr(pkpath), sb_len(pkpath), packages) == 0) { return(0 - 1); }
    if (lem_atomic_write(sb_ptr(varspath), sb_len(varspath), (u64)"", 0) == 0) { return(0 - 1); }
    if (lem_atomic_write(sb_ptr(configpath), sb_len(configpath), (u64)"", 0) == 0) { return(0 - 1); }
    out_str("created environment '");
    out_write((u8*)np3, nl3);
    out_str("'\nenter with: sfsh lem enter ");
    out_write((u8*)np3, nl3);
    out_char(10);
    return(0);
}

fn lem_clone_env(u64 srcp, u64 srcl, u64 dstp, u64 dstl) -> i64 {
    u64 srcpath = 0;
    u64 dstpath = 0;
    u64 names[3];
    u64 ni = 0;
    if (lem_validate_name2(srcp, srcl) == 0) { return(0 - 1); }
    if (lem_validate_name2(dstp, dstl) == 0) { return(0 - 1); }
    srcpath = lem_env_path_sb(srcp, srcl);
    dstpath = lem_env_path_sb(dstp, dstl);
    if (1) {
        u64 st = stat_buf(sb_ptr(srcpath), sb_len(srcpath), 1);
        if (sh:st_found == 0) {
            return(lem_err_named((u64)"environment '", 13, srcp, srcl) - 1);
        }
    }
    if (1) {
        u64 st = stat_buf(sb_ptr(dstpath), sb_len(dstpath), 1);
        if (sh:st_found == 1) {
            return(lem_err_named((u64)"environment '", 13, dstp, dstl) - 1);
        }
    }
    if (1) {
        u64 zp = dup_bytes(sb_ptr(dstpath), sb_len(dstpath));
        u64 r = sys_mkdir((u8*)zp, 511);
        if (syscall_error(r) == 1) {
            u64 sb = sb_new();
            sb_puts(sb, "cannot create environment '");
            sb_putn(sb, dstp, dstl);
            sb_puts(sb, "': ");
            os_err_sb(sb, 0 - r);
            lem_set_err_sb(sb);
            return(0 - 1);
        }
    }
    names[0] = (u64)"packages";
    names[1] = (u64)"vars";
    names[2] = (u64)"config";
    while (ni < 3) {
        u64 from = lem_file_path_sb(srcp, srcl, (u8*)names[ni]);
        u64 st = stat_buf(sb_ptr(from), sb_len(from), 1);
        if (sh:st_found == 1) {
            u64 content = read_file_sb(sb_ptr(from), sb_len(from));
            u64 to = lem_file_path_sb(dstp, dstl, (u8*)names[ni]);
            if (content == 0 || lem_atomic_write(sb_ptr(to), sb_len(to), sb_ptr(content), sb_len(content)) == 0) { return(0 - 1); }
        }
        ni = ni + 1;
    }
    out_str("cloned '");
    out_write((u8*)srcp, srcl);
    out_str("' to '");
    out_write((u8*)dstp, dstl);
    out_str("'\n");
    return(0);
}

fn lem_rename_env(u64 srcp, u64 srcl, u64 dstp, u64 dstl) -> i64 {
    u64 srcpath = 0;
    u64 dstpath = 0;
    u64 st = 0;
    if (lem_validate_name2(srcp, srcl) == 0) { return(0 - 1); }
    if (lem_validate_name2(dstp, dstl) == 0) { return(0 - 1); }
    srcpath = lem_env_path_sb(srcp, srcl);
    dstpath = lem_env_path_sb(dstp, dstl);
    st = stat_buf(sb_ptr(srcpath), sb_len(srcpath), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, srcp, srcl) - 1);
    }
    st = stat_buf(sb_ptr(dstpath), sb_len(dstpath), 1);
    if (sh:st_found == 1) {
        return(lem_err_named((u64)"environment '", 13, dstp, dstl) - 1);
    }
    if (1) {
        u64 zp = dup_bytes(sb_ptr(srcpath), sb_len(srcpath));
        u64 dp = dup_bytes(sb_ptr(dstpath), sb_len(dstpath));
        u64 r = sys_rename((u8*)zp, (u8*)dp);
        if (syscall_error(r) == 1) {
            u64 sb = sb_new();
            sb_puts(sb, "cannot rename '");
            sb_putn(sb, srcp, srcl);
            sb_puts(sb, "': ");
            os_err_sb(sb, 0 - r);
            lem_set_err_sb(sb);
            return(0 - 1);
        }
    }
    out_str("renamed '");
    out_write((u8*)srcp, srcl);
    out_str("' to '");
    out_write((u8*)dstp, dstl);
    out_str("'\n");
    return(0);
}

fn lem_remove_all(u64 pathp, u64 pathl) -> u64 {
    u64 st = stat_buf(pathp, pathl, 0);
    u64 entries = 0;
    u64 i = 0;
    if (sh:st_found == 0) { return(1); }
    if ((stat_mode(st) & 61440) == 16384) {
        entries = lem_read_dir_names(pathp, pathl);
        while (i < ub_len(entries) / 3) {
            u64 ep = ub_at(entries, i * 3);
            u64 el = ub_at(entries, i * 3 + 1);
            if (str_eq_lit(ep, el, ".") == 1 || str_eq_lit(ep, el, "..") == 1) {
                i = i + 1;
                continue;
            }
            if (1) {
                u64 child = sb_new();
                sb_putn(child, pathp, pathl);
                sb_putc(child, 47);
                sb_putn(child, ep, el);
                if (lem_remove_all(sb_ptr(child), sb_len(child)) == 0) { return(0); }
            }
            i = i + 1;
        }
        if (1) {
            u64 zp = dup_bytes(pathp, pathl);
            u64 r = sys_rmdir((u8*)zp);
            if (syscall_error(r) == 1) {
                sh:lem_rm_err = 0 - r;
                return(0);
            }
        }
        return(1);
    }
    if (1) {
        u64 zp = dup_bytes(pathp, pathl);
        u64 r = sys_unlink((u8*)zp);
        if (syscall_error(r) == 1) {
            sh:lem_rm_err = 0 - r;
            return(0);
        }
    }
    return(1);
}

fn lem_remove_env(u64 np3, u64 nl3) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 st = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    sh:lem_rm_err = 0;
    if (lem_remove_all(sb_ptr(path), sb_len(path)) == 0) {
        u64 sb = sb_new();
        sb_puts(sb, "cannot remove '");
        sb_putn(sb, np3, nl3);
        sb_puts(sb, "': ");
        os_err_sb(sb, sh:lem_rm_err);
        lem_set_err_sb(sb);
        return(0 - 1);
    }
    out_str("removed environment '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_add_package(u64 np3, u64 nl3, u64 packages) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 pkpath = 0;
    u64 current = 0;
    u64 i = 0;
    u64 st = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    while (i < ub_len(packages) / 2) {
        if (lem_validate_package2(ub_at(packages, i * 2), ub_at(packages, i * 2 + 1)) == 0) { return(0 - 1); }
        i = i + 1;
    }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    pkpath = lem_file_path_sb(np3, nl3, (u8*)"packages");
    current = lem_read_entries(sb_ptr(pkpath), sb_len(pkpath));
    i = 0;
    while (i < ub_len(packages) / 2) {
        u64 pp = ub_at(packages, i * 2);
        u64 pl2 = ub_at(packages, i * 2 + 1);
        u64 ci = 0;
        while (ci < ub_len(current) / 2) {
            if (ub_at(current, ci * 2 + 1) == pl2 && memcmp((u8*)ub_at(current, ci * 2), (u8*)pp, pl2) == 0) {
                u64 sb = sb_new();
                sb_puts(sb, "package '");
                sb_putn(sb, pp, pl2);
                sb_puts(sb, "' already in environment '");
                sb_putn(sb, np3, nl3);
                sb_putc(sb, 39);
                lem_set_err_sb(sb);
                return(0 - 1);
            }
            ci = ci + 1;
        }
        ub_push(current, dup_bytes(pp, pl2));
        ub_push(current, pl2);
        i = i + 1;
    }
    if (lem_write_entries(sb_ptr(pkpath), sb_len(pkpath), current) == 0) { return(0 - 1); }
    lem_invalidate_cache(np3, nl3);
    out_str("added ");
    i = 0;
    while (i < ub_len(packages) / 2) {
        if (i > 0) { out_str(", "); }
        out_write((u8*)ub_at(packages, i * 2), ub_at(packages, i * 2 + 1));
        i = i + 1;
    }
    out_str(" to environment '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_remove_packages(u64 np3, u64 nl3, u64 packages) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 pkpath = 0;
    u64 current = 0;
    u64 kept = ub_new();
    u64 i = 0;
    u64 st = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    while (i < ub_len(packages) / 2) {
        if (lem_validate_package2(ub_at(packages, i * 2), ub_at(packages, i * 2 + 1)) == 0) { return(0 - 1); }
        i = i + 1;
    }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    pkpath = lem_file_path_sb(np3, nl3, (u8*)"packages");
    current = lem_read_entries(sb_ptr(pkpath), sb_len(pkpath));
    i = 0;
    while (i < ub_len(current) / 2) {
        u64 cp = ub_at(current, i * 2);
        u64 cl = ub_at(current, i * 2 + 1);
        u64 remove = 0;
        u64 j = 0;
        while (j < ub_len(packages) / 2) {
            if (ub_at(packages, j * 2 + 1) == cl && memcmp((u8*)ub_at(packages, j * 2), (u8*)cp, cl) == 0) { remove = 1; }
            j = j + 1;
        }
        if (remove == 0) {
            ub_push(kept, dup_bytes(cp, cl));
            ub_push(kept, cl);
        }
        i = i + 1;
    }
    if (ub_len(kept) == ub_len(current)) {
        u64 sb = sb_new();
        sb_puts(sb, "no listed packages matched in '");
        sb_putn(sb, np3, nl3);
        sb_putc(sb, 39);
        lem_set_err_sb(sb);
        return(0 - 1);
    }
    if (lem_write_entries(sb_ptr(pkpath), sb_len(pkpath), kept) == 0) { return(0 - 1); }
    lem_invalidate_cache(np3, nl3);
    out_str("removed ");
    i = 0;
    while (i < ub_len(packages) / 2) {
        if (i > 0) { out_str(", "); }
        out_write((u8*)ub_at(packages, i * 2), ub_at(packages, i * 2 + 1));
        i = i + 1;
    }
    out_str(" from environment '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_read_lines_raw(u64 pathp, u64 pathl) -> u64 {
    u64 out = ub_new();
    u64 content = read_file_sb(pathp, pathl);
    u64 pos = 0;
    if (content == 0) { return(out); }
    while (pos < sb_len(content)) {
        u64 nxt = lem_next_line(sb_ptr(content), sb_len(content), pos);
        ub_push(out, dup_bytes(sb_ptr(content) + sh:ll_start, sh:ll_len));
        ub_push(out, sh:ll_len);
        pos = nxt;
    }
    return(out);
}

fn lem_set_var(u64 np3, u64 nl3, u64 assignp, u64 assignl) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 varspath = 0;
    u64 eq = 18446744073709551615;
    u64 k = 0;
    u64 kp = 0;
    u64 kl = 0;
    u64 vp = 0;
    u64 vl = 0;
    u64 lines = 0;
    u64 found = 0;
    u64 li = 0;
    u64 content = sb_new();
    u64 st = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    while (k < assignl) {
        if (byte_at(assignp, k) == 61) { eq = k; break; }
        k = k + 1;
    }
    if (eq == 18446744073709551615) {
        lem_set_err((u64)"usage: sfsh lem set <name> KEY=VALUE", 36);
        return(0 - 1);
    }
    kl = trim_span(assignp, eq);
    kp = assignp + sh:tr_off;
    vp = assignp + eq + 1;
    vl = assignl - eq - 1;
    if (lem_validate_var_name2(kp, kl) == 0) { return(0 - 1); }
    if (lem_validate_value2(vp, vl) == 0) { return(0 - 1); }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    varspath = lem_file_path_sb(np3, nl3, (u8*)"vars");
    lines = lem_read_lines_raw(sb_ptr(varspath), sb_len(varspath));
    while (li < ub_len(lines) / 2) {
        u64 lp = ub_at(lines, li * 2);
        u64 ll = ub_at(lines, li * 2 + 1);
        u64 a = 0;
        u64 eq2 = 18446744073709551615;
        u64 kk = 0;
        while (a < ll && (byte_at(lp, a) == 32 || byte_at(lp, a) == 9)) { a = a + 1; }
        if (ll - a > 7 && memcmp((u8*)(lp + a), (u8*)"export ", 7) == 0) { a = a + 7; }
        while (kk < ll - a) {
            if (byte_at(lp, a + kk) == 61) { eq2 = kk; break; }
            kk = kk + 1;
        }
        if (eq2 != 18446744073709551615) {
            u64 kl2 = trim_span(lp + a, eq2);
            u64 kp2 = lp + a + sh:tr_off;
            if (kl2 == kl && memcmp((u8*)kp2, (u8*)kp, kl) == 0) {
                u64 newline = sb_new();
                sb_putn(newline, kp, kl);
                sb_putc(newline, 61);
                sb_putn(newline, vp, vl);
                store_u64_at((u8*)load_u64_at((u8*)lines, 0), li * 2, dup_bytes(sb_ptr(newline), sb_len(newline)));
                store_u64_at((u8*)load_u64_at((u8*)lines, 0), li * 2 + 1, sb_len(newline));
                found = 1;
            }
        }
        li = li + 1;
    }
    if (found == 0) {
        u64 newline2 = sb_new();
        sb_putn(newline2, kp, kl);
        sb_putc(newline2, 61);
        sb_putn(newline2, vp, vl);
        ub_push(lines, dup_bytes(sb_ptr(newline2), sb_len(newline2)));
        ub_push(lines, sb_len(newline2));
    }
    li = 0;
    while (li < ub_len(lines) / 2) {
        if (li > 0) { sb_putc(content, 10); }
        sb_putn(content, ub_at(lines, li * 2), ub_at(lines, li * 2 + 1));
        li = li + 1;
    }
    if (sb_len(content) > 0) { sb_putc(content, 10); }
    if (lem_atomic_write(sb_ptr(varspath), sb_len(varspath), sb_ptr(content), sb_len(content)) == 0) { return(0 - 1); }
    lem_invalidate_cache(np3, nl3);
    out_str("set ");
    out_write((u8*)kp, kl);
    out_char(61);
    out_write((u8*)vp, vl);
    out_str(" in environment '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_unset_var(u64 np3, u64 nl3, u64 keyp, u64 keyl) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 varspath = 0;
    u64 lines = 0;
    u64 kept = ub_new();
    u64 li = 0;
    u64 content = sb_new();
    u64 st = 0;
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    if (lem_validate_var_name2(keyp, keyl) == 0) { return(0 - 1); }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    varspath = lem_file_path_sb(np3, nl3, (u8*)"vars");
    lines = lem_read_lines_raw(sb_ptr(varspath), sb_len(varspath));
    while (li < ub_len(lines) / 2) {
        u64 lp = ub_at(lines, li * 2);
        u64 ll = ub_at(lines, li * 2 + 1);
        u64 a = 0;
        u64 eq2 = 18446744073709551615;
        u64 kk = 0;
        u64 drop = 0;
        while (a < ll && (byte_at(lp, a) == 32 || byte_at(lp, a) == 9)) { a = a + 1; }
        if (ll - a > 7 && memcmp((u8*)(lp + a), (u8*)"export ", 7) == 0) { a = a + 7; }
        while (kk < ll - a) {
            if (byte_at(lp, a + kk) == 61) { eq2 = kk; break; }
            kk = kk + 1;
        }
        if (eq2 != 18446744073709551615) {
            u64 kl2 = trim_span(lp + a, eq2);
            u64 kp2 = lp + a + sh:tr_off;
            if (kl2 == keyl && memcmp((u8*)kp2, (u8*)keyp, keyl) == 0) { drop = 1; }
        }
        if (drop == 0) {
            ub_push(kept, dup_bytes(lp, ll));
            ub_push(kept, ll);
        }
        li = li + 1;
    }
    if (ub_len(kept) == ub_len(lines)) {
        u64 sb = sb_new();
        sb_puts(sb, "variable '");
        sb_putn(sb, keyp, keyl);
        sb_puts(sb, "' not set in '");
        sb_putn(sb, np3, nl3);
        sb_putc(sb, 39);
        lem_set_err_sb(sb);
        return(0 - 1);
    }
    li = 0;
    while (li < ub_len(kept) / 2) {
        if (li > 0) { sb_putc(content, 10); }
        sb_putn(content, ub_at(kept, li * 2), ub_at(kept, li * 2 + 1));
        li = li + 1;
    }
    if (sb_len(content) > 0) { sb_putc(content, 10); }
    if (lem_atomic_write(sb_ptr(varspath), sb_len(varspath), sb_ptr(content), sb_len(content)) == 0) { return(0 - 1); }
    lem_invalidate_cache(np3, nl3);
    out_str("unset ");
    out_write((u8*)keyp, keyl);
    out_str(" in environment '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_config_cmd(u64 np3, u64 nl3, u64 args, u64 start) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 configpath = 0;
    u64 map = 0;
    u64 na = argc_of(args);
    u64 i = start;
    u64 st = 0;
    u64 content = sb_new();
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    map = lem_read_config(np3, nl3);
    configpath = lem_file_path_sb(np3, nl3, (u8*)"config");
    if (i >= na) {
        u64 keys = ub_new();
        u64 k = 0;
        map_collect_keys(map, keys);
        sort_key_pairs(keys);
        while (k < ub_len(keys) / 2) {
            out_write((u8*)ub_at(keys, k * 2), ub_at(keys, k * 2 + 1));
            out_char(61);
            if (map_get(map, ub_at(keys, k * 2), ub_at(keys, k * 2 + 1)) == 1) {
                out_write((u8*)sh:gm_vptr, sh:gm_vlen);
            }
            out_char(10);
            k = k + 1;
        }
        return(0);
    }
    while (i < na) {
        u64 p = arg_ptr(args, i);
        u64 l = arg_len(args, i);
        u64 eq = 18446744073709551615;
        u64 k = 0;
        u64 kl = 0;
        u64 kp = 0;
        u64 vl = 0;
        u64 vp = 0;
        i = i + 1;
        while (k < l) {
            if (byte_at(p, k) == 61) { eq = k; break; }
            k = k + 1;
        }
        if (eq == 18446744073709551615) {
            lem_set_err((u64)"usage: sfsh lem config <name> KEY=VALUE", 39);
            return(0 - 1);
        }
        kl = trim_span(p, eq);
        kp = p + sh:tr_off;
        vl = trim_span(p + eq + 1, l - eq - 1);
        vp = p + eq + 1 + sh:tr_off;
        if (str_eq_lit(kp, kl, "backend") == 0 && str_eq_lit(kp, kl, "flake") == 0 && str_eq_lit(kp, kl, "description") == 0) {
            return(lem_err_named((u64)"unknown config key '", 20, kp, kl) - 1);
        }
        map_set(map, dup_bytes(kp, kl), kl, dup_bytes(vp, vl), vl);
    }
    if (lem_backend_for(map) == 0) { return(0 - 1); }
    if (1) {
        u64 keys = ub_new();
        u64 k = 0;
        map_collect_keys(map, keys);
        sort_key_pairs(keys);
        while (k < ub_len(keys) / 2) {
            sb_putn(content, ub_at(keys, k * 2), ub_at(keys, k * 2 + 1));
            sb_putc(content, 61);
            if (map_get(map, ub_at(keys, k * 2), ub_at(keys, k * 2 + 1)) == 1) {
                sb_putn(content, sh:gm_vptr, sh:gm_vlen);
            }
            sb_putc(content, 10);
            k = k + 1;
        }
    }
    if (lem_atomic_write(sb_ptr(configpath), sb_len(configpath), sb_ptr(content), sb_len(content)) == 0) { return(0 - 1); }
    lem_invalidate_cache(np3, nl3);
    out_str("updated configuration for '");
    out_write((u8*)np3, nl3);
    out_str("'\n");
    return(0);
}

fn lem_env_status(u64 np3, u64 nl3) -> i64 {
    u64 path = lem_env_path_sb(np3, nl3);
    u64 config = 0;
    u64 backend = 3;
    u64 active_env = 0;
    u64 active = 0;
    u64 pkpath = 0;
    u64 packages = 0;
    u64 varspath = 0;
    u64 vars_content = 0;
    u64 st = 0;
    u8 nb[24];
    if (lem_validate_name2(np3, nl3) == 0) { return(0 - 1); }
    st = stat_buf(sb_ptr(path), sb_len(path), 1);
    if (sh:st_found == 0) {
        return(lem_err_named((u64)"environment '", 13, np3, nl3) - 1);
    }
    config = lem_read_config(np3, nl3);
    if (lem_backend_for(config) == 0) { return(0 - 1); }
    backend = sh:lem_backend;
    active_env = lem_getenv((u64)"LEM_ENV", 7);
    if (active_env != 0 && strlen((u8*)active_env) == nl3 && memcmp((u8*)active_env, (u8*)np3, nl3) == 0) { active = 1; }
    pkpath = lem_file_path_sb(np3, nl3, (u8*)"packages");
    packages = lem_read_entries(sb_ptr(pkpath), sb_len(pkpath));
    varspath = lem_file_path_sb(np3, nl3, (u8*)"vars");
    vars_content = read_file_sb(sb_ptr(varspath), sb_len(varspath));
    out_str("environment: ");
    out_write((u8*)np3, nl3);
    if (active == 1) { out_str(" (active)"); }
    out_char(10);
    out_str("path: ");
    out_write((u8*)sb_ptr(path), sb_len(path));
    out_char(10);
    out_str("backend: ");
    out_str(lem_backend_str(backend));
    out_char(10);
    if (1) {
        u64 desc = lem_getenv_map(config, (u64)"description", 11);
        if (desc != 0) {
            out_str("description: ");
            out_str(desc);
            out_char(10);
        }
    }
    if (1) {
        u64 fl = lem_getenv_map(config, (u64)"flake", 5);
        if (fl != 0) {
            out_str("flake: ");
            out_str(fl);
            out_char(10);
        }
    }
    utoa(ub_len(packages) / 2, nb*adr);
    out_str("packages (");
    out_str(nb*adr);
    out_str("):\n");
    if (1) {
        u64 i = 0;
        while (i < ub_len(packages) / 2) {
            u64 state_ok = 1;
            if (backend == 2) {
                state_ok = lem_check_gentoo(ub_at(packages, i * 2), ub_at(packages, i * 2 + 1));
            }
            out_str("  ");
            out_write((u8*)ub_at(packages, i * 2), ub_at(packages, i * 2 + 1));
            if (backend == 2) {
                if (state_ok == 1) { out_str(" [installed]\n"); } else { out_str(" [missing]\n"); }
            } else {
                out_str(" [listed]\n");
            }
            i = i + 1;
        }
    }
    if (1) {
        u64 var_names = ub_new();
        u64 pos = 0;
        u64 cp = 0;
        u64 cl = 0;
        if (vars_content != 0) {
            cp = sb_ptr(vars_content);
            cl = sb_len(vars_content);
        }
        while (pos < cl) {
            u64 nxt = lem_next_line(cp, cl, pos);
            u64 tl = trim_span(cp + sh:ll_start, sh:ll_len);
            u64 tp = cp + sh:ll_start + sh:tr_off;
            u64 tp2 = tp;
            u64 tl2 = tl;
            u64 eq = 18446744073709551615;
            u64 k = 0;
            if (tl2 > 7 && memcmp((u8*)tp2, (u8*)"export ", 7) == 0) {
                tp2 = tp2 + 7;
                tl2 = tl2 - 7;
            }
            while (k < tl2) {
                if (byte_at(tp2, k) == 61) { eq = k; break; }
                k = k + 1;
            }
            if (eq != 18446744073709551615) {
                u64 kl = trim_span(tp2, eq);
                u64 kp = tp2 + sh:tr_off;
                if (kl > 0) {
                    ub_push(var_names, dup_bytes(kp, kl));
                    ub_push(var_names, kl);
                }
            }
            pos = nxt;
        }
        utoa(ub_len(var_names) / 2, nb*adr);
        out_str("vars (");
        out_str(nb*adr);
        out_str("):\n");
        pos = 0;
        while (pos < ub_len(var_names) / 2) {
            out_str("  ");
            out_write((u8*)ub_at(var_names, pos * 2), ub_at(var_names, pos * 2 + 1));
            out_char(10);
            pos = pos + 1;
        }
    }
    if (backend == 0 || backend == 1) {
        u64 hashp = lem_manifest_hash(np3, nl3);
        if (lem_read_cache(np3, nl3, hashp) != 0) {
            out_str("cache: valid\n");
        } else {
            out_str("cache: none or stale\n");
        }
    } else {
        out_str("cache: not used\n");
    }
    out_str("enter: sfsh lem enter ");
    out_write((u8*)np3, nl3);
    out_char(10);
    out_str("exec:  sfsh lem exec ");
    out_write((u8*)np3, nl3);
    out_str(" <command>\n");
    return(0);
}

fn lem_print_usage() {
    u64 usage = sb_new();
    u64 k = 0;
    u64 text = (u64)"usage: sfsh lem <command> [args]\ncommands:\ncreate <name> [packages...]     create an environment\nadd <name> <package>...         add packages\nrm-pkg <name> <package>...      remove packages\nset <name> KEY=VALUE            set a variable\nunset <name> KEY                remove a variable\nconfig <name> [KEY=VALUE]...    show or edit environment config\nlist                            list environments (* = active)\nactive                          print the active environment name\nstatus [name]                   show environment details\nenter <name>                    start sfsh inside the environment\nexec <name> <command...>        run a command in the environment\nexport <name>                   emit shell exports for eval\nclone <src> <dst>               copy an environment\nrename <old> <new>              rename an environment\nremove <name>                   delete an environment\nhelp                            show this help";
    while (byte_at(text, k) != 0) {
        sb_putc(usage, byte_at(text, k));
        k = k + 1;
    }
    out_write((u8*)sb_ptr(usage), sb_len(usage));
    out_char(10);
}

fn lem_main2(u64 args) -> i64 {
    u64 na = argc_of(args);
    u64 sub = 0;
    u64 rest_start = 2;
    if (na < 2) {
        lem_print_usage();
        return(0);
    }
    sub = arg_ptr(args, 1);
    if (str_eq_lit(sub, arg_len(args, 1), "help") == 1 || str_eq_lit(sub, arg_len(args, 1), "-h") == 1 || str_eq_lit(sub, arg_len(args, 1), "--help") == 1) {
        lem_print_usage();
        return(0);
    }
    if (str_eq_lit(sub, arg_len(args, 1), "list") == 1) {
        return(lem_print_list());
    }
    if (str_eq_lit(sub, arg_len(args, 1), "active") == 1) {
        u64 act = lem_getenv((u64)"LEM_ENV", 7);
        if (act != 0 && strlen((u8*)act) > 0) {
            out_write((u8*)act, strlen((u8*)act));
        } else {
            out_str("none");
        }
        out_char(10);
        return(0);
    }
    if (str_eq_lit(sub, arg_len(args, 1), "create") == 1) {
        u64 pkgs = ub_new();
        u64 k = 3;
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem create <name> [packages...]", 43);
            return(0 - 1);
        }
        while (k < na) {
            ub_push(pkgs, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(pkgs, arg_len(args, k));
            k = k + 1;
        }
        return(lem_create_env(arg_ptr(args, 2), arg_len(args, 2), pkgs));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "add") == 1) {
        u64 pkgs = ub_new();
        u64 k = 2;
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem add <name> <package>...", 39);
            return(0 - 1);
        }
        k = 3;
        while (k < na) {
            ub_push(pkgs, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(pkgs, arg_len(args, k));
            k = k + 1;
        }
        return(lem_add_package(arg_ptr(args, 2), arg_len(args, 2), pkgs));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "rm-pkg") == 1 || str_eq_lit(sub, arg_len(args, 1), "remove-pkg") == 1 || str_eq_lit(sub, arg_len(args, 1), "del-pkg") == 1) {
        u64 pkgs = ub_new();
        u64 k = 3;
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem rm-pkg <name> <package>...", 42);
            return(0 - 1);
        }
        while (k < na) {
            ub_push(pkgs, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
            ub_push(pkgs, arg_len(args, k));
            k = k + 1;
        }
        return(lem_remove_packages(arg_ptr(args, 2), arg_len(args, 2), pkgs));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "set") == 1) {
        if (na != 4) {
            lem_set_err((u64)"usage: sfsh lem set <name> KEY=VALUE", 36);
            return(0 - 1);
        }
        return(lem_set_var(arg_ptr(args, 2), arg_len(args, 2), arg_ptr(args, 3), arg_len(args, 3)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "unset") == 1) {
        if (na != 4) {
            lem_set_err((u64)"usage: sfsh lem unset <name> KEY", 32);
            return(0 - 1);
        }
        return(lem_unset_var(arg_ptr(args, 2), arg_len(args, 2), arg_ptr(args, 3), arg_len(args, 3)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "config") == 1) {
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem config <name> [KEY=VALUE]...", 44);
            return(0 - 1);
        }
        return(lem_config_cmd(arg_ptr(args, 2), arg_len(args, 2), args, 3));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "status") == 1) {
        u64 np3 = 0;
        u64 nl3 = 0;
        if (na > 2) {
            np3 = arg_ptr(args, 2);
            nl3 = arg_len(args, 2);
        } else {
            np3 = lem_getenv((u64)"LEM_ENV", 7);
            if (np3 == 0 || strlen((u8*)np3) == 0) {
                lem_set_err((u64)"usage: sfsh lem status [name] (no active environment)", 53);
                return(0 - 1);
            }
            nl3 = strlen((u8*)np3);
        }
        return(lem_env_status(np3, nl3));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "enter") == 1) {
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem enter <name>", 28);
            return(0 - 1);
        }
        return(lem_enter_env(arg_ptr(args, 2), arg_len(args, 2)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "exec") == 1) {
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem exec <name> <command...>", 40);
            return(0 - 1);
        }
        return(lem_exec_in_env(arg_ptr(args, 2), arg_len(args, 2), args, 3));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "export") == 1) {
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem export <name>", 29);
            return(0 - 1);
        }
        return(lem_export_env(arg_ptr(args, 2), arg_len(args, 2)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "clone") == 1) {
        if (na != 4) {
            lem_set_err((u64)"usage: sfsh lem clone <src> <dst>", 33);
            return(0 - 1);
        }
        return(lem_clone_env(arg_ptr(args, 2), arg_len(args, 2), arg_ptr(args, 3), arg_len(args, 3)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "rename") == 1) {
        if (na != 4) {
            lem_set_err((u64)"usage: sfsh lem rename <old> <new>", 34);
            return(0 - 1);
        }
        return(lem_rename_env(arg_ptr(args, 2), arg_len(args, 2), arg_ptr(args, 3), arg_len(args, 3)));
    }
    if (str_eq_lit(sub, arg_len(args, 1), "remove") == 1) {
        if (na < 3) {
            lem_set_err((u64)"usage: sfsh lem remove <name>", 29);
            return(0 - 1);
        }
        return(lem_remove_env(arg_ptr(args, 2), arg_len(args, 2)));
    }
    if (1) {
        u64 sb = sb_new();
        sb_puts(sb, "unknown lem command: ");
        sb_putn(sb, sub, arg_len(args, 1));
        lem_set_err_sb(sb);
    }
    return(0 - 1);
}

fn builtin_lem(u64 args) -> i64 {
    i64 code = lem_main2(args);
    if (code < 0) {
        eprint("lem: ");
        eprint_n(sh:lem_errp, sh:lem_errl);
        eprint("\n");
        return(1);
    }
    return(code);
}

fn run_builtin(u64 args) -> u64 {
    u64 p = arg_ptr(args, 0);
    u64 l = arg_len(args, 0);
    if (str_eq_lit(p, l, "cd") == 1) { return(ex_pack(0, builtin_cd(args))); }
    if (str_eq_lit(p, l, "exit") == 1) { return(ex_pack(4, parse_arg_i64(args, 1, 0))); }
    if (str_eq_lit(p, l, "export") == 1) { return(ex_pack(0, builtin_export(args))); }
    if (str_eq_lit(p, l, "unset") == 1) { return(ex_pack(0, builtin_unset(args))); }
    if (str_eq_lit(p, l, "alias") == 1) { return(ex_pack(0, builtin_alias(args))); }
    if (str_eq_lit(p, l, "unalias") == 1) { return(ex_pack(0, builtin_unalias(args))); }
    if (str_eq_lit(p, l, "source") == 1 || str_eq_lit(p, l, ".") == 1) { return(ex_pack(0, builtin_source(args))); }
    if (str_eq_lit(p, l, "eval") == 1) { return(ex_pack(0, builtin_eval(args))); }
    if (str_eq_lit(p, l, "set") == 1) { return(ex_pack(0, builtin_set(args))); }
    if (str_eq_lit(p, l, "shift") == 1) { return(ex_pack(0, builtin_shift(args))); }
    if (str_eq_lit(p, l, "local") == 1) { return(ex_pack(0, declare_runtime(args, 1))); }
    if (str_eq_lit(p, l, "declare") == 1 || str_eq_lit(p, l, "typeset") == 1) { return(ex_pack(0, declare_runtime(args, 0))); }
    if (str_eq_lit(p, l, "test") == 1 || str_eq_lit(p, l, "[") == 1) { return(ex_pack(0, builtin_test(args))); }
    if (str_eq_lit(p, l, "return") == 1) { return(ex_pack(1, parse_arg_i64(args, 1, (i64)sh:v_status))); }
    if (str_eq_lit(p, l, "break") == 1) {
        i64 n = parse_arg_i64(args, 1, 1);
        if (n < 1) { n = 1; }
        return(ex_pack(2, n));
    }
    if (str_eq_lit(p, l, "continue") == 1) {
        i64 n = parse_arg_i64(args, 1, 1);
        if (n < 1) { n = 1; }
        return(ex_pack(3, n));
    }
    if (str_eq_lit(p, l, ":") == 1) { return(ex_pack(0, 0)); }
    if (str_eq_lit(p, l, "echo") == 1) { return(ex_pack(0, builtin_echo(args))); }
    if (str_eq_lit(p, l, "true") == 1) { return(ex_pack(0, 0)); }
    if (str_eq_lit(p, l, "false") == 1) { return(ex_pack(0, 1)); }
    if (str_eq_lit(p, l, "pwd") == 1) { return(ex_pack(0, builtin_pwd())); }
    if (str_eq_lit(p, l, "readonly") == 1) { return(ex_pack(0, builtin_readonly(args))); }
    if (str_eq_lit(p, l, "shopt") == 1) { return(ex_pack(0, builtin_shopt(args))); }
    if (str_eq_lit(p, l, "let") == 1) { return(ex_pack(0, builtin_let(args))); }
    if (str_eq_lit(p, l, "builtin") == 1) {
        u64 na = argc_of(args);
        if (na < 2 || arg_eq(args, 1, "builtin") == 1) { return(ex_pack(0, 0)); }
        if (is_shell_builtin_name(arg_ptr(args, 1), arg_len(args, 1)) == 0) {
            eprint("sfsh: builtin: ");
            eprint_n(arg_ptr(args, 1), arg_len(args, 1));
            eprint(": not a shell builtin\n");
            return(ex_pack(0, 1));
        }
        if (1) {
            u64 sub = ub_new();
            u64 k = 1;
            while (k < na) {
                ub_push(sub, dup_bytes(arg_ptr(args, k), arg_len(args, k)));
                ub_push(sub, arg_len(args, k));
                k = k + 1;
            }
            return(run_builtin(sub));
        }
    }
    if (str_eq_lit(p, l, "read") == 1) { return(ex_pack(0, builtin_read(args))); }
    if (str_eq_lit(p, l, "jobs") == 1) { return(ex_pack(0, builtin_jobs())); }
    if (str_eq_lit(p, l, "wait") == 1) { return(ex_pack(0, builtin_wait(args))); }
    if (str_eq_lit(p, l, "fg") == 1) { return(ex_pack(0, builtin_fg(args))); }
    if (str_eq_lit(p, l, "bg") == 1) { return(ex_pack(0, builtin_bg(args))); }
    if (str_eq_lit(p, l, "disown") == 1) { return(ex_pack(0, builtin_disown(args))); }
    if (str_eq_lit(p, l, "trap") == 1) { return(ex_pack(0, builtin_trap(args))); }
    if (str_eq_lit(p, l, "umask") == 1) { return(ex_pack(0, builtin_umask(args))); }
    if (str_eq_lit(p, l, "type") == 1) { return(ex_pack(0, builtin_type(args))); }
    if (str_eq_lit(p, l, "hash") == 1) { return(ex_pack(0, builtin_hash(args))); }
    if (str_eq_lit(p, l, "kill") == 1) { return(ex_pack(0, builtin_kill(args))); }
    if (str_eq_lit(p, l, "caller") == 1) { return(ex_pack(0, builtin_caller(args))); }
    if (str_eq_lit(p, l, "times") == 1) { return(ex_pack(0, builtin_times())); }
    if (str_eq_lit(p, l, "ulimit") == 1) { return(ex_pack(0, builtin_ulimit(args))); }
    if (str_eq_lit(p, l, "getopt") == 1) { return(ex_pack(0, builtin_getopt(args))); }
    if (str_eq_lit(p, l, "getopts") == 1) { return(ex_pack(0, builtin_getopts(args))); }
    if (str_eq_lit(p, l, "mapfile") == 1 || str_eq_lit(p, l, "readarray") == 1) { return(ex_pack(0, builtin_mapfile(args))); }
    if (str_eq_lit(p, l, "pushd") == 1) { return(ex_pack(0, builtin_pushd(args))); }
    if (str_eq_lit(p, l, "popd") == 1) { return(ex_pack(0, builtin_popd(args))); }
    if (str_eq_lit(p, l, "dirs") == 1) { return(ex_pack(0, builtin_dirs(args))); }
    if (str_eq_lit(p, l, "command") == 1) { return(ex_pack(0, builtin_command(args))); }
    if (str_eq_lit(p, l, "coproc") == 1) { return(ex_pack(0, builtin_coproc(args))); }
    if (str_eq_lit(p, l, "lem") == 1) { return(ex_pack(0, builtin_lem(args))); }
    if (str_eq_lit(p, l, "printf") == 1) { return(ex_pack(0, builtin_printf(args))); }
    if (str_eq_lit(p, l, "time") == 1) { return(ex_pack(0, builtin_time(args))); }
    if (str_eq_lit(p, l, "exec") == 1) {
        u64 na = argc_of(args);
        if (na < 2) { return(ex_pack(0, 0)); }
        return(ex_pack(0, exec_external_now(args, 1, ub_new())));
    }
    return(ex_pack(0, 0));
}

// ---------- exec core: simple, pipeline, list, compounds ----------
fn fork_flush() -> u64 {
    out_flush();
    return(sys_fork());
}

fn extract_status(u64 st) -> i64 {
    u64 low = st & 127;
    if (low == 0) { return((i64)((st >> 8) & 255)); }
    if (low == 127) { return(128 + (i64)((st >> 8) & 255)); }
    return(128 + (i64)low);
}

fn wait_pid_status(u64 pid) -> i64 {
    u32 status = 0;
    u64 r = 0;
    while (1) {
        r = sys_wait4(pid, status*adr, 2, 0);
        if (syscall_error(r) == 1) {
            u64 e = 0 - r;
            if (e == 4) { run_pending_traps(); continue; }
            if (e == 10) { return(0); }
            eprint("waitpid: ");
            eprint_oserr2(e);
            eprint("\n");
            return(1);
        }
        return(extract_status((u64)status));
    }
}

fn build_envp(u64 assign_ub) -> u64 {
    u64 pairs = ub_new();
    u64 keys = ub_new();
    u64 k = 0;
    u64 arr = 0;
    u64 nenv = 0;
    map_collect_keys(sh:m_exported, keys);
    while (k < ub_len(keys) / 2) {
        u64 kp = ub_at(keys, k * 2);
        u64 kl = ub_at(keys, k * 2 + 1);
        ub_push(pairs, kp);
        ub_push(pairs, kl);
        if (map_get(sh:m_exported, kp, kl) == 1) {
            ub_push(pairs, dup_bytes(sh:gm_vptr, sh:gm_vlen));
            ub_push(pairs, sh:gm_vlen);
        } else {
            ub_push(pairs, dup_bytes((u64)"", 0));
            ub_push(pairs, 0);
        }
        k = k + 1;
    }
    k = 0;
    while (k < ub_len(assign_ub) / 4) {
        u64 np3 = ub_at(assign_ub, k * 4);
        u64 nl3 = ub_at(assign_ub, k * 4 + 1);
        u64 found = 0;
        u64 j = 0;
        while (j < ub_len(pairs) / 4) {
            if (ub_at(pairs, j * 4 + 1) == nl3 && (nl3 == 0 || memcmp((u8*)ub_at(pairs, j * 4), (u8*)np3, nl3) == 0)) {
                store_u64_at((u8*)load_u64_at((u8*)pairs, 0), j * 4 + 2, ub_at(assign_ub, k * 4 + 2));
                store_u64_at((u8*)load_u64_at((u8*)pairs, 0), j * 4 + 3, ub_at(assign_ub, k * 4 + 3));
                found = 1;
            }
            j = j + 1;
        }
        if (found == 0) {
            ub_push(pairs, np3);
            ub_push(pairs, nl3);
            ub_push(pairs, ub_at(assign_ub, k * 4 + 2));
            ub_push(pairs, ub_at(assign_ub, k * 4 + 3));
        }
        k = k + 1;
    }
    arr = malloc((ub_len(pairs) / 4 + 2) * 8);
    k = 0;
    while (k < ub_len(pairs) / 4) {
        u64 sb = sb_new();
        u64 zp = 0;
        sb_putn(sb, ub_at(pairs, k * 4), ub_at(pairs, k * 4 + 1));
        sb_putc(sb, 61);
        sb_putn(sb, ub_at(pairs, k * 4 + 2), ub_at(pairs, k * 4 + 3));
        zp = dup_bytes(sb_ptr(sb), sb_len(sb));
        store_u64_at((u8*)arr, nenv, zp);
        nenv = nenv + 1;
        k = k + 1;
    }
    store_u64_at((u8*)arr, nenv, 0);
    return((u64)arr);
}

fn build_argv(u64 args, u64 start) -> u64 {
    u64 na = argc_of(args);
    u64 arr = malloc((na - start + 2) * 8);
    u64 i = start;
    u64 j = 0;
    while (i < na) {
        store_u64_at((u8*)arr, j, dup_bytes(arg_ptr(args, i), arg_len(args, i)));
        j = j + 1;
        i = i + 1;
    }
    store_u64_at((u8*)arr, j, 0);
    return((u64)arr);
}

fn exec_search(u64 args, u64 start, u64 assign_ub) -> u64 {
    u64 namep = arg_ptr(args, start);
    u64 namel = arg_len(args, start);
    u64 argv = build_argv(args, start);
    u64 envp = build_envp(assign_ub);
    u64 namez = dup_bytes(namep, namel);
    u64 has_slash = 0;
    u64 k = 0;
    u64 last_err = 2;
    u64 saw_acc = 0;
    u64 i = 0;
    u64 pathp = 0;
    u64 pathl = 0;
    sh:exec_errno = 2;
    sh:exec_cand = dup_bytes(namep, namel);
    sh:exec_candlen = namel;
    while (k < namel) {
        if (byte_at(namep, k) == 47) { has_slash = 1; }
        k = k + 1;
    }
    if (has_slash == 1) {
        u64 r = sys_execve((u8*)namez, (u8*)argv, (u8*)envp);
        sh:exec_errno = 0 - r;
        return(0);
    }
    vars_get_wrapped((u64)"PATH", 4);
    if (sh:vg_found == 1) {
        pathp = dup_bytes(sh:vg_ptr, sh:vg_len);
        pathl = sh:vg_len;
    } else {
        pathp = dup_bytes((u64)"/bin:/usr/bin", 13);
        pathl = 13;
    }
    if (1) {
        u64 foundassign = 0;
        u64 j = 0;
        while (j < ub_len(assign_ub) / 4) {
            if (ub_at(assign_ub, j * 4 + 1) == 4 && memcmp((u8*)ub_at(assign_ub, j * 4), (u8*)"PATH", 4) == 0) {
                pathp = ub_at(assign_ub, j * 4 + 2);
                pathl = ub_at(assign_ub, j * 4 + 3);
                foundassign = 1;
            }
            j = j + 1;
        }
        foundassign = foundassign;
    }
    while (1) {
        u64 segstart = i;
        u64 segend = i;
        u64 cand = sb_new();
        u64 r = 0;
        u64 e = 0;
        while (segend < pathl && byte_at(pathp, segend) != 58) { segend = segend + 1; }
        if (segend > segstart) {
            sb_putn(cand, pathp + segstart, segend - segstart);
            sb_putc(cand, 47);
        }
        sb_putn(cand, namep, namel);
        sh:exec_cand = dup_bytes(sb_ptr(cand), sb_len(cand));
        sh:exec_candlen = sb_len(cand);
        r = sys_execve((u8*)dup_bytes(sb_ptr(cand), sb_len(cand)), (u8*)argv, (u8*)envp);
        if (syscall_error(r) == 0) { return(1); }
        e = 0 - r;
        if (e == 13) { saw_acc = 1; }
        last_err = e;
        if (segend >= pathl) { break; }
        i = segend + 1;
    }
    if (saw_acc == 1) { last_err = 13; }
    sh:exec_errno = last_err;
    return(0);
}

fn exec_external_now(u64 args, u64 start, u64 assign_ub) -> i64 {
    u64 ok = exec_search(args, start, assign_ub);
    u64 sb = sb_new();
    if (ok == 1) { return(0); }
    sb_puts(sb, "exec: ");
    os_err_sb(sb, sh:exec_errno);
    sb_putc(sb, 10);
    write_all(2, sb_ptr(sb), sb_len(sb));
    return(1);
}

fn func_lookup(u64 p, u64 l) -> u64 {
    if (map_get(sh:m_funcs, p, l) == 0) { return(18446744073709551615); }
    if (strict_i64(sh:gm_vptr, sh:gm_vlen) == 0) { return(18446744073709551615); }
    return((u64)parse_i64_dec(sh:gm_vptr, sh:gm_vlen));
}

fn flb_push(u64 v) {
    if (sh:flb_ub == 0) { sh:flb_ub = ub_new(); }
    ub_push(sh:flb_ub, v);
}

fn flb_pop() {
    if (sh:flb_ub != 0 && ub_len(sh:flb_ub) > 0) {
        store_u64_at((u8*)sh:flb_ub, 1, ub_len(sh:flb_ub) - 1);
    }
}

fn flb_last() -> u64 {
    if (sh:flb_ub == 0 || ub_len(sh:flb_ub) == 0) { return(0); }
    return(ub_at(sh:flb_ub, ub_len(sh:flb_ub) - 1));
}

fn fnames_push(u64 p, u64 l) {
    sh:fn_ptr = grow_u64arr(sh:fn_ptr, sh:fn_cap, (sh:fn_n + 1) * 2 + 16);
    sh:fn_len = grow_u64arr(sh:fn_len, sh:fn_cap, (sh:fn_n + 1) * 2 + 16);
    if (sh:fn_cap == 0) { sh:fn_cap = 1024; }
    while (sh:fn_cap < (sh:fn_n + 1) * 2 + 16) { sh:fn_cap = sh:fn_cap * 2; }
    store_u64_at((u8*)sh:fn_ptr, sh:fn_n * 2, dup_bytes(p, l));
    store_u64_at((u8*)sh:fn_len, sh:fn_n, l);
    sh:fn_n = sh:fn_n + 1;
}

fn positional_snapshot() -> u64 {
    u64 ub = ub_new();
    u64 i = 0;
    while (i < sh:pos_n) {
        ub_push(ub, dup_bytes(load_u64_at((u8*)sh:pos_ptr, i * 2), load_u64_at((u8*)sh:pos_len, i)));
        ub_push(ub, load_u64_at((u8*)sh:pos_len, i));
        i = i + 1;
    }
    return(ub);
}

fn execute_builtin_or_func(u64 args, u64 assign_ub, u64 rfirst, u64 rcnt, u64 func_cid) -> u64 {
    u64 saved = save_fds_list(rfirst, rcnt);
    u64 result = ex_pack(0, 0);
    u64 saved_asg = ub_new();
    u64 i = 0;
    u64 j = 0;
    if (apply_redirects(rfirst, rcnt) == 0) {
        restore_fds_list(saved);
        return(ex_pack(0, 1));
    }
    while (i < ub_len(assign_ub) / 4) {
        u64 np3 = ub_at(assign_ub, i * 4);
        u64 nl3 = ub_at(assign_ub, i * 4 + 1);
        vars_get_wrapped(np3, nl3);
        ub_push(saved_asg, dup_bytes(np3, nl3));
        ub_push(saved_asg, nl3);
        if (sh:vg_found == 1) {
            ub_push(saved_asg, 1);
            ub_push(saved_asg, dup_bytes(sh:vg_ptr, sh:vg_len));
            ub_push(saved_asg, sh:vg_len);
        } else {
            ub_push(saved_asg, 0);
            ub_push(saved_asg, dup_bytes((u64)"", 0));
            ub_push(saved_asg, 0);
        }
        vars_set(np3, nl3, ub_at(assign_ub, i * 4 + 2), ub_at(assign_ub, i * 4 + 3), 0);
        i = i + 1;
    }
    if (func_cid != 18446744073709551615) {
        u64 body = load_u64_at((u8*)sh:c_c, func_cid);
        u64 oldpos = positional_snapshot();
        u64 rest = ub_new();
        j = 1;
        vars_push_local();
        sh:v_funcdepth = sh:v_funcdepth + 1;
        flb_push(sh:v_loopdepth);
        fnames_push(arg_ptr(args, 0), arg_len(args, 0));
        while (j < argc_of(args)) {
            ub_push(rest, dup_bytes(arg_ptr(args, j), arg_len(args, j)));
            ub_push(rest, arg_len(args, j));
            j = j + 1;
        }
        vars_set_positional(rest);
        result = execute_command(body, 0, 0);
        run_hook_trap2((u64)"RETURN", 6, 2);
        vars_set_positional(oldpos);
        if (sh:fn_n > 0) { sh:fn_n = sh:fn_n - 1; }
        flb_pop();
        sh:v_funcdepth = sh:v_funcdepth - 1;
        vars_pop_local();
        if (ex_kind(result) == 1) { result = ex_pack(0, ex_valr(result)); }
    } else {
        result = run_builtin(args);
    }
    out_flush();
    if (arg_eq(args, 0, "exec") == 1 && argc_of(args) < 2) {
        u64 k = 0;
        while (k < ub_len(saved) / 2) {
            sys_close(ub_at(saved, k * 2 + 1));
            k = k + 1;
        }
        return(result);
    }
    if (1) {
        u64 total = ub_len(saved_asg) / 5;
        u64 idx = total;
        while (idx > 0) {
            idx = idx - 1;
            u64 b6 = idx * 5;
            if (ub_at(saved_asg, b6 + 2) == 1) {
                vars_set(ub_at(saved_asg, b6), ub_at(saved_asg, b6 + 1), ub_at(saved_asg, b6 + 3), ub_at(saved_asg, b6 + 4), 0);
            } else {
                vars_unset(ub_at(saved_asg, b6), ub_at(saved_asg, b6 + 1));
            }
        }
    }
    restore_fds_list(saved);
    return(result);
}

fn is_noexec_disable_words(u64 wfirst, u64 wcnt) -> u64 {
    u64 i = 0;
    u64 has_plus_n = 0;
    u64 has_plus_o = 0;
    u64 has_noexec = 0;
    if (wcnt == 0) { return(0); }
    while (i < wcnt) {
        u64 wid = load_u64_at((u8*)sh:wl_ptr, wfirst + i);
        u64 first = load_u64_at((u8*)sh:w_first, wid);
        u64 cnt = load_u64_at((u8*)sh:w_np, wid);
        u64 pid = 0;
        u64 kind = 0;
        u64 txt = 0;
        if (cnt != 1) { return(0); }
        pid = load_u64_at((u8*)sh:topl_ptr, first);
        kind = load_u64_at((u8*)sh:p_kind, pid);
        txt = word_str_sb(wid);
        if (kind == 0 || kind == 1) {
            if (i == 0 && str_eq_lit(sb_ptr(txt), sb_len(txt), "set") == 0) { return(0); }
            if (str_eq_lit(sb_ptr(txt), sb_len(txt), "+n") == 1) { has_plus_n = 1; }
            if (str_eq_lit(sb_ptr(txt), sb_len(txt), "+o") == 1) { has_plus_o = 1; }
            if (str_eq_lit(sb_ptr(txt), sb_len(txt), "noexec") == 1) { has_noexec = 1; }
        } else {
            return(0);
        }
        i = i + 1;
    }
    if (has_plus_n == 1) { return(1); }
    if (has_plus_o == 1 && has_noexec == 1) { return(1); }
    return(0);
}

fn args_from_expanded(u64 expanded) -> u64 {
    u64 args = ub_new();
    u64 i = 0;
    while (i < ub_len(expanded) / 2) {
        ub_push(args, dup_bytes(ub_at(expanded, i * 2), ub_at(expanded, i * 2 + 1)));
        ub_push(args, ub_at(expanded, i * 2 + 1));
        i = i + 1;
    }
    return(args);
}

fn execute_external(u64 args, u64 assign_ub, u64 rfirst, u64 rcnt, u64 background, u64 pgid_opt) -> u64 {
    u64 jpids3 = ub_new();
    u64 jcmd3 = 0;
    u64 jid3 = 0;
    u64 st3 = 0;
    u64 slot3 = 0;
    u64 pid = fork_flush();
    if (syscall_error(pid) == 1) {
        eprint("fork: ");
        eprint_oserr2(0 - pid);
        eprint("\n");
        return(ex_pack(0, 1));
    }
    if (pid == 0) {
        u64 my_pgid = 0;
        u64 i = 0;
        if (pgid_opt != 0) { my_pgid = pgid_opt; }
        sys_setpgid(0, my_pgid);
        if (sh:jobctl_on == 1) { jobctl_child_reset(); }
        if (apply_redirects(rfirst, rcnt) == 0) { shell_exit(1); }
        exec_search(args, 0, assign_ub);
        if (sh:exec_errno == 8 || sh:exec_errno == 13) {
            u64 content = sb_new();
            u8 buf[8192];
            i64 fd = open_path_flags(arg_ptr(args, 0), arg_len(args, 0), 0, 0);
            if (fd >= 0) {
                while (1) {
                    i64 n = sys_read((u64)fd, buf*adr, 8192);
                    if (n <= 0) { break; }
                    sb_putn(content, buf*adr, (u64)n);
                }
                sys_close((u64)fd);
                while (i < ub_len(assign_ub) / 4) {
                    vars_set_force(ub_at(assign_ub, i * 4), ub_at(assign_ub, i * 4 + 1), ub_at(assign_ub, i * 4 + 2), ub_at(assign_ub, i * 4 + 3), 1);
                    i = i + 1;
                }
                shell_exit((i64)execute_script_text(sb_ptr(content), sb_len(content)));
            }
        }
        if (sh:ext_cmd_err == 1) { eprint("command: "); } else { eprint("sfsh: "); }
        eprint_n(arg_ptr(args, 0), arg_len(args, 0));
        if (sh:pipe_simple == 1 && sh:exec_errno == 2) {
            eprint(": command not found\n");
            shell_exit(127);
        }
        eprint(": ");
        eprint_oserr2(sh:exec_errno);
        eprint("\n");
        if (sh:exec_errno == 2) { shell_exit(127); }
        shell_exit(126);
    }
    if (1) {
        u64 child_pgid = pid;
        u64 use_pgid = pid;
        if (pgid_opt != 0) { use_pgid = pgid_opt; }
        sys_setpgid(pid, use_pgid);
        child_pgid = use_pgid;
        if (background == 1) {
            u64 jpids = ub_new();
            u64 jcmd = args_join_from(args, 0);
            ub_push(jpids, pid);
            u64 id = jobs_add2(pid, jpids, sb_ptr(jcmd), sb_len(jcmd));
            if (is_interactive() == 1) {
                u8 nb[24];
                out_str("[");
                utoa(id, nb*adr);
                out_str(nb*adr);
                out_str("] ");
                utoa(pid, nb*adr);
                out_str(nb*adr);
                out_char(10);
                out_flush();
            }
            sh:v_lastbg = pid;
            return(ex_pack(0, 0));
        }
        if (sh:jobctl_on == 1 && pgid_opt == 0) {
            tcsetpgrp0(use_pgid);
            if (wait_raw_blocking(pid, 2) == 1) {
                st3 = sh:wr_code;
                tcsetpgrp0(sh:shell_pgid);
                if (sh:wr_kind == 3) {
                    u8 nb3[24];
                    ub_push(jpids3, pid);
                    jcmd3 = args_join_from(args, 0);
                    jid3 = jobs_add2(use_pgid, jpids3, sb_ptr(jcmd3), sb_len(jcmd3));
                    slot3 = (u64)jobs_find_slot(jid3);
                    store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 6, 1);
                    store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 7, st3);
                    out_char(91);
                    utoa(jid3, nb3*adr);
                    out_str(nb3*adr);
                    out_str("] Stopped ");
                    out_write((u8*)sb_ptr(jcmd3), sb_len(jcmd3));
                    out_char(10);
                    out_flush();
                    return(ex_pack(0, (i64)st3));
                }
                return(ex_pack(0, (i64)st3));
            }
            tcsetpgrp0(sh:shell_pgid);
            return(ex_pack(0, 0));
        }
        return(ex_pack(0, (i64)wait_pid_status(pid)));
    }
}

fn execute_simple(u64 cid, u64 background, u64 pgid_opt) -> u64 {
    u64 r = 0;
    run_hook_trap2((u64)"DEBUG", 5, 1);
    r = execute_simple_body(cid, background, pgid_opt);
    if (ex_kind(r) == 0 || ex_kind(r) == 1 || ex_kind(r) == 4) {
        maybe_run_err_trap2(ex_valr(r));
    }
    return(r);
}

fn execute_simple_body(u64 cid, u64 background, u64 pgid_opt) -> u64 {
    u64 afirst = load_u64_at((u8*)sh:c_a, cid);
    u64 acnt = load_u64_at((u8*)sh:c_b, cid);
    u64 wfirst = load_u64_at((u8*)sh:c_c, cid);
    u64 wcnt = load_u64_at((u8*)sh:c_d, cid);
    u64 rfirst = load_u64_at((u8*)sh:c_e, cid);
    u64 rcnt = load_u64_at((u8*)sh:c_f, cid);
    u64 ps_saved = 0;
    u64 result = ex_pack(0, 0);
    u64 ai = 0;
    if (sh:ps_ub == 0) { sh:ps_ub = ub_new(); }
    ps_saved = ub_len(sh:ps_ub) / 2;
    if (sh:v_noexec == 1 && is_noexec_disable_words(wfirst, wcnt) == 0) {
        if (wcnt == 0 || 1) { }
        result = ex_pack(0, 0);
        procsub_scope_end(ps_saved, background == 0);
        return(result);
    }
    if (wcnt == 0) {
        u64 saved = save_fds_list(rfirst, rcnt);
        u64 failed = 0;
        if (apply_redirects(rfirst, rcnt) == 0) {
            restore_fds_list(saved);
            procsub_scope_end(ps_saved, background == 0);
            return(ex_pack(0, 1));
        }
        while (ai < acnt) {
            u64 pairs = ub_new();
            apply_assignment_to_ub(afirst + ai, pairs);
            if (ub_len(pairs) > 0) {
                u64 np3 = ub_at(pairs, 0);
                u64 nl3 = ub_at(pairs, 1);
                if (vars_is_readonly(np3, nl3) == 1) {
                    eprint("sfsh: ");
                    eprint_n(np3, nl3);
                    eprint(": readonly variable\n");
                    failed = 1;
                } else {
                    vars_set(np3, nl3, ub_at(pairs, 2), ub_at(pairs, 3), 0);
                }
            }
            ai = ai + 1;
        }
        restore_fds_list(saved);
        procsub_scope_end(ps_saved, background == 0);
        if (failed == 1) { return(ex_pack(4, 1)); }
        return(ex_pack(0, 0));
    }
    if (1) {
        u64 expanded = ub_new();
        u64 assign_ub = ub_new();
        u64 assignment_failed = 0;
        u64 args = 0;
        u64 func_cid = 18446744073709551615;
        u64 wi = 0;
        while (wi < wcnt) {
            u64 wid = load_u64_at((u8*)sh:wl_ptr, wfirst + wi);
            u64 fields = expand_word(wid);
            u64 fi = 0;
            while (fi < ub_len(fields) / 2) {
                ub_push(expanded, ub_at(fields, fi * 2));
                ub_push(expanded, ub_at(fields, fi * 2 + 1));
                fi = fi + 1;
            }
            wi = wi + 1;
        }
        if (sh:v_nounset == 1) {
            procsub_scope_end(ps_saved, background == 0);
            return(ex_pack(4, 127));
        }
        if (sh:v_globerr == 1) {
            procsub_scope_end(ps_saved, background == 0);
            return(ex_pack(0, 1));
        }
        ai = 0;
        while (ai < acnt) {
            u64 pairs = ub_new();
            u64 before = ub_len(assign_ub);
            apply_assignment_to_ub(afirst + ai, pairs);
            if (ub_len(pairs) > 0) {
                u64 np3 = ub_at(pairs, 0);
                u64 nl3 = ub_at(pairs, 1);
                if (vars_is_readonly(np3, nl3) == 1) {
                    eprint("sfsh: ");
                    eprint_n(np3, nl3);
                    eprint(": readonly variable\n");
                    assignment_failed = 1;
                } else {
                    ub_push(assign_ub, np3);
                    ub_push(assign_ub, nl3);
                    ub_push(assign_ub, ub_at(pairs, 2));
                    ub_push(assign_ub, ub_at(pairs, 3));
                }
            }
            before = before;
            ai = ai + 1;
        }
        if (ub_len(expanded) == 0) {
            u64 saved = save_fds_list(rfirst, rcnt);
            u64 ok = apply_redirects(rfirst, rcnt);
            restore_fds_list(saved);
            procsub_scope_end(ps_saved, background == 0);
            if (ok == 0) { return(ex_pack(0, 1)); }
            if (assignment_failed == 1) { return(ex_pack(4, 1)); }
            return(ex_pack(0, 0));
        }
        args = args_from_expanded(expanded);
        if (argc_of(args) == 1 && arg_len(args, 0) >= 4 && byte_at(arg_ptr(args, 0), 0) == 40 && byte_at(arg_ptr(args, 0), 1) == 40 && byte_at(arg_ptr(args, 0), arg_len(args, 0) - 1) == 41 && byte_at(arg_ptr(args, 0), arg_len(args, 0) - 2) == 41) {
            u64 ob = sb_new();
            eval_arith_sb(ob, arg_ptr(args, 0) + 2, arg_len(args, 0) - 4);
            procsub_scope_end(ps_saved, background == 0);
            if (strict_i64(sb_ptr(ob), sb_len(ob)) == 1 && parse_i64_dec(sb_ptr(ob), sb_len(ob)) != 0) {
                return(ex_pack(0, 0));
            }
            return(ex_pack(0, 1));
        }
        if (argc_of(args) > 0 && arg_eq(args, 0, "--") == 1) {
            u64 na = ub_new();
            u64 k = 1;
            while (k < argc_of(args)) {
                ub_push(na, ub_at(args, k * 2));
                ub_push(na, ub_at(args, k * 2 + 1));
                k = k + 1;
            }
            args = na;
            if (argc_of(args) == 0) {
                u64 saved = save_fds_list(rfirst, rcnt);
                u64 ok = apply_redirects(rfirst, rcnt);
                restore_fds_list(saved);
                procsub_scope_end(ps_saved, background == 0);
                if (ok == 1) { return(ex_pack(0, 0)); }
                return(ex_pack(0, 1));
            }
        }
        if (1) {
            u64 alias_val = 0;
            if (map_get(sh:m_alias, arg_ptr(args, 0), arg_len(args, 0)) == 1) {
                alias_val = dup_bytes(sh:gm_vptr, sh:gm_vlen);
            }
            if (alias_val != 0) {
                u64 aw = ub_new();
                u64 cur = sb_new();
                u64 sup = sb_new();
                u64 k = 0;
                u64 al = sh:gm_vlen;
                u64 ap2 = alias_val;
                while (k <= al) {
                    if (k == al || byte_at(ap2, k) == 32 || byte_at(ap2, k) == 9 || byte_at(ap2, k) == 10) {
                        if (sb_len(cur) > 0) {
                            ub_push(aw, dup_bytes(sb_ptr(cur), sb_len(cur)));
                            ub_push(aw, sb_len(cur));
                            store_u64_at((u8*)cur, 1, 0);
                        }
                        sup = sup;
                    } else {
                        sb_putc(cur, byte_at(ap2, k));
                    }
                    k = k + 1;
                }
                if (ub_len(aw) > 0) {
                    u64 merged = ub_new();
                    u64 m = 0;
                    while (m < ub_len(aw) / 2) {
                        ub_push(merged, ub_at(aw, m * 2));
                        ub_push(merged, ub_at(aw, m * 2 + 1));
                        m = m + 1;
                    }
                    m = 1;
                    while (m < argc_of(args)) {
                        ub_push(merged, ub_at(args, m * 2));
                        ub_push(merged, ub_at(args, m * 2 + 1));
                        m = m + 1;
                    }
                    args = merged;
                }
            }
        }
        if (argc_of(args) > 0 && arg_eq(args, 0, "--") == 1) {
            u64 na2 = ub_new();
            u64 k2 = 1;
            while (k2 < argc_of(args)) {
                ub_push(na2, ub_at(args, k2 * 2));
                ub_push(na2, ub_at(args, k2 * 2 + 1));
                k2 = k2 + 1;
            }
            args = na2;
            if (argc_of(args) == 0) {
                u64 saved2 = save_fds_list(rfirst, rcnt);
                u64 ok2 = apply_redirects(rfirst, rcnt);
                restore_fds_list(saved2);
                procsub_scope_end(ps_saved, background == 0);
                if (ok2 == 1) { return(ex_pack(0, 0)); }
                return(ex_pack(0, 1));
            }
        }
        if (sh:opt_x == 1) {
            u64 tr = sb_new();
            u64 k3 = 0;
            sb_puts(tr, "+ ");
            while (k3 < ub_len(assign_ub) / 4) {
                sb_putn(tr, ub_at(assign_ub, k3 * 4), ub_at(assign_ub, k3 * 4 + 1));
                sb_putc(tr, 61);
                sb_putn(tr, ub_at(assign_ub, k3 * 4 + 2), ub_at(assign_ub, k3 * 4 + 3));
                sb_putc(tr, 32);
                k3 = k3 + 1;
            }
            k3 = 0;
            while (k3 < argc_of(args)) {
                if (k3 > 0) { sb_putc(tr, 32); }
                sb_putn(tr, arg_ptr(args, k3), arg_len(args, k3));
                k3 = k3 + 1;
            }
            sb_putc(tr, 10);
            write_all(2, sb_ptr(tr), sb_len(tr));
        }
        func_cid = func_lookup(arg_ptr(args, 0), arg_len(args, 0));
        if (is_shell_builtin_name(arg_ptr(args, 0), arg_len(args, 0)) == 1 || func_cid != 18446744073709551615) {
            if (background == 1) {
                u64 pid = fork_flush();
                if (syscall_error(pid) == 1) {
                    procsub_scope_end(ps_saved, 0);
                    return(ex_pack(0, 1));
                }
                if (pid == 0) {
                    if (sh:jobctl_on == 1) { sys_setpgid(0, 0); }
                    u64 r2 = execute_builtin_or_func(args, assign_ub, rfirst, rcnt, func_cid);
                    run_exit_trap_once();
                    shell_exit(ex_valr(r2));
                }
                if (sh:jobctl_on == 1) { sys_setpgid(pid, pid); }
                if (1) {
                    u64 jpids2 = ub_new();
                    u64 jcmd2 = args_join_from(args, 0);
                    ub_push(jpids2, pid);
                    u64 id2 = jobs_add2(pid, jpids2, sb_ptr(jcmd2), sb_len(jcmd2));
                    if (is_interactive() == 1) {
                        u8 nb2[24];
                        out_str("[");
                        utoa(id2, nb2*adr);
                        out_str(nb2*adr);
                        out_str("] ");
                        utoa(pid, nb2*adr);
                        out_str(nb2*adr);
                        out_char(10);
                        out_flush();
                    }
                }
                sh:v_lastbg = pid;
                procsub_scope_end(ps_saved, 0);
                return(ex_pack(0, 0));
            }
            result = execute_builtin_or_func(args, assign_ub, rfirst, rcnt, func_cid);
            procsub_scope_end(ps_saved, background == 0);
            return(result);
        }
        result = execute_external(args, assign_ub, rfirst, rcnt, background, pgid_opt);
        procsub_scope_end(ps_saved, background == 0);
        return(result);
    }
}

fn procsub_scope_end(u64 saved_len, u64 blocking) {
    u64 i = saved_len;
    u32 status = 0;
    if (sh:ps_ub == 0) { return; }
    while (i < ub_len(sh:ps_ub) / 2) {
        u64 fd = ub_at(sh:ps_ub, i * 2);
        u64 pid = ub_at(sh:ps_ub, i * 2 + 1);
        sys_close(fd);
        if (blocking == 1) {
            sys_wait4(pid, status*adr, 0, 0);
        } else {
            sys_wait4(pid, status*adr, 1, 0);
        }
        i = i + 1;
    }
    store_u64_at((u8*)sh:ps_ub, 1, saved_len * 2);
}

fn pipe_fd0(u8* pf) -> u64 {
    return((u64)pf[0] | (((u64)pf[1]) << 8) | (((u64)pf[2]) << 16) | (((u64)pf[3]) << 24));
}

fn pipe_fd1(u8* pf) -> u64 {
    return((u64)pf[4] | (((u64)pf[5]) << 8) | (((u64)pf[6]) << 16) | (((u64)pf[7]) << 24));
}

fn spawn_procsub(u64 pptr, u64 plen, u64 is_in, u64 outb) {
    u8* pf = malloc(16);
    u64 pid = 0;
    u64 rfd = 0;
    u64 wfd = 0;
    u64 fd = 0;
    u8 nb[24];
    if (pf == null) {
        sb_puts(outb, "/dev/null");
        return;
    }
    if (syscall_error(sys_pipe(pf)) == 1) {
        sb_puts(outb, "/dev/null");
        return;
    }
    rfd = pipe_fd0(pf);
    wfd = pipe_fd1(pf);
    pid = fork_flush();
    if (syscall_error(pid) == 1) {
        sb_puts(outb, "/dev/null");
        return;
    }
    if (pid == 0) {
        if (is_in == 1) {
            sys_close(rfd);
            sys_dup2(wfd, 1);
            sys_close(wfd);
        } else {
            sys_close(wfd);
            sys_dup2(rfd, 0);
            sys_close(rfd);
        }
        sys_setpgid(0, 0);
        shell_exit((i64)execute_script_text(pptr, plen));
    }
    if (is_in == 1) {
        sys_close(wfd);
        fd = rfd;
    } else {
        sys_close(rfd);
        fd = wfd;
    }
    if (sh:ps_ub == 0) { sh:ps_ub = ub_new(); }
    ub_push(sh:ps_ub, fd);
    ub_push(sh:ps_ub, pid);
    sb_puts(outb, "/dev/fd/");
    utoa(fd, nb*adr);
    sb_puts(outb, nb*adr);
}

fn read_cmd_substitution(u64 pptr, u64 plen) -> u64 {
    u64 i = 0;
    u64 ls = 0;
    u64 le = 0;
    u64 wid = 0;
    u64 v = 0;
    u64 content = sb_new();
    u8 buf[8192];
    i64 fd = 0;
    sh:cs_found = 0;
    sh:cs_data = 0;
    while (i < plen && (byte_at(pptr, i) == 32 || byte_at(pptr, i) == 9 || byte_at(pptr, i) == 10 || byte_at(pptr, i) == 13 || byte_at(pptr, i) == 11 || byte_at(pptr, i) == 12)) { i = i + 1; }
    if (i >= plen || byte_at(pptr, i) != 60) { return(0); }
    if (i + 1 >= plen) { return(0); }
    if (byte_at(pptr, i + 1) == 40) { return(0); }
    ls = i + 1;
    le = plen;
    while (ls < le && (byte_at(pptr, ls) == 32 || byte_at(pptr, ls) == 9 || byte_at(pptr, ls) == 10 || byte_at(pptr, ls) == 13)) { ls = ls + 1; }
    while (le > ls && (byte_at(pptr, le - 1) == 32 || byte_at(pptr, le - 1) == 9 || byte_at(pptr, le - 1) == 10 || byte_at(pptr, le - 1) == 13)) { le = le - 1; }
    if (ls >= le) { return(0); }
    wid = parse_word_range(pptr + ls, le - ls, 0);
    v = expand_assignment(wid);
    if (1) {
        u64 tp = sb_ptr(v);
        u64 tl = sb_len(v);
        u64 a = 0;
        u64 b = tl;
        while (a < b && (byte_at(tp, a) == 32 || byte_at(tp, a) == 9 || byte_at(tp, a) == 10 || byte_at(tp, a) == 13)) { a = a + 1; }
        while (b > a && (byte_at(tp, b - 1) == 32 || byte_at(tp, b - 1) == 9 || byte_at(tp, b - 1) == 10 || byte_at(tp, b - 1) == 13)) { b = b - 1; }
        fd = open_path_flags(tp + a, b - a, 0, 0);
        if (fd < 0) { return(0); }
        while (1) {
            i64 n = sys_read((u64)fd, buf*adr, 8192);
            if (n <= 0) { break; }
            sb_putn(content, buf*adr, (u64)n);
        }
        sys_close((u64)fd);
    }
    sh:cs_found = 1;
    sh:cs_data = dup_bytes(sb_ptr(content), sb_len(content));
    sh:cs_datalen = sb_len(content);
    return(1);
}

fn cmd_substitute(u64 outb, u64 pptr, u64 plen) {
    u8* pf = malloc(16);
    u64 pid = 0;
    u64 rfd = 0;
    u64 wfd = 0;
    u64 data = sb_new();
    u8 buf[8192];
    u64 i = 0;
    u32 status = 0;
    if (pf == null) { return; }
    if (syscall_error(sys_pipe(pf)) == 1) { return; }
    rfd = pipe_fd0(pf);
    wfd = pipe_fd1(pf);
    pid = fork_flush();
    if (syscall_error(pid) == 1) { return; }
    if (pid == 0) {
        sys_close(rfd);
        sys_dup2(wfd, 1);
        sys_close(wfd);
        sys_setpgid(0, 0);
        read_cmd_substitution(pptr, plen);
        if (sh:cs_found == 1) {
            write_all(1, sh:cs_data, sh:cs_datalen);
            shell_exit(0);
        }
        shell_exit((i64)execute_script_text(pptr, plen));
    }
    sys_close(wfd);
    while (1) {
        i64 n = sys_read(rfd, buf*adr, 8192);
        if (n <= 0) { break; }
        sb_putn(data, buf*adr, (u64)n);
    }
    sys_close(rfd);
    sys_wait4(pid, status*adr, 0, 0);
    i = sb_len(data);
    while (i > 0 && byte_at(sb_ptr(data), i - 1) == 10) { i = i - 1; }
    sb_putn(outb, sb_ptr(data), i);
}

fn execute_pipeline(u64 cid, u64 background) -> u64 {
    u64 first = load_u64_at((u8*)sh:c_a, cid);
    u64 cnt = load_u64_at((u8*)sh:c_b, cid);
    u64 pipes = ub_new();
    u64 children = ub_new();
    u64 pgid = 0;
    u64 inline_status = 0;
    u64 have_inline = 0;
    u64 lastpipe = 0;
    u64 last_status = 0;
    u64 any_stopped = 0;
    u64 i = 0;
    u64 j = 0;
    u64 statuses = ub_new();
    if (cnt == 0) { return(ex_pack(0, 0)); }
    if (cnt == 1) { return(execute_command(load_u64_at((u8*)sh:cl_ptr, first), background, 0)); }
    if (vars_shopt((u64)"lastpipe", 8) == 1 && is_interactive() == 0 && background == 0) { lastpipe = 1; }
    while (i < cnt - 1) {
        u8* pf = malloc(16);
        if (syscall_error(sys_pipe(pf)) == 1) { return(ex_pack(0, 1)); }
        ub_push(pipes, pipe_fd0(pf));
        ub_push(pipes, pipe_fd1(pf));
        i = i + 1;
    }
    i = 0;
    while (i < cnt) {
        u64 sub = load_u64_at((u8*)sh:cl_ptr, first + i);
        if (lastpipe == 1 && i == cnt - 1) {
            u64 saved0 = sys_dup(0);
            u64 r = 0;
            sys_dup2(ub_at(pipes, (i - 1) * 2), 0);
            j = 0;
            while (j < ub_len(pipes) / 2) {
                sys_close(ub_at(pipes, j * 2));
                sys_close(ub_at(pipes, j * 2 + 1));
                j = j + 1;
            }
            r = execute_command(sub, 0, 0);
            inline_status = (u64)ex_valr(r);
            have_inline = 1;
            if (syscall_error(saved0) == 0) {
                sys_dup2(saved0, 0);
                sys_close(saved0);
            }
            i = i + 1;
            continue;
        }
        if (1) {
            u64 pid = fork_flush();
            if (syscall_error(pid) == 1) {
                eprint("fork: ");
                eprint_oserr2(0 - pid);
                eprint("\n");
                j = 0;
                while (j < ub_len(pipes) / 2) {
                    sys_close(ub_at(pipes, j * 2));
                    sys_close(ub_at(pipes, j * 2 + 1));
                    j = j + 1;
                }
                return(ex_pack(0, 1));
            }
            if (pid == 0) {
                u64 r2 = 0;
                if (i > 0) { sys_dup2(ub_at(pipes, (i - 1) * 2), 0); }
                if (i < cnt - 1) { sys_dup2(ub_at(pipes, i * 2 + 1), 1); }
                j = 0;
                while (j < ub_len(pipes) / 2) {
                    sys_close(ub_at(pipes, j * 2));
                    sys_close(ub_at(pipes, j * 2 + 1));
                    j = j + 1;
                }
                sys_setpgid(0, pgid);
                if (sh:jobctl_on == 1) { jobctl_child_reset(); }
                if (cmd_kind_of(sub) == 0) { sh:pipe_simple = 1; }
                r2 = execute_command(sub, 0, pgid);
                shell_exit(ex_valr(r2));
            }
            if (pgid == 0) { pgid = pid; }
            sys_setpgid(pid, pgid);
            ub_push(children, pid);
        }
        i = i + 1;
    }
    j = 0;
    while (j < ub_len(pipes) / 2) {
        sys_close(ub_at(pipes, j * 2));
        sys_close(ub_at(pipes, j * 2 + 1));
        j = j + 1;
    }
    if (background == 1) {
        u64 id = jobs_add2(pgid, children, (u64)"pipeline", 8);
        if (is_interactive() == 1) {
            u8 nb[24];
            out_str("[");
            utoa(id, nb*adr);
            out_str(nb*adr);
            out_str("] ");
            utoa(pgid, nb*adr);
            out_str(nb*adr);
            out_char(10);
            out_flush();
        }
        sh:v_lastbg = pgid;
        return(ex_pack(0, 0));
    }
    if (1) {
        u64 pipefail = sh:opt_p;
        u64 k = 0;
        if (sh:jobctl_on == 1) { tcsetpgrp0(pgid); }
        while (k < ub_len(children)) {
            u64 st = 0;
            u8 nb2[24];
            u64 mag = 0;
            if (sh:jobctl_on == 1) {
                if (wait_raw_blocking(ub_at(children, k), 2) == 1) {
                    st = sh:wr_code;
                    if (sh:wr_kind == 3) { any_stopped = 1; }
                }
            } else {
                st = (u64)wait_pid_status(ub_at(children, k));
            }
            mag = mag;
            utoa(st, nb2*adr);
            ub_push(statuses, dup_bytes(nb2*adr, strlen(nb2*adr)));
            ub_push(statuses, strlen(nb2*adr));
            if (pipefail == 0 || st != 0) { last_status = st; }
            k = k + 1;
        }
        if (sh:jobctl_on == 1) {
            tcsetpgrp0(sh:shell_pgid);
            if (any_stopped == 1) {
                u64 id3 = jobs_add2(pgid, children, (u64)"pipeline", 8);
                u64 slot3 = (u64)jobs_find_slot(id3);
                u8 nb3[24];
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 6, 1);
                store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 7, 148);
                out_char(91);
                utoa(id3, nb3*adr);
                out_str(nb3*adr);
                out_str("] Stopped pipeline");
                out_char(10);
                out_flush();
                last_status = 148;
            }
        }
    }
    if (have_inline == 1) {
        u8 nb3[24];
        utoa(inline_status, nb3*adr);
        ub_push(statuses, dup_bytes(nb3*adr, strlen(nb3*adr)));
        ub_push(statuses, strlen(nb3*adr));
        if (sh:opt_p == 0 || inline_status != 0) { last_status = inline_status; }
    }
    vars_set_array((u64)"PIPESTATUS", 10, statuses);
    return(ex_pack(0, (i64)last_status));
}

fn execute_list(u64 cid) -> u64 {
    u64 first = load_u64_at((u8*)sh:c_a, cid);
    u64 cnt = load_u64_at((u8*)sh:c_b, cid);
    i64 last = 0;
    u64 run_current = 1;
    u64 i = 0;
    while (i < cnt) {
        u64 sub = load_u64_at((u8*)sh:lp_cmd, first + i);
        u64 opptr = load_u64_at((u8*)sh:lp_opptr, first + i);
        u64 oplen = load_u64_at((u8*)sh:lp_oplen, first + i);
        u64 bg = 0;
        if (sh:v_noexec_stop == 1) { break; }
        if (oplen == 1 && byte_at(opptr, 0) == 38) { bg = 1; }
        if (run_current == 1) {
            u64 is_negated = 0;
            u64 is_cond = 0;
            u64 old_suppress = sh:v_suppress;
            u64 r = 0;
            if (cmd_kind_of(sub) == 13) { is_negated = 1; }
            if (oplen == 2 && (str_eq_lit(opptr, oplen, "&&") == 1 || str_eq_lit(opptr, oplen, "||") == 1)) { is_cond = 1; }
            if (is_cond == 1) { sh:v_suppress = 1; }
            r = execute_command(sub, bg, 0);
            sh:v_suppress = old_suppress;
            if (ex_kind(r) == 1) {
                if (sh:v_funcdepth == 0) {
                    last = 2;
                } else {
                    return(r);
                }
            } else if (ex_kind(r) == 4) {
                return(r);
            } else if (ex_kind(r) == 2 || ex_kind(r) == 3) {
                if (sh:v_loopdepth <= flb_last()) {
                    last = 0;
                } else {
                    return(r);
                }
            } else {
                last = ex_valr(r);
            }
            sh:v_status = (u64)last;
            run_pending_traps();
            if (sh:opt_e == 1 && last != 0 && bg == 0 && is_cond == 0 && is_negated == 0 && sh:v_suppress == 0) {
                return(ex_pack(4, last));
            }
        }
        if (oplen == 2 && str_eq_lit(opptr, oplen, "&&") == 1) {
            if (last == 0) { run_current = 1; } else { run_current = 0; }
        } else if (oplen == 2 && str_eq_lit(opptr, oplen, "||") == 1) {
            if (last != 0) { run_current = 1; } else { run_current = 0; }
        } else {
            run_current = 1;
        }
        i = i + 1;
    }
    return(ex_pack(0, last));
}

fn loop_result_check(u64 r) -> u64 {
    return(ex_kind(r));
}

fn execute_command(u64 cid, u64 background, u64 pgid_opt) -> u64 {
    u64 kind = cmd_kind_of(cid);
    u64 a = 0;
    u64 b = 0;
    u64 c = 0;
    u64 d = 0;
    a = load_u64_at((u8*)sh:c_a, cid);
    b = load_u64_at((u8*)sh:c_b, cid);
    c = load_u64_at((u8*)sh:c_c, cid);
    d = load_u64_at((u8*)sh:c_d, cid);
    if (kind == 17) { return(ex_pack(0, 0)); }
    if (kind == 0) { return(execute_simple(cid, background, pgid_opt)); }
    if (kind == 1) { return(execute_pipeline(cid, background)); }
    if (kind == 2) { return(execute_list(cid)); }
    if (kind == 3) {
        u64 old_e = sh:opt_e;
        u64 old_sup = sh:v_suppress;
        u64 r = 0;
        i64 st = 0;
        sh:opt_e = 0;
        sh:v_suppress = 1;
        r = execute_command(a, 0, 0);
        sh:opt_e = old_e;
        sh:v_suppress = old_sup;
        if (ex_kind(r) != 0) { return(r); }
        st = ex_valr(r);
        sh:v_status = (u64)st;
        if (st == 0) { return(execute_command(b, 0, 0)); }
        if (d == 1) { return(execute_command(c, 0, 0)); }
        return(ex_pack(0, 0));
    }
    if (kind == 4) {
        u64 items = ub_new();
        u64 last = 0;
        u64 wi = 0;
        u64 ii = 0;
        while (wi < d) {
            u64 fields = expand_word(load_u64_at((u8*)sh:wl_ptr, c + wi));
            u64 fi = 0;
            while (fi < ub_len(fields) / 2) {
                ub_push(items, ub_at(fields, fi * 2));
                ub_push(items, ub_at(fields, fi * 2 + 1));
                fi = fi + 1;
            }
            wi = wi + 1;
        }
        if (ub_len(items) == 0) {
            items = positional_snapshot();
        }
        sh:v_loopdepth = sh:v_loopdepth + 1;
        while (ii < ub_len(items) / 2) {
            u64 r = 0;
            if (sh:v_noexec_stop == 1) { break; }
            vars_set(a, b, ub_at(items, ii * 2), ub_at(items, ii * 2 + 1), 0);
            r = execute_command(load_u64_at((u8*)sh:c_e, cid), 0, 0);
            if (ex_kind(r) == 2) {
                if (ex_valr(r) <= 1) { break; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(2, ex_valr(r) - 1));
            }
            if (ex_kind(r) == 3) {
                if (ex_valr(r) <= 1) { ii = ii + 1; continue; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(3, ex_valr(r) - 1));
            }
            if (ex_kind(r) == 1 || ex_kind(r) == 4) {
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(r);
            }
            last = (u64)ex_valr(r);
            ii = ii + 1;
        }
        sh:v_loopdepth = sh:v_loopdepth - 1;
        return(ex_pack(0, (i64)last));
    }
    if (kind == 5) {
        u64 items = ub_new();
        u64 wi = 0;
        u64 last = 0;
        u64 line = sb_new();
        u64 done = 0;
        while (wi < d) {
            u64 fields = expand_word(load_u64_at((u8*)sh:wl_ptr, c + wi));
            u64 fi = 0;
            while (fi < ub_len(fields) / 2) {
                ub_push(items, ub_at(fields, fi * 2));
                ub_push(items, ub_at(fields, fi * 2 + 1));
                fi = fi + 1;
            }
            wi = wi + 1;
        }
        if (ub_len(items) == 0) { items = positional_snapshot(); }
        sh:v_loopdepth = sh:v_loopdepth + 1;
        while (done == 0) {
            u64 ii = 0;
            u64 r = 0;
            u64 nw = 0;
            u64 choice = 0;
            u64 valid = 0;
            if (sh:v_noexec_stop == 1) { break; }
            while (ii < ub_len(items) / 2) {
                u8 nb[24];
                utoa(ii + 1, nb*adr);
                eprint(nb*adr);
                eprint(") ");
                eprint_n(ub_at(items, ii * 2), ub_at(items, ii * 2 + 1));
                eprint("\n");
                ii = ii + 1;
            }
            eprint("? ");
            store_u64_at((u8*)line, 1, 0);
            nw = read_line_fd0(line);
            if (nw == 0) { break; }
            choice = trim_range(sb_ptr(line), sb_len(line));
            if (choice == 0) { continue; }
            if (is_all_digits(sb_ptr(line) + sh:pa_offset, choice) == 1) {
                u64 nn = parse_usize_dec(sb_ptr(line) + sh:pa_offset, choice);
                if (nn >= 1 && nn <= ub_len(items) / 2) {
                    valid = 1;
                    vars_set(a, b, ub_at(items, (nn - 1) * 2), ub_at(items, (nn - 1) * 2 + 1), 0);
                }
            }
            if (valid == 0) { continue; }
            r = execute_command(load_u64_at((u8*)sh:c_e, cid), 0, 0);
            if (ex_kind(r) == 2) {
                if (ex_valr(r) <= 1) { break; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(2, ex_valr(r) - 1));
            }
            if (ex_kind(r) == 3) {
                if (ex_valr(r) <= 1) { continue; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(3, ex_valr(r) - 1));
            }
            if (ex_kind(r) == 1 || ex_kind(r) == 4) {
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(r);
            }
            last = (u64)ex_valr(r);
        }
        sh:v_loopdepth = sh:v_loopdepth - 1;
        return(ex_pack(0, (i64)last));
    }
    if (kind == 6) {
        u64 body = load_u64_at((u8*)sh:c_j, cid);
        u64 ob = sb_new();
        if (c == 1) { eval_arith_sb(ob, a, b); }
        sh:v_loopdepth = sh:v_loopdepth + 1;
        while (1) {
            u64 r = 0;
            u64 cont = 0;
            if (sh:v_noexec_stop == 1) { break; }
            if (load_u64_at((u8*)sh:c_f, cid) == 1) {
                u64 ob2 = sb_new();
                eval_arith_sb(ob2, d, load_u64_at((u8*)sh:c_e, cid));
                if (strict_i64(sb_ptr(ob2), sb_len(ob2)) == 1 && parse_i64_dec(sb_ptr(ob2), sb_len(ob2)) == 0) { break; }
                if (strict_i64(sb_ptr(ob2), sb_len(ob2)) == 0) { break; }
            }
            r = execute_command(body, 0, 0);
            if (ex_kind(r) == 2) {
                if (ex_valr(r) <= 1) { break; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(2, ex_valr(r) - 1));
            }
            if (ex_kind(r) == 3) {
                if (ex_valr(r) <= 1) { cont = 1; }
                else {
                    sh:v_loopdepth = sh:v_loopdepth - 1;
                    return(ex_pack(3, ex_valr(r) - 1));
                }
            } else if (ex_kind(r) == 1 || ex_kind(r) == 4) {
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(r);
            } else {
                sh:v_status = (u64)ex_valr(r);
            }
            if (load_u64_at((u8*)sh:c_i, cid) == 1) {
                u64 ob3 = sb_new();
                eval_arith_sb(ob3, load_u64_at((u8*)sh:c_g, cid), load_u64_at((u8*)sh:c_h, cid));
            }
            if (cont == 1) { continue; }
        }
        sh:v_loopdepth = sh:v_loopdepth - 1;
        return(ex_pack(0, (i64)sh:v_status));
    }
    if (kind == 7 || kind == 8) {
        u64 last = 0;
        sh:v_loopdepth = sh:v_loopdepth + 1;
        while (1) {
            u64 old_e = sh:opt_e;
            u64 old_sup = sh:v_suppress;
            u64 r = 0;
            i64 st = 0;
            u64 rr = 0;
            if (sh:v_noexec_stop == 1) { break; }
            sh:opt_e = 0;
            sh:v_suppress = 1;
            r = execute_command(a, 0, 0);
            sh:opt_e = old_e;
            sh:v_suppress = old_sup;
            if (ex_kind(r) != 0) {
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(r);
            }
            st = ex_valr(r);
            sh:v_status = (u64)st;
            if (kind == 7 && st != 0) { break; }
            if (kind == 8 && st == 0) { break; }
            rr = execute_command(b, 0, 0);
            if (ex_kind(rr) == 2) {
                if (ex_valr(rr) <= 1) { break; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(2, ex_valr(rr) - 1));
            }
            if (ex_kind(rr) == 3) {
                if (ex_valr(rr) <= 1) { continue; }
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(ex_pack(3, ex_valr(rr) - 1));
            }
            if (ex_kind(rr) == 1 || ex_kind(rr) == 4) {
                sh:v_loopdepth = sh:v_loopdepth - 1;
                return(rr);
            }
            last = (u64)ex_valr(rr);
        }
        sh:v_loopdepth = sh:v_loopdepth - 1;
        return(ex_pack(0, (i64)last));
    }
    if (kind == 9) {
        u64 wv = expand_assignment(a);
        u64 last = 0;
        u64 force_next = 0;
        u64 ai2 = 0;
        u64 vp = sb_ptr(wv);
        u64 vl = sb_len(wv);
        while (ai2 < c) {
            u64 arm = b + ai2;
            u64 pf = load_u64_at((u8*)sh:arm_pf, arm);
            u64 pc = load_u64_at((u8*)sh:arm_pc, arm);
            u64 acmd = load_u64_at((u8*)sh:arm_cmd, arm);
            u64 sep = load_u64_at((u8*)sh:arm_sep, arm);
            u64 run = force_next;
            u64 pi = 0;
            u64 r = 0;
            force_next = 0;
            if (sh:v_noexec_stop == 1) { break; }
            if (run == 0) {
                while (pi < pc) {
                    u64 pv = expand_assignment(load_u64_at((u8*)sh:wl_ptr, pf + pi));
                    if (match_glob_with(sb_ptr(pv), sb_len(pv), vp, vl, vars_shopt((u64)"nocasematch", 11)) == 1) {
                        run = 1;
                        break;
                    }
                    pi = pi + 1;
                }
            }
            if (run == 0) {
                ai2 = ai2 + 1;
                continue;
            }
            r = execute_command(acmd, 0, 0);
            if (ex_kind(r) != 0) { return(r); }
            last = (u64)ex_valr(r);
            if (sep == 0) { return(ex_pack(0, (i64)last)); }
            if (sep == 1) { force_next = 1; }
            ai2 = ai2 + 1;
        }
        return(ex_pack(0, (i64)last));
    }
    if (kind == 10) {
        map_set(sh:m_funcs, a, b, dec_dup(cid), strlen((u8*)dec_dup(cid)));
        return(ex_pack(0, 0));
    }
    if (kind == 11) {
        u64 pid = fork_flush();
        if (syscall_error(pid) == 1) { return(ex_pack(0, 1)); }
        if (pid == 0) {
            if (sh:jobctl_on == 1 && pgid_opt == 0) { sys_setpgid(0, 0); }
            u64 r = execute_command(a, 0, pgid_opt);
            run_exit_trap_once();
            shell_exit(ex_valr(r));
        }
        if (sh:jobctl_on == 1 && pgid_opt == 0) { sys_setpgid(pid, pid); }
        if (background == 1) {
            u64 spids = ub_new();
            ub_push(spids, pid);
            u64 id = jobs_add2(pid, spids, (u64)"subshell", 8);
            if (is_interactive() == 1) {
                u8 nb[24];
                out_str("[");
                utoa(id, nb*adr);
                out_str(nb*adr);
                out_str("] ");
                utoa(pid, nb*adr);
                out_str(nb*adr);
                out_char(10);
                out_flush();
            }
            sh:v_lastbg = pid;
            return(ex_pack(0, 0));
        }
        if (sh:jobctl_on == 1 && pgid_opt == 0) {
            u64 spids3 = ub_new();
            u64 id3 = 0;
            u64 slot3 = 0;
            u64 st3 = 0;
            u8 nb3[24];
            tcsetpgrp0(pid);
            if (wait_raw_blocking(pid, 2) == 1) {
                st3 = sh:wr_code;
                tcsetpgrp0(sh:shell_pgid);
                if (sh:wr_kind == 3) {
                    ub_push(spids3, pid);
                    id3 = jobs_add2(pid, spids3, (u64)"subshell", 8);
                    slot3 = (u64)jobs_find_slot(id3);
                    store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 6, 1);
                    store_u64_at((u8*)load_u64_at((u8*)sh:jobtab, 0), slot3 * 8 + 7, st3);
                    out_char(91);
                    utoa(id3, nb3*adr);
                    out_str(nb3*adr);
                    out_str("] Stopped subshell");
                    out_char(10);
                    out_flush();
                    return(ex_pack(0, (i64)st3));
                }
                return(ex_pack(0, (i64)st3));
            }
            tcsetpgrp0(sh:shell_pgid);
            return(ex_pack(0, 0));
        }
        return(ex_pack(0, (i64)wait_pid_status(pid)));
    }
    if (kind == 12) { return(execute_command(a, 0, 0)); }
    if (kind == 13) {
        u64 r = execute_command(a, background, pgid_opt);
        if (ex_kind(r) == 0) {
            if (ex_valr(r) == 0) { return(ex_pack(0, 1)); }
            return(ex_pack(0, 0));
        }
        return(r);
    }
    if (kind == 14) {
        if (eval_cond(a) == 1) { return(ex_pack(0, 0)); }
        return(ex_pack(0, 1));
    }
    if (kind == 15) {
        u64 pid = fork_flush();
        if (syscall_error(pid) == 1) { return(ex_pack(0, 1)); }
        if (pid == 0) {
            i64 fd = open_path_flags((u64)"/dev/null", 9, 1, 0);
            u64 r = 0;
            if (fd >= 0) { dup_fd_to((u64)fd, 1); }
            r = execute_command(d, 0, 0);
            shell_exit(ex_valr(r));
        }
        if (sh:jobctl_on == 1) { sys_setpgid(pid, pid); }
        if (1) {
            u64 cpids = ub_new();
            ub_push(cpids, pid);
            jobs_add2(pid, cpids, (u64)"coproc", 6);
        }
        sh:v_lastbg = pid;
        vars_set((u64)"COPROC_PID", 10, dec_dup(pid), strlen((u8*)dec_dup(pid)), 0);
        if (c == 1) {
            u64 nm = sb_new();
            sb_putn(nm, a, b);
            sb_puts(nm, "_PID");
            vars_set(sb_ptr(nm), sb_len(nm), dec_dup(pid), strlen((u8*)dec_dup(pid)), 0);
        }
        return(ex_pack(0, 0));
    }
    if (kind == 16) {
        u64 saved = save_fds_list(b, c);
        u64 r = 0;
        if (apply_redirects(b, c) == 1) {
            r = execute_command(a, background, pgid_opt);
        } else {
            r = ex_pack(0, 1);
        }
        out_flush();
        restore_fds_list(saved);
        return(r);
    }
    return(ex_pack(0, 0));
}

fn read_line_fd0(u64 outb) -> u64 {
    u8 one[2];
    u64 n = 0;
    while (1) {
        i64 r = sys_read(0, one*adr, 1);
        if (r <= 0) { break; }
        n = n + 1;
        sb_putc(outb, one[0]);
        if (one[0] == 10) { break; }
    }
    return(n);
}

fn execute_script_text(u64 pptr, u64 plen) -> u64 {
    u64 save_ptr = sh:in_ptr;
    u64 save_len = sh:in_len;
    u64 save_pos = sh:in_pos;
    u64 save_tok = sh:tok_len;
    u64 save_base = sh:tok_base;
    u64 save_hd = sh:hd_n;
    u64 save_perr = sh:p_err;
    u64 save_perrptr = sh:p_errptr;
    u64 root = 0;
    u64 r = 0;
    u64 errp = 0;
    sh:in_ptr = pptr;
    sh:in_len = plen;
    sh:in_pos = 0;
    sh:tok_base = sh:tok_len;
    lex_all();
    root = parse_all();
    if (sh:p_err == 1) {
        errp = dup_bytes(sh:p_errptr, strlen((u8*)sh:p_errptr));
        eprint("sfsh: syntax error: ");
        eprint(errp);
        eprint("\n");
        sh:in_ptr = save_ptr;
        sh:in_len = save_len;
        sh:in_pos = save_pos;
        sh:tok_len = save_tok;
        sh:tok_base = save_base;
        sh:hd_n = save_hd;
        sh:p_err = save_perr;
        sh:p_errptr = save_perrptr;
        return(2);
    }
    r = execute_command(root, 0, 0);
    sh:in_ptr = save_ptr;
    sh:in_len = save_len;
    sh:in_pos = save_pos;
    sh:tok_len = save_tok;
    sh:tok_base = save_base;
    sh:hd_n = save_hd;
    sh:p_err = save_perr;
    sh:p_errptr = save_perrptr;
    run_pending_traps();
    if (sh:v_nounset == 1) {
        sh:v_nounset = 0;
        run_exit_trap_once();
        shell_exit(127);
    }
    if (sh:v_globerr == 1) {
        sh:v_globerr = 0;
        run_exit_trap_once();
        shell_exit(1);
    }
    if (ex_kind(r) == 4) {
        run_exit_trap_once();
        shell_exit(ex_valr(r));
    }
    if (ex_kind(r) == 2) {
        eprint("sfsh: break: only meaningful in a loop\n");
        return(1);
    }
    if (ex_kind(r) == 3) {
        eprint("sfsh: continue: only meaningful in a loop\n");
        return(1);
    }
    return((u64)ex_valr(r));
}

// ---------- shell CLI / main ----------
fn read_all_stdin_sb() -> u64 {
    u8 buf[8192];
    u64 sb = sb_new();
    while (1) {
        i64 n = sys_read(0, buf*adr, 8192);
        if (n <= 0) { break; }
        sb_putn(sb, buf*adr, (u64)n);
    }
    return(sb);
}

fn read_file_sb(u64 pptr, u64 plen) -> u64 {
    u8 buf[8192];
    u64 sb = sb_new();
    i64 fd = open_path_flags(pptr, plen, 0, 0);
    if (fd < 0) { return(0); }
    while (1) {
        i64 n = sys_read((u64)fd, buf*adr, 8192);
        if (n <= 0) { break; }
        sb_putn(sb, buf*adr, (u64)n);
    }
    sys_close((u64)fd);
    return(sb);
}

fn builtin_whoami() -> i64 {
    u64 uid = sys_geteuid();
    u64 content = read_file_sb((u64)"/etc/passwd", 11);
    u64 pos = 0;
    u64 len = sb_len(content);
    u8* data = (u8*)sb_ptr(content);
    u64 found = 0;
    if (content != 0) {
        while (pos < len) {
            u64 ls = pos;
            u64 le = pos;
            u64 c1 = ls;
            u64 c2 = ls;
            u64 k = ls;
            while (pos < len && data[pos] != 10) { pos = pos + 1; }
            le = pos;
            if (pos < len) { pos = pos + 1; }
            while (k < le && data[k] != 58) { k = k + 1; }
            c1 = k;
            k = k + 1;
            while (k < le && data[k] != 58) { k = k + 1; }
            c2 = k;
            if (c1 < le && c2 < le && is_all_digits((u64)(data + c1 + 1), c2 - c1 - 1) == 1) {
                if (parse_usize_dec((u64)(data + c1 + 1), c2 - c1 - 1) == uid) {
                    out_write(data + ls, c1 - ls);
                    out_char(10);
                    found = 1;
                    break;
                }
            }
        }
    }
    if (found == 1) { return(0); }
    vars_get_wrapped((u64)"USER", 4);
    if (sh:vg_found == 1) {
        out_write((u8*)sh:vg_ptr, sh:vg_len);
        out_char(10);
        return(0);
    }
    eprint("whoami: cannot find name for user ID\n");
    return(1);
}

fn set_argv0(u64 pptr, u64 plen) {
    sh:v_argv0 = dup_bytes(pptr, plen);
    sh:v_argv0len = plen;
}


fn source_if_exists2(u64 pptr, u64 plen) -> u64 {
    u64 st = stat_buf(pptr, plen, 1);
    u64 content = 0;
    if (sh:st_found == 0) { return(0); }
    if ((stat_mode(st) & 61440) != 32768) { return(0); }
    content = read_file_sb(pptr, plen);
    if (content == 0) { return(0); }
    execute_script_text(sb_ptr(content), sb_len(content));
    return(1);
}

// ---------- interactive REPL (raw-mode line editor, mirrors Rust main loop) ----------
fn repl_contains(u64 p, u64 l, u64 needle, u64 nlen) -> u64 {
    u64 i = 0;
    u8* s = (u8*)p;
    u8* nd = (u8*)needle;
    u64 j = 0;
    u64 ok = 0;
    if (nlen == 0) { return(1); }
    if (nlen > l) { return(0); }
    while (i + nlen <= l) {
        j = 0;
        ok = 1;
        while (j < nlen) {
            if (s[i + j] != nd[j]) { ok = 0; break; }
            j = j + 1;
        }
        if (ok == 1) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn repl_color_level() -> u64 {
    u64 termp = 0;
    u64 terml = 0;
    u64 ctp = 0;
    u64 ctl = 0;
    if (fd_isatty(1) == 0) { return(0); }
    vars_get_wrapped((u64)"NO_COLOR", 8);
    if (sh:vg_found == 1) { return(0); }
    vars_get_wrapped((u64)"TERM", 4);
    if (sh:vg_found == 1) {
        termp = dup_bytes(sh:vg_ptr, sh:vg_len);
        terml = sh:vg_len;
    }
    if (str_eq_lit(termp, terml, "dumb") == 1) { return(0); }
    vars_get_wrapped((u64)"COLORTERM", 9);
    if (sh:vg_found == 1) {
        ctp = dup_bytes(sh:vg_ptr, sh:vg_len);
        ctl = sh:vg_len;
    }
    if (str_eq_lit(ctp, ctl, "truecolor") == 1 || str_eq_lit(ctp, ctl, "24bit") == 1) { return(3); }
    if (repl_contains(termp, terml, (u64)"kitty", 5) == 1) { return(3); }
    if (repl_contains(termp, terml, (u64)"truecolor", 9) == 1) { return(3); }
    if (repl_contains(termp, terml, (u64)"direct", 6) == 1) { return(3); }
    if (repl_contains(termp, terml, (u64)"24bit", 5) == 1) { return(3); }
    if (repl_contains(termp, terml, (u64)"256color", 8) == 1) { return(2); }
    return(1);
}

fn repl_color(u64 sb, u64 lvl, u64 kind) {
    if (lvl == 0) { return; }
    if (kind == 0) { sb_puts(sb, (u8*)"\033[0m"); return; }
    if (lvl == 1) {
        if (kind == 1) { sb_puts(sb, (u8*)"\033[32m"); }
        if (kind == 2) { sb_puts(sb, (u8*)"\033[31m"); }
        if (kind == 3) { sb_puts(sb, (u8*)"\033[35m"); }
        if (kind == 4) { sb_puts(sb, (u8*)"\033[34m"); }
        return;
    }
    if (lvl == 2) {
        if (kind == 1) { sb_puts(sb, (u8*)"\033[38;5;114m"); }
        if (kind == 2) { sb_puts(sb, (u8*)"\033[38;5;167m"); }
        if (kind == 3) { sb_puts(sb, (u8*)"\033[38;5;183m"); }
        if (kind == 4) { sb_puts(sb, (u8*)"\033[38;5;117m"); }
        return;
    }
    if (kind == 1) { sb_puts(sb, (u8*)"\033[38;2;166;227;161m"); }
    if (kind == 2) { sb_puts(sb, (u8*)"\033[38;2;243;139;168m"); }
    if (kind == 3) { sb_puts(sb, (u8*)"\033[38;2;203;166;247m"); }
    if (kind == 4) { sb_puts(sb, (u8*)"\033[38;2;137;180;250m"); }
}

fn repl_hostname_sb(u64 sb) {
    u64 content = read_file_sb((u64)"/proc/sys/kernel/hostname", 25);
    u64 ln = 0;
    u64 i = 0;
    if (content == 0) {
        sb_puts(sb, (u8*)"unknown");
        return;
    }
    ln = sb_len(content);
    while (ln > 0) {
        u8 c = sb_byte(content, ln - 1);
        if (c == 10 || c == 13 || c == 32 || c == 9) { ln = ln - 1; } else { break; }
    }
    while (i < ln) {
        u8 c = sb_byte(content, i);
        if (c == 10 || c == 13 || c == 32 || c == 9) { break; }
        sb_putc(sb, c);
        i = i + 1;
    }
    if (sb_len(sb) == 0) { sb_puts(sb, (u8*)"unknown"); }
}

fn repl_cwd_sb(u64 sb) {
    u8 buf[4096];
    u64 r = sys_getcwd(buf*adr, 4096);
    if (syscall_error(r) == 0) {
        sb_puts(sb, buf*adr);
    }
}

fn repl_num_sb(u64 sb, u64 v) {
    u8 nb[24];
    utoa(v, nb*adr);
    sb_puts(sb, nb*adr);
}

fn repl_expand_ps(u64 out, u64 p, u64 l) {
    u64 i = 0;
    u8* s = (u8*)p;
    u8 c = 0;
    u8 nc = 0;
    u64 tmp = 0;
    while (i < l) {
        c = s[i];
        if (c == 92 && i + 1 < l) {
            nc = s[i + 1];
            if (nc == 117) {
                vars_get_wrapped((u64)"USER", 4);
                if (sh:vg_found == 1) { sb_putn(out, sh:vg_ptr, sh:vg_len); }
            } else if (nc == 104) {
                repl_hostname_sb(out);
            } else if (nc == 119) {
                tmp = sb_new();
                repl_cwd_sb(tmp);
                sb_putn(out, sb_ptr(tmp), sb_len(tmp));
            } else if (nc == 87) {
                tmp = sb_new();
                repl_cwd_sb(tmp);
                if (sb_len(tmp) == 0) {
                    sb_putc(out, 126);
                } else {
                    u64 tl = sb_len(tmp);
                    u64 last = 0;
                    u64 seen = 0;
                    u64 j = 0;
                    while (tl > 1 && sb_byte(tmp, tl - 1) == 47) { tl = tl - 1; }
                    while (j < tl) {
                        if (sb_byte(tmp, j) == 47) { last = j + 1; seen = 1; }
                        j = j + 1;
                    }
                    if (seen == 1 && last < tl) {
                        sb_putn(out, sb_ptr(tmp) + last, tl - last);
                    } else if (tl == 1 && sb_byte(tmp, 0) == 47) {
                        sb_putc(out, 126);
                    } else {
                        sb_putn(out, sb_ptr(tmp), tl);
                    }
                }
            } else if (nc == 36) {
                sb_putc(out, 36);
            } else if (nc == 33) {
                repl_num_sb(out, sh:v_lastbg);
            } else if (nc == 63) {
                repl_num_sb(out, sh:v_status);
            } else if (nc == 115) {
                sb_puts(out, (u8*)"sfsh");
            } else if (nc == 118) {
                sb_puts(out, (u8*)"0.1");
            } else {
                sb_putc(out, 92);
                sb_putc(out, nc);
            }
            i = i + 2;
        } else if (c == 36 && i + 1 < l && s[i + 1] == 63) {
            repl_num_sb(out, sh:v_status);
            i = i + 2;
        } else {
            sb_putc(out, c);
            i = i + 1;
        }
    }
}

fn repl_prompt_sb(u64 out, u64 cont) {
    u64 lvl = repl_color_level();
    u64 homep = 0;
    u64 homel = 0;
    u64 ps1p = 0;
    u64 ps1l = 0;
    u64 have_ps1 = 0;
    vars_get_wrapped((u64)"PS1", 3);
    if (sh:vg_found == 1 && sh:vg_len > 0) {
        have_ps1 = 1;
        ps1p = dup_bytes(sh:vg_ptr, sh:vg_len);
        ps1l = sh:vg_len;
    }
    if (cont == 1) {
        repl_color(out, lvl, 4);
        sb_puts(out, (u8*)">> ");
        repl_color(out, lvl, 0);
        return;
    }
    if (have_ps1 == 1) {
        repl_expand_ps(out, ps1p, ps1l);
        return;
    }
    vars_get_wrapped((u64)"HOME", 4);
    if (sh:vg_found == 1) {
        homep = dup_bytes(sh:vg_ptr, sh:vg_len);
        homel = sh:vg_len;
    }
    if (1) {
        u64 uid = sys_getuid();
        u64 userp = 0;
        u64 userl = 0;
        u64 dflt_user = 0;
        u64 dirsb = sb_new();
        u64 cwd = sb_new();
        u64 hosts = sb_new();
        u64 lemp = 0;
        u64 leml = 0;
        u64 have_lem = 0;
        u64 colkind = 1;
        repl_cwd_sb(cwd);
        if (uid == 0) {
            userp = (u64)"root";
            userl = 4;
        } else {
            vars_get_wrapped((u64)"USER", 4);
            if (sh:vg_found == 1) {
                userp = dup_bytes(sh:vg_ptr, sh:vg_len);
                userl = sh:vg_len;
            } else {
                userp = (u64)"user";
                userl = 4;
                dflt_user = 1;
            }
        }
        vars_get_wrapped((u64)"LEM_ENV", 7);
        if (sh:vg_found == 1 && sh:vg_len > 0) {
            have_lem = 1;
            lemp = dup_bytes(sh:vg_ptr, sh:vg_len);
            leml = sh:vg_len;
        }
        if (have_lem == 1) {
            sb_putn(hosts, lemp, leml);
        } else {
            repl_hostname_sb(hosts);
        }
        if (homel > 0 && sb_len(cwd) == homel && memcmp((u8*)sb_ptr(cwd), (u8*)homep, homel) == 0) {
            sb_putc(dirsb, 126);
        } else if (homel > 0 && sb_len(cwd) > homel && memcmp((u8*)sb_ptr(cwd), (u8*)homep, homel) == 0) {
            sb_putc(dirsb, 126);
            sb_putn(dirsb, sb_ptr(cwd) + homel, sb_len(cwd) - homel);
        } else if (sb_len(cwd) > 0) {
            sb_putn(dirsb, sb_ptr(cwd), sb_len(cwd));
        } else {
            sb_putc(dirsb, 126);
        }
        if (sh:v_status != 0) { colkind = 2; }
        repl_color(out, lvl, 3);
        sb_putc(out, 123);
        repl_color(out, lvl, 0);
        sb_putn(out, userp, userl);
        sb_putc(out, 64);
        sb_putn(out, sb_ptr(hosts), sb_len(hosts));
        sb_puts(out, (u8*)"; ");
        sb_putn(out, sb_ptr(dirsb), sb_len(dirsb));
        repl_color(out, lvl, 3);
        sb_putc(out, 125);
        repl_color(out, lvl, 0);
        repl_color(out, lvl, colkind);
        if (uid == 0) { sb_putc(out, 35); } else { sb_putc(out, 36); }
        repl_color(out, lvl, 0);
        sb_putc(out, 32);
        if (dflt_user == 1) { userl = userl; }
    }
}

fn repl_raw_on() -> u64 {
    u8 buf[64];
    u8* p = buf*adr;
    u64 i = 0;
    u64 r = 0;
    if (sh:repl_saved_ok == 1) { return(1); }
    r = sys_ioctl(0, 21505, buf*adr);
    if (syscall_error(r) == 1) { return(0); }
    while (i < 64) {
        sh:repl_saved[i] = p[i];
        i = i + 1;
    }
    p[0] = (u8)(p[0] & 205);
    p[1] = (u8)(p[1] & 238);
    p[4] = (u8)(p[4] & 254);
    p[9] = (u8)(p[9] & 253);
    p[8] = (u8)(p[8] | 48);
    p[12] = (u8)(p[12] & 244);
    p[13] = (u8)(p[13] & 127);
    p[22] = 0;
    p[23] = 1;
    r = sys_ioctl(0, 21506, buf*adr);
    if (syscall_error(r) == 1) { return(0); }
    sh:repl_saved_ok = 1;
    return(1);
}

fn repl_raw_off() {
    u8 buf[64];
    u8* p = buf*adr;
    u64 i = 0;
    if (sh:repl_saved_ok == 0) { return; }
    while (i < 64) {
        p[i] = sh:repl_saved[i];
        i = i + 1;
    }
    sys_ioctl(0, 21506, buf*adr);
    sh:repl_saved_ok = 0;
}

fn repl_hist_load(u64 hist) {
    u64 homep = 0;
    u64 homel = 0;
    u64 path = sb_new();
    u64 content = 0;
    u64 i = 0;
    u64 start = 0;
    u64 ln = 0;
    u8* s = null;
    vars_get_wrapped((u64)"HOME", 4);
    if (sh:vg_found == 0 || sh:vg_len == 0) { return; }
    homep = dup_bytes(sh:vg_ptr, sh:vg_len);
    homel = sh:vg_len;
    sb_putn(path, homep, homel);
    sb_puts(path, (u8*)"/.sf_history");
    sh:repl_histp = dup_bytes(sb_ptr(path), sb_len(path));
    sh:repl_histl = sb_len(path);
    content = read_file_sb(sb_ptr(path), sb_len(path));
    if (content == 0) { return; }
    s = (u8*)sb_ptr(content);
    ln = sb_len(content);
    start = 0;
    i = 0;
    while (i <= ln) {
        if (i == ln || s[i] == 10) {
            u64 el = i - start;
            if (el > 0 && s[start + el - 1] == 13) { el = el - 1; }
            if (el > 0) {
                ub_push(hist, dup_bytes((u64)(s + start), el));
                ub_push(hist, el);
            }
            start = i + 1;
        }
        i = i + 1;
    }
}

fn repl_hist_add(u64 hist, u64 p, u64 l) {
    u64 n = ub_len(hist) / 2;
    if (l == 0) { return; }
    if (n > 0) {
        if (ub_at(hist, (n - 1) * 2 + 1) == l && (l == 0 || memcmp((u8*)ub_at(hist, (n - 1) * 2), (u8*)p, l) == 0)) { return; }
    }
    ub_push(hist, dup_bytes(p, l));
    ub_push(hist, l);
}

fn repl_hist_save(u64 hist) {
    u64 fd = 0;
    u64 i = 0;
    u64 sb = sb_new();
    if (sh:repl_histp == 0) { return; }
    while (i < ub_len(hist) / 2) {
        sb_putn(sb, ub_at(hist, i * 2), ub_at(hist, i * 2 + 1));
        sb_putc(sb, 10);
        i = i + 1;
    }
    fd = sys_open((u8*)sh:repl_histp, O_WRONLY | O_CREAT | O_TRUNC, 420);
    if (syscall_error(fd) == 1) { return; }
    write_all(fd, sb_ptr(sb), sb_len(sb));
    sys_close(fd);
}

fn repl_hist_expand(u64 out, u64 p, u64 l, u64 lastp, u64 lastl) {
    u64 i = 0;
    u64 ws = 0;
    u64 we = 0;
    u8* s = (u8*)p;
    u8* ls = (u8*)lastp;
    if (l >= 2 && s[0] == 33 && s[1] == 33) {
        sb_putn(out, lastp, lastl);
        sb_putn(out, p + 2, l - 2);
        return;
    }
    if (l >= 2 && s[0] == 33 && s[1] == 36) {
        we = lastl;
        while (we > 0 && (ls[we - 1] == 32 || ls[we - 1] == 9)) { we = we - 1; }
        ws = we;
        while (ws > 0 && ls[ws - 1] != 32 && ls[ws - 1] != 9 && ls[ws - 1] != 10) { ws = ws - 1; }
        if (we > ws) {
            sb_putn(out, lastp + ws, we - ws);
            sb_putn(out, p + 2, l - 2);
            return;
        }
    }
    if (l >= 3 && s[0] == 33 && s[1] == 45 && s[2] == 49) {
        sb_putn(out, lastp, lastl);
        sb_putn(out, p + 3, l - 3);
        return;
    }
    i = i;
    sb_putn(out, p, l);
}

fn repl_ends_cont(u64 p, u64 l) -> u64 {
    u64 n = 0;
    u8* s = (u8*)p;
    while (n < l && s[l - 1 - n] == 92) { n = n + 1; }
    if ((n & 1) == 1) { return(1); }
    return(0);
}

fn repl_del_range(u64 line, u64 a, u64 b) {
    u64 tmp = sb_new();
    sb_putn(tmp, sb_ptr(line), a);
    if (b < sb_len(line)) { sb_putn(tmp, sb_ptr(line) + b, sb_len(line) - b); }
    sb_set_from(line, sb_ptr(tmp), sb_len(tmp));
}

fn repl_ins_at(u64 line, u64 pos, u64 ptr, u64 len) {
    u64 tmp = sb_new();
    sb_putn(tmp, sb_ptr(line), pos);
    sb_putn(tmp, ptr, len);
    if (pos < sb_len(line)) { sb_putn(tmp, sb_ptr(line) + pos, sb_len(line) - pos); }
    sb_set_from(line, sb_ptr(tmp), sb_len(tmp));
}

fn repl_left_pos(u64 line, u64 pos) -> u64 {
    u8* s = (u8*)sb_ptr(line);
    if (pos == 0) { return(0); }
    pos = pos - 1;
    while (pos > 0 && (s[pos] & 192) == 128) { pos = pos - 1; }
    return(pos);
}

fn repl_right_pos(u64 line, u64 pos) -> u64 {
    u8* s = (u8*)sb_ptr(line);
    u64 l = sb_len(line);
    if (pos >= l) { return(l); }
    pos = pos + 1;
    while (pos < l && (s[pos] & 192) == 128) { pos = pos + 1; }
    return(pos);
}

fn repl_redraw(u64 prompt, u64 line, u64 pos) {
    u64 rem = 0;
    u64 escsb = sb_new();
    write_all(2, (u64)"\r", 1);
    write_all(2, sb_ptr(prompt), sb_len(prompt));
    write_all(2, sb_ptr(line), sb_len(line));
    write_all(2, (u64)"\033[K", 3);
    rem = sb_len(line) - pos;
    if (rem > 0) {
        sb_puts(escsb, (u8*)"\033[");
        repl_num_sb(escsb, rem);
        sb_putc(escsb, 68);
        write_all(2, sb_ptr(escsb), sb_len(escsb));
    }
}

fn repl_complete(u64 line, u64 pos, u64 prompt) -> u64 {
    u64 start = pos;
    u64 i = 0;
    u8* s = (u8*)sb_ptr(line);
    u64 wordp = 0;
    u64 wordl = 0;
    u64 exp = sb_new();
    u64 homep = 0;
    u64 homel = 0;
    u64 slash = 0;
    u64 have_slash = 0;
    u64 dirp = 0;
    u64 dirl = 0;
    u64 prefixp = 0;
    u64 prefixl = 0;
    u64 typed_dirl = 0;
    u8 c = 0;
    u64 j = 0;
    u8 buf[8192];
    u8* bp = buf*adr;
    i64 nr = 0;
    u64 dirzp = sb_new();
    u64 fd = 0;
    u64 matches = ub_new();
    u64 nmatch = 0;
    u64 common = sb_new();
    u64 first = 1;
    u64 off = 0;
    u64 total = 0;
    u64 reclen = 0;
    u64 dtype = 0;
    u64 nlen = 0;
    u64 isdir = 0;
    u64 nc0 = 0;
    u64 m_ok = 0;
    u64 k = 0;
    u64 cand = sb_new();
    u64 stf = 0;
    u64 ml = 0;
    u64 cl = 0;
    u64 lim = 0;
    u64 repl = sb_new();
    u64 newpos = 0;
    u64 si = 0;
    u64 sj = 0;
    u64 na_p = 0;
    u64 na_l = 0;
    u64 nb_p = 0;
    u64 nb_l = 0;
    u64 cmn = 0;
    u64 ck = 0;
    u64 cmpgt = 0;
    u64 tmp_p = 0;
    u64 tmp_l = 0;
    u64 tmp_d = 0;
    while (start > 0) {
        c = s[start - 1];
        if (c == 32 || c == 9 || c == 59 || c == 124 || c == 38 || c == 40 || c == 41 || c == 60 || c == 62) { break; }
        start = start - 1;
    }
    wordp = sb_ptr(line) + start;
    wordl = pos - start;
    if (wordl > 0 && byte_at(wordp, 0) == 126 && (wordl == 1 || byte_at(wordp, 1) == 47)) {
        vars_get_wrapped((u64)"HOME", 4);
        if (sh:vg_found == 1) {
            homep = dup_bytes(sh:vg_ptr, sh:vg_len);
            homel = sh:vg_len;
        }
        sb_putn(exp, homep, homel);
        if (wordl > 1) { sb_putn(exp, wordp + 1, wordl - 1); }
    } else {
        sb_putn(exp, wordp, wordl);
    }
    i = 0;
    while (i < sb_len(exp)) {
        if (sb_byte(exp, i) == 47) {
            slash = i;
            have_slash = 1;
        }
        i = i + 1;
    }
    typed_dirl = 0;
    j = 0;
    while (j < wordl) {
        if (byte_at(wordp, j) == 47) { typed_dirl = j + 1; }
        j = j + 1;
    }
    if (have_slash == 1) {
        dirp = sb_ptr(exp);
        dirl = slash;
        if (dirl == 0) { dirl = 1; }
        prefixp = sb_ptr(exp) + slash + 1;
        prefixl = sb_len(exp) - slash - 1;
    } else {
        dirp = (u64)".";
        dirl = 1;
        prefixp = sb_ptr(exp);
        prefixl = sb_len(exp);
    }
    sb_putn(dirzp, dirp, dirl);
    sb_putc(dirzp, 0);
    fd = sys_open((u8*)sb_ptr(dirzp), O_RDONLY, 0);
    if (syscall_error(fd) == 1) { return(pos); }
    while (1) {
        nr = sys_getdents64(fd, buf*adr, 8192);
        if (nr <= 0) { break; }
        total = (u64)nr;
        off = 0;
        while (off < total) {
            reclen = (u64)bp[off + 16] | (((u64)bp[off + 17]) << 8);
            dtype = (u64)bp[off + 18];
            nlen = 0;
            isdir = 0;
            if (reclen == 0) { break; }
            while (off + 19 + nlen < off + reclen && bp[off + 19 + nlen] != 0) { nlen = nlen + 1; }
            if (nlen > 0) {
                nc0 = (u64)bp[off + 19];
                m_ok = 1;
                k = 0;
                if (nlen == 1 && nc0 == 46) { m_ok = 0; }
                if (nlen == 2 && nc0 == 46 && bp[off + 20] == 46) { m_ok = 0; }
                if (nc0 == 46 && prefixl == 0) { m_ok = 0; }
                if (nc0 == 46 && prefixl > 0 && sb_byte(exp, sb_len(exp) - prefixl) != 46) { m_ok = 0; }
                if (prefixl > nlen) { m_ok = 0; }
                while (k < prefixl && k < nlen) {
                    if (bp[off + 19 + k] != byte_at(prefixp, k)) { m_ok = 0; break; }
                    k = k + 1;
                }
                if (m_ok == 1) {
                    if (dtype == 4) {
                        isdir = 1;
                    } else if (dtype == 0) {
                        store_u64_at((u8*)cand, 1, 0);
                        sb_putn(cand, dirp, dirl);
                        if (byte_at(dirp, dirl - 1) != 47) { sb_putc(cand, 47); }
                        sb_putn(cand, (u64)(bp + off + 19), nlen);
                        stf = stat_buf(sb_ptr(cand), sb_len(cand), 1);
                        if (sh:st_found == 1 && ((stat_mode(stf) & 61440) == 16384)) { isdir = 1; }
                    }
                    ub_push(matches, dup_bytes((u64)(bp + off + 19), nlen));
                    ub_push(matches, nlen);
                    ub_push(matches, isdir);
                    nmatch = nmatch + 1;
                }
            }
            off = off + reclen;
        }
    }
    sys_close(fd);
    if (nmatch == 0) { return(pos); }
    si = 0;
    while (si < nmatch) {
        sj = 0;
        while (sj + 1 < nmatch - si) {
            na_p = ub_at(matches, sj * 3);
            na_l = ub_at(matches, sj * 3 + 1);
            nb_p = ub_at(matches, (sj + 1) * 3);
            nb_l = ub_at(matches, (sj + 1) * 3 + 1);
            cmn = na_l;
            if (nb_l < cmn) { cmn = nb_l; }
            ck = 0;
            cmpgt = 0;
            while (ck < cmn) {
                if (byte_at(na_p, ck) > byte_at(nb_p, ck)) {
                    cmpgt = 1;
                    break;
                }
                if (byte_at(na_p, ck) < byte_at(nb_p, ck)) { break; }
                ck = ck + 1;
            }
            if (ck == cmn && na_l > nb_l) { cmpgt = 1; }
            if (cmpgt == 1) {
                tmp_p = ub_at(matches, sj * 3);
                tmp_l = ub_at(matches, sj * 3 + 1);
                tmp_d = ub_at(matches, sj * 3 + 2);
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), sj * 3, ub_at(matches, (sj + 1) * 3));
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), sj * 3 + 1, ub_at(matches, (sj + 1) * 3 + 1));
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), sj * 3 + 2, ub_at(matches, (sj + 1) * 3 + 2));
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), (sj + 1) * 3, tmp_p);
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), (sj + 1) * 3 + 1, tmp_l);
                store_u64_at((u8*)load_u64_at((u8*)matches, 0), (sj + 1) * 3 + 2, tmp_d);
            }
            sj = sj + 1;
        }
        si = si + 1;
    }
    i = 0;
    while (i < nmatch) {
        ml = ub_at(matches, i * 3 + 1);
        if (first == 1) {
            sb_putn(common, ub_at(matches, i * 3), ml);
            first = 0;
        } else {
            cl = sb_len(common);
            lim = cl;
            if (ml < lim) { lim = ml; }
            while (lim > 0) {
                k = 0;
                while (k < lim) {
                    if (sb_byte(common, k) != byte_at(ub_at(matches, i * 3), k)) { break; }
                    k = k + 1;
                }
                if (k == lim) { break; }
                lim = k;
            }
            store_u64_at((u8*)common, 1, lim);
        }
        i = i + 1;
    }
    if (nmatch == 1) {
        store_u64_at((u8*)repl, 1, 0);
        if (typed_dirl > 0) { sb_putn(repl, wordp, typed_dirl); }
        sb_putn(repl, ub_at(matches, 0), ub_at(matches, 1));
        if (ub_at(matches, 2) == 1) { sb_putc(repl, 47); } else { sb_putc(repl, 32); }
        repl_ins_at(line, start, sb_ptr(repl), sb_len(repl));
        repl_del_range(line, start + sb_len(repl), start + sb_len(repl) + wordl);
        newpos = start + sb_len(repl);
        return(newpos);
    }
    if (sb_len(common) > prefixl) {
        store_u64_at((u8*)repl, 1, 0);
        if (typed_dirl > 0) { sb_putn(repl, wordp, typed_dirl); }
        sb_putn(repl, sb_ptr(common), sb_len(common));
        repl_ins_at(line, start, sb_ptr(repl), sb_len(repl));
        repl_del_range(line, start + sb_len(repl), start + sb_len(repl) + wordl);
        newpos = start + sb_len(repl);
        return(newpos);
    }
    write_all(2, (u64)"\r\n", 2);
    i = 0;
    while (i < nmatch) {
        write_all(2, ub_at(matches, i * 3), ub_at(matches, i * 3 + 1));
        if (ub_at(matches, i * 3 + 2) == 1) { write_all(2, (u64)"/", 1); }
        write_all(2, (u64)"  ", 2);
        i = i + 1;
    }
    write_all(2, (u64)"\r\n", 2);
    return(pos);
}

fn repl_hd_scan(u64 p, u64 l, u64 out) {
    u8* s = (u8*)p;
    u64 i = 0;
    u64 quote = 0;
    while (i < l) {
        u8 c = s[i];
        if (quote == 39) {
            if (c == 39) { quote = 0; }
            i = i + 1;
            continue;
        }
        if (quote == 34) {
            if (c == 92 && i + 1 < l) { i = i + 2; continue; }
            if (c == 34) { quote = 0; }
            i = i + 1;
            continue;
        }
        if (c == 39 || c == 34) {
            quote = (u64)c;
            i = i + 1;
            continue;
        }
        if (c == 92) {
            i = i + 2;
            continue;
        }
        if (c == 60 && i + 1 < l && s[i + 1] == 60) {
            u64 strip = 0;
            u64 j = 0;
            u64 delim = sb_new();
            if (i + 2 < l && s[i + 2] == 60) {
                i = i + 3;
                continue;
            }
            j = i + 2;
            if (j < l && s[j] == 45) {
                strip = 1;
                j = j + 1;
            }
            while (j < l && (s[j] == 32 || s[j] == 9)) { j = j + 1; }
            while (j < l) {
                u8 cj = s[j];
                if (cj == 39 || cj == 34) {
                    u64 qc = (u64)cj;
                    j = j + 1;
                    while (j < l && (u64)s[j] != qc) {
                        if (s[j] == 92 && j + 1 < l) {
                            sb_putc(delim, s[j + 1]);
                            j = j + 2;
                        } else {
                            sb_putc(delim, s[j]);
                            j = j + 1;
                        }
                    }
                    if (j < l) { j = j + 1; }
                    continue;
                }
                if (cj == 32 || cj == 9 || cj == 59 || cj == 124 || cj == 38 || cj == 40 || cj == 41 || cj == 60 || cj == 62 || cj == 92) { break; }
                sb_putc(delim, cj);
                j = j + 1;
            }
            if (sb_len(delim) > 0) {
                ub_push(out, dup_bytes(sb_ptr(delim), sb_len(delim)));
                ub_push(out, sb_len(delim));
                ub_push(out, strip);
            }
            i = j;
            continue;
        }
        i = i + 1;
    }
}

// returns 1 accepted, 0 eof, 2 interrupted. out gets line without newline.
fn repl_read_line(u64 prompt, u64 hist, u64 out) -> u64 {
    u64 line = sb_new();
    u64 stash = sb_new();
    u64 pos = 0;
    u64 hidx = ub_len(hist) / 2;
    u64 hn = ub_len(hist) / 2;
    u8 one[2];
    i64 rr = 0;
    u64 c = 0;
    u64 act = 0;
    u64 b2 = 0;
    u64 b3 = 0;
    u64 np = 0;
    u64 a = 0;
    u64 b = 0;
    u8* ls = null;
    write_all(2, sb_ptr(prompt), sb_len(prompt));
    while (1) {
        rr = sys_read(0, one*adr, 1);
        if (rr <= 0) {
            write_all(2, (u64)"\r\n", 2);
            if (sb_len(line) == 0) { return(0); }
            sb_set_from(out, sb_ptr(line), sb_len(line));
            return(1);
        }
        c = (u64)one[0];
        if (sh:repl_skip_lf == 1) {
            sh:repl_skip_lf = 0;
            if (c == 10) { continue; }
        }
        act = 0;
        if (c == 10 || c == 13) {
            if (c == 13) { sh:repl_skip_lf = 1; }
            write_all(2, (u64)"\r\n", 2);
            sb_set_from(out, sb_ptr(line), sb_len(line));
            return(1);
        }
        if (c == 3) {
            write_all(2, (u64)"^C\r\n", 4);
            return(2);
        }
        if (c == 4) {
            if (sb_len(line) == 0) {
                write_all(2, (u64)"\r\n", 2);
                return(0);
            }
            if (pos < sb_len(line)) {
                np = repl_right_pos(line, pos);
                repl_del_range(line, pos, np);
                repl_redraw(prompt, line, pos);
            }
            continue;
        }
        if (c == 1) { act = 5; }
        else if (c == 5) { act = 6; }
        else if (c == 2) { act = 3; }
        else if (c == 6) { act = 4; }
        else if (c == 16) { act = 1; }
        else if (c == 14) { act = 2; }
        else if (c == 11) {
            store_u64_at((u8*)line, 1, pos);
            repl_redraw(prompt, line, pos);
            continue;
        }
        else if (c == 21) {
            store_u64_at((u8*)line, 1, 0);
            pos = 0;
            repl_redraw(prompt, line, pos);
            continue;
        }
        else if (c == 23) {
            ls = (u8*)sb_ptr(line);
            a = pos;
            while (a > 0 && (ls[a - 1] == 32 || ls[a - 1] == 9)) { a = a - 1; }
            while (a > 0 && ls[a - 1] != 32 && ls[a - 1] != 9) { a = a - 1; }
            repl_del_range(line, a, pos);
            pos = a;
            repl_redraw(prompt, line, pos);
            continue;
        }
        else if (c == 12) {
            write_all(2, (u64)"\033[H\033[2J", 7);
            repl_redraw(prompt, line, pos);
            continue;
        }
        else if (c == 127 || c == 8) {
            if (pos > 0) {
                np = repl_left_pos(line, pos);
                repl_del_range(line, np, pos);
                pos = np;
                repl_redraw(prompt, line, pos);
            }
            continue;
        }
        else if (c == 9) {
            pos = repl_complete(line, pos, prompt);
            repl_redraw(prompt, line, pos);
            continue;
        }
        else if (c == 27) {
            rr = sys_read(0, one*adr, 1);
            if (rr <= 0) { return(0); }
            b2 = (u64)one[0];
            if (b2 == 91) {
                rr = sys_read(0, one*adr, 1);
                if (rr <= 0) { return(0); }
                b3 = (u64)one[0];
                if (b3 == 65) { act = 1; }
                else if (b3 == 66) { act = 2; }
                else if (b3 == 67) { act = 4; }
                else if (b3 == 68) { act = 3; }
                else if (b3 == 72) { act = 5; }
                else if (b3 == 70) { act = 6; }
                else if (b3 >= 48 && b3 <= 57) {
                    rr = sys_read(0, one*adr, 1);
                    if (rr <= 0) { return(0); }
                    b2 = (u64)one[0];
                    if (b2 == 126) {
                        if (b3 == 51) { act = 7; }
                        else if (b3 == 49 || b3 == 55) { act = 5; }
                        else if (b3 == 52 || b3 == 56) { act = 6; }
                    } else {
                        while (b2 < 64 || b2 > 126) {
                            rr = sys_read(0, one*adr, 1);
                            if (rr <= 0) { return(0); }
                            b2 = (u64)one[0];
                        }
                        if (b2 == 67) { act = 8; }
                        if (b2 == 68) { act = 9; }
                    }
                }
            } else if (b2 == 79) {
                rr = sys_read(0, one*adr, 1);
                if (rr <= 0) { return(0); }
                b3 = (u64)one[0];
                if (b3 == 65) { act = 1; }
                else if (b3 == 66) { act = 2; }
                else if (b3 == 67) { act = 4; }
                else if (b3 == 68) { act = 3; }
                else if (b3 == 72) { act = 5; }
                else if (b3 == 70) { act = 6; }
            }
        }
        else if (c >= 32) {
            repl_ins_at(line, pos, (u64)(one*adr), 1);
            pos = pos + 1;
            repl_redraw(prompt, line, pos);
            continue;
        }
        else {
            continue;
        }
        if (act == 1) {
            if (hidx > 0) {
                if (hidx == hn) { sb_set_from(stash, sb_ptr(line), sb_len(line)); }
                hidx = hidx - 1;
                sb_set_from(line, ub_at(hist, hidx * 2), ub_at(hist, hidx * 2 + 1));
                pos = sb_len(line);
                repl_redraw(prompt, line, pos);
            }
            continue;
        }
        if (act == 2) {
            if (hidx < hn) {
                hidx = hidx + 1;
                if (hidx == hn) {
                    sb_set_from(line, sb_ptr(stash), sb_len(stash));
                } else {
                    sb_set_from(line, ub_at(hist, hidx * 2), ub_at(hist, hidx * 2 + 1));
                }
                pos = sb_len(line);
                repl_redraw(prompt, line, pos);
            }
            continue;
        }
        if (act == 3) {
            pos = repl_left_pos(line, pos);
            repl_redraw(prompt, line, pos);
            continue;
        }
        if (act == 4) {
            pos = repl_right_pos(line, pos);
            repl_redraw(prompt, line, pos);
            continue;
        }
        if (act == 5) {
            pos = 0;
            repl_redraw(prompt, line, pos);
            continue;
        }
        if (act == 6) {
            pos = sb_len(line);
            repl_redraw(prompt, line, pos);
            continue;
        }
        if (act == 7) {
            if (pos < sb_len(line)) {
                np = repl_right_pos(line, pos);
                repl_del_range(line, pos, np);
                repl_redraw(prompt, line, pos);
            }
            continue;
        }
        if (act == 8) {
            ls = (u8*)sb_ptr(line);
            a = pos;
            while (a < sb_len(line) && (ls[a] == 32 || ls[a] == 9)) { a = a + 1; }
            while (a < sb_len(line) && ls[a] != 32 && ls[a] != 9) { a = a + 1; }
            pos = a;
            repl_redraw(prompt, line, pos);
            continue;
        }
        if (act == 9) {
            ls = (u8*)sb_ptr(line);
            a = pos;
            while (a > 0 && (ls[a - 1] == 32 || ls[a - 1] == 9)) { a = a - 1; }
            while (a > 0 && ls[a - 1] != 32 && ls[a - 1] != 9) { a = a - 1; }
            pos = a;
            repl_redraw(prompt, line, pos);
            continue;
        }
        b = b;
    }
    return(0);
}


fn shell_main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 cmdp = 0;
    u64 cmdl = 0;
    u64 have_cmd = 0;
    u64 scriptp = 0;
    u64 scriptl = 0;
    u64 have_script = 0;
    u64 use_stdin = 0;
    u64 argv0p = 0;
    u64 argv0l = 0;
    u64 have_argv0 = 0;
    u64 positional = ub_new();
    u64 opts_end = 0;
    u64 login = 0;
    u64 i = 1;
    u64 code = 0;
    u64 rcfilep = 0;
    u64 rcfilel = 0;
    u64 have_rcfile = 0;
    if (argc > 0) {
        u8* a0 = get_arg(argv, 0);
        u64 a0l = strlen(a0);
        u64 base = a0l;
        u64 k = 0;
        u64 is_tool = 0;
        while (k < a0l) {
            if (a0[k] == 47) { base = k + 1; }
            k = k + 1;
        }
        if (str_eq_lit((u64)(a0 + base), a0l - base, "true") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "false") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "echo") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "pwd") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "test") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "[") == 1 || str_eq_lit((u64)(a0 + base), a0l - base, "whoami") == 1) {
            is_tool = 1;
        }
        if (is_tool == 1) {
            u64 args = ub_new();
            u64 j = 0;
            while (j < argc) {
                u8* aj = get_arg(argv, j);
                if (j == 0) {
                    ub_push(args, dup_bytes((u64)(a0 + base), a0l - base));
                    ub_push(args, a0l - base);
                } else {
                    ub_push(args, dup_bytes((u64)aj, strlen(aj)));
                    ub_push(args, strlen(aj));
                }
                j = j + 1;
            }
            if (str_eq_lit((u64)(a0 + base), a0l - base, "whoami") == 1) {
                return((u64)builtin_whoami());
            }
            return((u64)ex_valr(run_builtin(args)));
        }
        k = a0l;
        if (k > 0 && byte_at((u64)a0, 0) == 45) { login = 1; }
    }
    while (i < argc) {
        u8* arg = get_arg(argv, i);
        u64 alen = strlen(arg);
        if (opts_end == 1) {
            if (have_script == 0 && use_stdin == 0 && have_cmd == 0) {
                if (alen == 1 && byte_at((u64)arg, 0) == 45) {
                    use_stdin = 1;
                } else {
                    scriptp = dup_bytes((u64)arg, alen);
                    scriptl = alen;
                    have_script = 1;
                }
            } else {
                ub_push(positional, dup_bytes((u64)arg, alen));
                ub_push(positional, alen);
            }
            i = i + 1;
            continue;
        }
        if (str_eq_lit((u64)arg, alen, "--version") == 1) {
            cmdp = dup_bytes((u64)"echo GNU bash, version 5.2.37(1)-release (sfsh compatible)", 58);
            cmdl = 58;
            have_cmd = 1;
            break;
        }
        if (str_eq_lit((u64)arg, alen, "--help") == 1) {
            cmdp = dup_bytes((u64)"echo sfsh", 9);
            cmdl = 9;
            have_cmd = 1;
            break;
        }
        if (str_eq_lit((u64)arg, alen, "--") == 1) {
            opts_end = 1;
            i = i + 1;
            continue;
        }
        if (alen == 1 && byte_at((u64)arg, 0) == 45) {
            use_stdin = 1;
            i = i + 1;
            while (i < argc) {
                u8* ap2 = get_arg(argv, i);
                ub_push(positional, dup_bytes((u64)ap2, strlen(ap2)));
                ub_push(positional, strlen(ap2));
                i = i + 1;
            }
            break;
        }
        if (alen >= 2 && byte_at((u64)arg, 0) == 45 && byte_at((u64)arg, 1) == 45) {
            if (str_eq_lit((u64)arg, alen, "--norc") == 1) {
                i = i + 1;
                continue;
            }
            if (str_eq_lit((u64)arg, alen, "--login") == 1) {
                login = 1;
                i = i + 1;
                continue;
            }
            if (str_eq_lit((u64)arg, alen, "--rcfile") == 1 || str_eq_lit((u64)arg, alen, "--init-file") == 1) {
                i = i + 1;
                if (i < argc) {
                    u8* rv = get_arg(argv, i);
                    rcfilep = dup_bytes((u64)rv, strlen(rv));
                    rcfilel = strlen(rv);
                    have_rcfile = 1;
                }
                i = i + 1;
                continue;
            }
            i = i + 1;
            continue;
        }
        if (alen > 1 && byte_at((u64)arg, 0) == 45) {
            u64 j = 1;
            u64 consumed_next = 0;
            while (j < alen) {
                u8 c = byte_at((u64)arg, j);
                if (c == 99) {
                    i = i + 1;
                    if (i < argc) {
                        u8* cv = get_arg(argv, i);
                        cmdp = dup_bytes((u64)cv, strlen(cv));
                        cmdl = strlen(cv);
                    } else {
                        cmdp = dup_bytes((u64)"", 0);
                        cmdl = 0;
                    }
                    have_cmd = 1;
                    i = i + 1;
                    if (i < argc) {
                        u8* av0 = get_arg(argv, i);
                        argv0p = dup_bytes((u64)av0, strlen(av0));
                        argv0l = strlen(av0);
                        have_argv0 = 1;
                        i = i + 1;
                    }
                    while (i < argc) {
                        u8* ap3 = get_arg(argv, i);
                        ub_push(positional, dup_bytes((u64)ap3, strlen(ap3)));
                        ub_push(positional, strlen(ap3));
                        i = i + 1;
                    }
                    consumed_next = 1;
                    break;
                }
                if (c == 111) {
                    u64 onp = 0;
                    u64 onl = 0;
                    if (j + 1 < alen) {
                        onp = (u64)arg + j + 1;
                        onl = alen - j - 1;
                    } else {
                        i = i + 1;
                        if (i < argc) {
                            u8* nv = get_arg(argv, i);
                            onp = (u64)nv;
                            onl = strlen(nv);
                        }
                    }
                    if (onp != 0) {
                        if (str_eq_lit(onp, onl, "errexit") == 1 || str_eq_lit(onp, onl, "e") == 1) { vars_set_opt(101, 1); }
                        else if (str_eq_lit(onp, onl, "nounset") == 1 || str_eq_lit(onp, onl, "u") == 1) { vars_set_opt(117, 1); }
                        else if (str_eq_lit(onp, onl, "xtrace") == 1 || str_eq_lit(onp, onl, "x") == 1) { vars_set_opt(120, 1); }
                        else if (str_eq_lit(onp, onl, "noglob") == 1 || str_eq_lit(onp, onl, "f") == 1) { vars_set_opt(102, 1); }
                        else if (str_eq_lit(onp, onl, "pipefail") == 1 || str_eq_lit(onp, onl, "p") == 1) { vars_set_opt(112, 1); }
                        else if (str_eq_lit(onp, onl, "noexec") == 1 || str_eq_lit(onp, onl, "n") == 1) { vars_set_opt(110, 1); }
                        else if (str_eq_lit(onp, onl, "errtrace") == 1 || str_eq_lit(onp, onl, "E") == 1) { vars_set_opt(69, 1); }
                    }
                    break;
                }
                if (c == 115) { use_stdin = 1; }
                else if (c == 108) { login = 1; }
                else if (c == 101 || c == 117 || c == 120 || c == 102 || c == 112 || c == 69 || c == 110) {
                    vars_set_opt((u64)c, 1);
                }
                j = j + 1;
            }
            if (consumed_next == 1) { break; }
            i = i + 1;
            continue;
        }
        if (use_stdin == 1) {
            while (i < argc) {
                u8* ap4 = get_arg(argv, i);
                ub_push(positional, dup_bytes((u64)ap4, strlen(ap4)));
                ub_push(positional, strlen(ap4));
                i = i + 1;
            }
            break;
        }
        scriptp = dup_bytes((u64)arg, alen);
        scriptl = alen;
        have_script = 1;
        i = i + 1;
        while (i < argc) {
            u8* ap5 = get_arg(argv, i);
            ub_push(positional, dup_bytes((u64)ap5, strlen(ap5)));
            ub_push(positional, strlen(ap5));
            i = i + 1;
        }
        break;
    }
    if (login == 1) {
        vars_set_shopt((u64)"login_shell", 11, 1);
    }
    if (sh:opt_n == 1) {
        sh:v_noexec = 1;
        sh:v_noexec_stop = 1;
    }
    if (login == 1) {
        source_if_exists2((u64)"/etc/profile", 11);
        vars_get_wrapped((u64)"HOME", 4);
        if (sh:vg_found == 1 && sh:vg_len > 0) {
            u64 homep = dup_bytes(sh:vg_ptr, sh:vg_len);
            u64 homel = sh:vg_len;
            u64 names2 = ub_new();
            ub_push(names2, dup_bytes((u64)".bash_profile", 13));
            ub_push(names2, 13);
            ub_push(names2, dup_bytes((u64)".bash_login", 11));
            ub_push(names2, 11);
            ub_push(names2, dup_bytes((u64)".profile", 8));
            ub_push(names2, 8);
            if (1) {
                u64 ni9 = 0;
                while (ni9 < ub_len(names2) / 2) {
                    u64 path9 = sb_new();
                    sb_putn(path9, homep, homel);
                    sb_putc(path9, 47);
                    sb_putn(path9, ub_at(names2, ni9 * 2), ub_at(names2, ni9 * 2 + 1));
                    if (source_if_exists2(sb_ptr(path9), sb_len(path9)) == 1) { break; }
                    ni9 = ni9 + 1;
                }
            }
        }
    }
    if (have_cmd == 1 || have_script == 1 || use_stdin == 1 || is_interactive() == 0) {
        vars_get_wrapped((u64)"BASH_ENV", 8);
        if (sh:vg_found == 1 && sh:vg_len > 0) {
            u64 content = read_file_sb(sh:vg_ptr, sh:vg_len);
            if (content != 0) {
                execute_script_text(sb_ptr(content), sb_len(content));
            }
        }
    }
    if (have_cmd == 1) {
        if (have_argv0 == 1) { set_argv0(argv0p, argv0l); }
        vars_set_positional(positional);
        code = execute_script_text(cmdp, cmdl);
        return(code);
    }
    if (have_script == 1) {
        set_argv0(scriptp, scriptl);
        vars_set_positional(positional);
        if (scriptl == 1 && byte_at(scriptp, 0) == 45) {
            u64 input = read_all_stdin_sb();
            return(execute_script_text(sb_ptr(input), sb_len(input)));
        }
        if (1) {
            u64 content = read_file_sb(scriptp, scriptl);
            if (content == 0) {
                eprint("sfsh: ");
                eprint_n(scriptp, scriptl);
                eprint(": ");
                eprint_oserr2(sh:oe_errno);
                eprint("\n");
                return(126);
            }
            return(execute_script_text(sb_ptr(content), sb_len(content)));
        }
    }
    if (use_stdin == 1) {
        set_argv0(argv0p, argv0l);
        if (have_argv0 == 0) {
            u8* a0b = get_arg(argv, 0);
            set_argv0((u64)a0b, strlen(a0b));
        }
        vars_set_positional(positional);
        if (1) {
            u64 input2 = read_all_stdin_sb();
            return(execute_script_text(sb_ptr(input2), sb_len(input2)));
        }
    }
    if (is_interactive() == 0) {
        u8* a0c = get_arg(argv, 0);
        set_argv0((u64)a0c, strlen(a0c));
        vars_set_positional(positional);
        if (1) {
            u64 input3 = read_all_stdin_sb();
            return(execute_script_text(sb_ptr(input3), sb_len(input3)));
        }
    }
    vars_set_positional(positional);
    if (1) {
        u64 hist = ub_new();
        u64 accumulated = sb_new();
        u64 last_sb = sb_new();
        u64 cont = 0;
        u64 prompt = 0;
        u64 line = 0;
        u64 full = 0;
        u64 expanded = 0;
        u64 processed = 0;
        u64 hdlist = 0;
        u64 hdprompt = 0;
        u64 hdline = 0;
        u64 r = 0;
        u64 code2 = 0;
        u64 trimlen = 0;
        u64 trimoff = 0;
        u64 abort_hd = 0;
        u64 hdi = 0;
        u64 delim_p = 0;
        u64 delim_l = 0;
        u64 stripf = 0;
        u64 tstart = 0;
        u64 rcpath = sb_new();
        repl_hist_load(hist);
        jobctl_init();
        if (have_rcfile == 1) {
            source_if_exists2(rcfilep, rcfilel);
        }
        vars_get_wrapped((u64)"HOME", 4);
        if (sh:vg_found == 1 && sh:vg_len > 0) {
            sb_putn(rcpath, sh:vg_ptr, sh:vg_len);
            sb_puts(rcpath, (u8*)"/.sfsrc");
            source_if_exists2(sb_ptr(rcpath), sb_len(rcpath));
        }
        while (1) {
            jobs_poll_all();
            run_pending_traps();
            prompt = sb_new();
            line = sb_new();
            repl_prompt_sb(prompt, cont);
            repl_raw_on();
            r = repl_read_line(prompt, hist, line);
            if (r == 2) {
                cont = 0;
                store_u64_at((u8*)accumulated, 1, 0);
                continue;
            }
            if (r == 0) {
                repl_raw_off();
                jobctl_reclaim();
                write_all(2, (u64)"exit\n", 5);
                break;
            }
            while (sb_len(line) > 0) {
                u8 lb = sb_byte(line, sb_len(line) - 1);
                if (lb == 32 || lb == 9 || lb == 13) {
                    store_u64_at((u8*)line, 1, sb_len(line) - 1);
                } else { break; }
            }
            if (repl_ends_cont(sb_ptr(line), sb_len(line)) == 1) {
                store_u64_at((u8*)line, 1, sb_len(line) - 1);
                sb_putn(accumulated, sb_ptr(line), sb_len(line));
                sb_putc(accumulated, 32);
                cont = 1;
                continue;
            }
            if (cont == 1) {
                sb_putn(accumulated, sb_ptr(line), sb_len(line));
            } else {
                sb_set_from(accumulated, sb_ptr(line), sb_len(line));
            }
            cont = 0;
            trimlen = trim_range(sb_ptr(accumulated), sb_len(accumulated));
            trimoff = sh:pa_offset;
            if (trimlen == 0) {
                store_u64_at((u8*)accumulated, 1, 0);
                continue;
            }
            full = sb_new();
            sb_putn(full, sb_ptr(accumulated) + trimoff, trimlen);
            store_u64_at((u8*)accumulated, 1, 0);
            repl_hist_add(hist, sb_ptr(full), sb_len(full));
            repl_hist_save(hist);
            expanded = sb_new();
            repl_hist_expand(expanded, sb_ptr(full), sb_len(full), sb_ptr(last_sb), sb_len(last_sb));
            sb_set_from(last_sb, sb_ptr(expanded), sb_len(expanded));
            processed = sb_new();
            sb_putn(processed, sb_ptr(expanded), sb_len(expanded));
            hdlist = ub_new();
            repl_hd_scan(sb_ptr(expanded), sb_len(expanded), hdlist);
            abort_hd = 0;
            hdi = 0;
            while (hdi < ub_len(hdlist) / 3 && abort_hd == 0) {
                delim_p = ub_at(hdlist, hdi * 3);
                delim_l = ub_at(hdlist, hdi * 3 + 1);
                stripf = ub_at(hdlist, hdi * 3 + 2);
                sb_putc(processed, 10);
                while (1) {
                    hdprompt = sb_new();
                    sb_putn(hdprompt, delim_p, delim_l);
                    sb_puts(hdprompt, (u8*)"> ");
                    hdline = sb_new();
                    r = repl_read_line(hdprompt, hist, hdline);
                    if (r == 2) {
                        abort_hd = 1;
                        break;
                    }
                    if (r == 0) { break; }
                    tstart = 0;
                    if (stripf == 1) {
                        while (tstart < sb_len(hdline) && (sb_byte(hdline, tstart) == 32 || sb_byte(hdline, tstart) == 9)) { tstart = tstart + 1; }
                    }
                    if (sb_len(hdline) - tstart == delim_l && memcmp((u8*)(sb_ptr(hdline) + tstart), (u8*)delim_p, delim_l) == 0) {
                        sb_putn(processed, sb_ptr(hdline), sb_len(hdline));
                        sb_putc(processed, 10);
                        break;
                    }
                    sb_putn(processed, sb_ptr(hdline), sb_len(hdline));
                    sb_putc(processed, 10);
                }
                hdi = hdi + 1;
            }
            if (abort_hd == 1) { continue; }
            repl_raw_off();
            sh:v_noexec = 0;
            sh:v_noexec_stop = 0;
            code2 = execute_script_text(sb_ptr(processed), sb_len(processed));
            sh:v_status = code2;
        }
    }
    return(sh:v_status);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[65536];
    u64 input = 0;
    u64 code = 0;
    mem_init(1073741824);
    if (argc > 1 && (strcmp(get_arg(argv, 1), "expand") == 0 || strcmp(get_arg(argv, 1), "ast") == 0 || strcmp(get_arg(argv, 1), "tokens") == 0)) {
        input = sb_new();
        while (1) {
            i64 n = sys_read(0, buf*adr, 65536);
            if (n <= 0) { break; }
            sb_putn(input, buf*adr, (u64)n);
        }
        sh:in_ptr = sb_ptr(input);
        sh:in_len = sb_len(input);
        sh:in_pos = 0;
        if (strcmp(get_arg(argv, 1), "expand") == 0) {
            main_expand(argc, argv, envp, input);
            out_flush();
            return(0);
        }
        lex_all();
        if (strcmp(get_arg(argv, 1), "ast") == 0) {
            u64 root = parse_all();
            dump_cmd(root);
            print_char(10);
            if (sh:p_err == 1) {
                eprint("ERROR: ");
                eprint(sh:p_errptr);
                eprint("\n");
            }
            out_flush();
            return(0);
        }
        dump_tokens();
        out_flush();
        return(0);
    }
    vars_init(argc, argv, envp);
    code = shell_main(argc, argv, envp);
    run_exit_trap_once();
    out_flush();
    return(code);
}
