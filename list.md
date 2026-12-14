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

## Already covered elsewhere

- `mkswap`, `swapon`, `swapoff` - util-linux, not coreutils.
- `mount`, `umount`, `fdisk`, `grub-*` - util-linux / GPT fdisk / GRUB.
- `python3`, `gcc`, `git`, `curl` - external packages in the LiveCD.

## Why this list exists

comrun7 is a public distro: a fresh install must give a normal user a login
prompt and a way to become root. sfc is the main toolkit, so the missing
pieces should be implemented there (or deliberately delegated to another
project and documented).
