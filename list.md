# Programs comrun7 needed but sfc does not provide

This list collects everything the comrun7 base image wanted and sfc does not
ship yet. Items are grouped by how badly the distribution needs them.

Current sfc coverage: shell (`sfsh`), coreutils replacements (`ls`, `cp`,
`cat`, `grep` companions, `passwd`, ...). 243 programs are built in
`target/release`.

## Administration / login (high priority)

- `login` - MISSING in sfc. Authenticate a user against `/etc/passwd` +
  `/etc/shadow`, set up the session, then exec the shell. comrun7 currently
  uses util-linux login + Linux-PAM instead.
- `su` - MISSING in sfc. Switch to another user. comrun7 currently uses
  util-linux su + Linux-PAM instead.
- `sudo` - not sfc's job; provided by app-admin/sudo (installed in comrun7
  since December 2026, configured for `wheel`).
- `getty` / `agetty` - not sfc's job; provided by util-linux (installed).

## Console convenience (medium priority)

- `less` / `more` - not sfc's job; less is installed in comrun7.
- `vi` / `vim` - not sfc's job; vim is installed in comrun7.
- `man` - MISSING in comrun7; needs a pager and the man database.

## Compatibility bugs (found while building comrun7)

- `read` collapses empty fields when IFS is a non-whitespace character
  (`IFS='|' read a b c` on `x||y` gives `a=x b=y c=` instead of
  `a=x b= c=y`). POSIX and other shells preserve empty fields. This broke
  the installer's users.tsv parsing; the installer now parses with `cut`.
- `env`: FIXED in the 2026-12-14 evening staging build (verified in
  the comrun7 guest rootfs: `env TESTVAR=hello printenv TESTVAR` ->
  `hello`, and assignments reach pipeline children). Originally found
  2026-12-14: assignments were dropped and bare command names were
  not found (`printenv: No such file or directory`, rc=127), which
  broke comrun7's installer guard. comrun7's install test uses
  `export` (works everywhere); `env` is now reliable again.
- `dirname`: `--` end-of-options is treated as the operand.
  `dirname -- /root/x/y` prints `.` (dirname of `--`) instead of
  `/root/x`. This broke comrun7's installer `SCRIPT_DIR` detection
  (`$(dirname -- "$0")`), which then resolved helpers to
  `//comrun7-adduser.sh` and aborted installs on the LiveCD.
  Plain `dirname` works; `basename --`, `ls --`, and shell `cd --`
  are fine. comrun7's scripts now avoid `dirname --`.
- `awk`: FIXED in the 2026-12-14 evening staging build (verified in
  the comrun7 guest rootfs: C-style `for (i=1;i<=n;i++)` with
  `split()` runs, and `$4 = ($4 ? $4 ",alex" : "alex")` assigns
  correctly). Originally found 2026-12-14 while installing from the
  LiveCD: `for (i = 1; i <= n; i++) ...` died with
  `awk: syntax error: expected ')', found Op(";")`, and ternary
  assignment gave `invalid assignment target`. comrun7's adduser
  uses shell/cut for group membership (works either way) and keeps
  awk for uid/gid scanning and shadow updates.
- `chown`: no `-R`/`--recursive` (`unsupported option`), and the
  `UID:GID` form is rejected as `invalid user: 1000:1000` (plain
  numeric UID and plain `chgrp` numeric work). comrun7's installer
  therefore does recursive chown with sfc `find -exec chown/chgrp`
  (numeric) instead of python3; a direct `chown -R` invocation is
  still unsupported by sfc.

## Found while building comrun7 (2026-12-13, wand find)

- `sfsh` cannot parse GNU Autoconf `configure` scripts:
  `sfsh pkg-config-0.29.2/configure` dies with
  `syntax error: expected 'fi' but found Eof` (rc=2) before
  running anything. This blocks every autotools-based upac recipe
  on comrun7 (pkg-config, libpng, lcms2, expat, libxml2, ...):
  the recipe itself is fine, but its `build()` runs
  `./configure` under /bin/sh = sfsh. Minimal constructs pass
  (nested if, `case ... #(` comments, heredocs incl. inside if,
  functions), so something in the full autoconf script's
  construct mix trips the parser. Bisecting that is the fix.
  Meson/python-based recipes are unaffected.
  Confirmed in-guest 2026-12-15 (comrun7 probe22, LiveCD):
  `upac ogr:dev-libs/libffi` and `upac ogr:dev-libs/expat` both
  die in build() with the same `expected 'fi' but found Eof`
  (log: comrun7 livecd/probe-logs/livecd-probe22.log).
- `cp -p` unsupported: `cp: invalid option` (rc=1) on the staged
  cp (verified host-side against rootfs_for_comrun7/bin/cp).
  zlib's configure uses `cp -p ${SRCDIR}zconf.h.in zconf.h`;
  on the LiveCD this prints `cp: invalid option` mid-configure
  and cascades (zconf.h copy missing -> generated Makefile's
  LDSHARED ends up empty -> shared-lib link line executes as
  `O3 -fPIC ...`, `make: O3: No such file or directory`, ld:
  cannot find libz.sl.1.3.1). 2026-12-15, probe22 above. Plain
  cp works; -p (preserve) is common in configure scripts and
  install steps.
- `install` cannot install into a directory destination:
  `install -m 755 ninja /path/usr/bin/` (existing dir, trailing
  slash) fails `install: cannot create /path/usr/bin/` rc=1,
  where GNU install copies the basename into the directory.
  Reproduced host-side against the staged binary and in-guest
  2026-12-15 (comrun7 probe23: guest-built ninja died exactly
  here in upac_install). Workaround used in recipes: name the
  destination file explicitly (`.../usr/bin/ninja`).
- `sfsh` globbing: partially-quoted patterns are not expanded
  (`for d in '/tmp/x'/*` iterates once with the literal `/*`).
  POSIX shells expand the unquoted part. upac's generated build
  scripts now avoid quoted globs.


- `find`: `-mindepth` is ignored (the start directory itself is
  printed even with `-mindepth 1`; `-maxdepth` and `-type d` work).
  This broke upac's extract-dir detection on the LiveCD
  (`find DIR -maxdepth 1 -mindepth 1 -type d | head -1` returned
  DIR, so builds ran in the wrong directory and `./configure` was
  "not found"). upac now uses a glob loop instead; find should
  still honor -mindepth for POSIX compatibility.
- `find`: `-exec ... {} +` and `-exec ... {} \;` do not run the
  command; the utility prints the matching paths instead (verified
  in the rootfs build). This broke recursive chown in comrun7's
  installer; it uses a read loop with chown/chgrp instead. Fix
  `-exec` for POSIX compatibility.

## Observed during upac -b guest probe (2026-12-17)

- `rm -rf` on a staging tree left directories behind in the guest:
  `rm: cannot remove '.../usr/lib64': Directory not empty` (upac
  clears its staging dir with `rm -rf` before each install; the
  second install in the same session saw leftovers from the first).
  Files were removed but empty dirs remained. Worth checking
  whether wand `rm -rf` mishandles some entry type (symlink?).

## Already covered elsewhere

- `mkswap`, `swapon`, `swapoff` - util-linux, not coreutils.
- `mount`, `umount`, `fdisk`, `grub-*` - util-linux / GPT fdisk / GRUB.
- `python3`, `gcc`, `git`, `curl` - external packages in the LiveCD.

## Why this list exists

comrun7 is a public distro: a fresh install must give a normal user a login
prompt and a way to become root. sfc is the main toolkit, so the missing
pieces should be implemented there (or deliberately delegated to another
project and documented).
