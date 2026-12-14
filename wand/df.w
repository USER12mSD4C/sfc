sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

struct Statfs {
    u64 type;
    u64 bsize;
    u64 blocks;
    u64 bfree;
    u64 bavail;
    u64 files;
    u64 ffree;
    u64 fsid0;
    u64 fsid1;
    u64 namelen;
    u64 frsize;
    u64 flags;
    u64 spare0;
    u64 spare1;
    u64 spare2;
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* path = "/";
    if (argc > 1) { path = get_arg(argv, 1); }
    Statfs st;
    u64 r = sys_statfs(path, st*adr);
    if (syscall_error(r) == 1) { eprint("df: statfs failed\n"); return(1); }
    u64 bsz = st.bsize;
    if (st.frsize != 0) { bsz = st.frsize; }
    u64 total = st.blocks * bsz / 1024;
    u64 avail = st.bavail * bsz / 1024;
    u64 free = st.bfree * bsz / 1024;
    u64 used = 0;
    if (total > free) { used = total - free; }
    u64 pct = 0;
    if (total > 0) { pct = (used * 100) / (total - (free - avail)); }
    out_str("Filesystem 1K-blocks Used Available Use% Mounted\n");
    out_str(path); out_char(32);
    out_num(total); out_char(32);
    out_num(used); out_char(32);
    out_num(avail); out_char(32);
    out_num(pct); out_str("% "); out_str(path); out_char(10);
    out_flush();
    return(0);
}
