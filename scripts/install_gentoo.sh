#!/bin/sh
set -Eeuo pipefail

case "$0" in
*/*) SCRIPT_DIR=$(cd "${0%/*}" && pwd) ;;
*) SCRIPT_DIR=$(pwd) ;;
esac

PROJECT_ROOT=$(cd "$SCRIPT_DIR/.." && pwd)
OVERLAY=/var/db/repos/sfc-overlay
RELEASE_DIR=/var/tmp/sfc-release

if [ "$(id -u)" != "0" ]; then
    "$PROJECT_ROOT/scripts/build.sh"
    exec sudo "$0" "$@"
fi

if [ -n "${SUDO_USER:-}" ]; then
    su - "$SUDO_USER" -c "cd '$PROJECT_ROOT' && ./scripts/build.sh"
fi

if [ ! -x "$PROJECT_ROOT/target/release/sfsh" ]; then
    echo "sfsh build failed"
    exit 1
fi

echo "This will replace ALL binaries from sfc, including clear, killall, pgrep, pkill, uptime."
printf "Continue? (y/N) "
read -r REPLY
case "$REPLY" in
y|Y) ;;
*) exit 0 ;;
esac

rm -rf "$RELEASE_DIR"
mkdir -p "$RELEASE_DIR"
cp -r "$PROJECT_ROOT/target/release/." "$RELEASE_DIR/"

rm -rf "$OVERLAY"
mkdir -p "$OVERLAY"/sys-apps/sfc
mkdir -p "$OVERLAY"/sys-apps/coreutils
mkdir -p "$OVERLAY"/app-shells/bash
mkdir -p "$OVERLAY"/metadata
mkdir -p "$OVERLAY"/profiles

python3 - <<'PY'
import os

overlay = "/var/db/repos/sfc-overlay"

def write(path, content):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(content)

def write_portage(base, name, content):
    if os.path.exists(base) and not os.path.isdir(base):
        with open(base, "a") as f:
            f.write(content)
    else:
        os.makedirs(base, exist_ok=True)
        with open(os.path.join(base, name), "w") as f:
            f.write(content)

write(
    os.path.join(overlay, "profiles", "repo_name"),
    "sfc-overlay\n"
)

write(
    os.path.join(overlay, "metadata", "layout.conf"),
    "masters = gentoo\nthin-manifests = true\n"
)

write(
    os.path.join(overlay, "sys-apps", "sfc", "sfc-0.1.0.ebuild"),
    '''EAPI=8
DESCRIPTION="SFC coreutils and sfsh"
HOMEPAGE="https://github.com/user12msd4c/sfc"
SRC_URI=""
LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"
QA_FLAGS_IGNORED=".*"
S="${WORKDIR}"

src_unpack() {
    cp -r /var/tmp/sfc-release "${WORKDIR}/release" || die
}

src_compile() {
    true
}

src_install() {
    cd "${WORKDIR}/release" || die
    for bin in *; do
        if [ -f "$bin" ] && [ -x "$bin" ] && [ ! -L "$bin" ]; then
            case "$bin" in
                *.d) continue ;;
            esac
            dobin "$bin"
        fi
    done
    dosym ls /usr/bin/dir
    dosym ls /usr/bin/vdir
    dosym touch /usr/bin/mk
    dosym id /usr/bin/whoami
    dosym sfsh /usr/bin/sh
    dosym sfsh /usr/bin/bash
    dosym sfsh /usr/bin/true
    dosym sfsh /usr/bin/false
    dosym sfsh /usr/bin/echo
    dosym sfsh /usr/bin/printf
    dosym sfsh /usr/bin/pwd
    dosym sfsh /usr/bin/test
    dosym sfsh "/usr/bin/["
}
'''
)

write(
    os.path.join(overlay, "sys-apps", "coreutils", "coreutils-9999.ebuild"),
    '''EAPI=8
DESCRIPTION="Stub for sys-apps/coreutils provided by sfc"
SRC_URI=""
LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"
IUSE="+acl +caps +gmp +hostname +kill +nls +openssl +selinux +split-usr +static +test +verify-sig +xattr"
RDEPEND=">=sys-apps/sfc-0.1.0"
S="${WORKDIR}"

src_install() {
    true
}
'''
)

write(
    os.path.join(overlay, "app-shells", "bash", "bash-9999.ebuild"),
    '''EAPI=8
DESCRIPTION="Stub for app-shells/bash provided by sfc"
SRC_URI=""
LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"
IUSE="+net +nls +readline +plugins +pgo +mem-scramble +verify-sig"
RDEPEND=">=sys-apps/sfc-0.1.0"
S="${WORKDIR}"

src_install() {
    true
}
'''
)

write_portage(
    "/etc/portage/repos.conf",
    "sfc-overlay.conf",
    "[sfc-overlay]\nlocation = /var/db/repos/sfc-overlay\nauto-sync = no\n"
)

write_portage(
    "/etc/portage/package.mask",
    "sfc-blocks",
    "# procps and psmisc are not masked: sfc does not provide ps, top, free, kill, w,\n"
    "# vmstat, fuser or pstree, so the Gentoo packages must stay available.\n"
    "sys-apps/coreutils::gentoo\n"
    "app-shells/bash::gentoo\n"
)

write_portage(
    "/etc/portage/package.accept_keywords",
    "sfc",
    "sys-apps/sfc::sfc-overlay ~amd64\nsys-apps/coreutils::sfc-overlay ~amd64\napp-shells/bash::sfc-overlay ~amd64\n"
)
PY

cd "$OVERLAY"
ebuild sys-apps/sfc/sfc-0.1.0.ebuild manifest
ebuild sys-apps/coreutils/coreutils-9999.ebuild manifest
ebuild app-shells/bash/bash-9999.ebuild manifest

COLLISION_IGNORE="/bin/* /usr/bin/*" emerge -av sys-apps/sfc sys-apps/coreutils app-shells/bash

rm -rf "$RELEASE_DIR"

echo "Installed. Checking:"
ls -l /usr/bin/sh /usr/bin/bash /usr/bin/clear /usr/bin/killall /usr/bin/pgrep /usr/bin/pkill /usr/bin/uptime
/usr/bin/sh -c 'echo sfsh sh ok'
/usr/bin/bash -c 'echo sfsh bash ok'
echo "To revert: remove /etc/portage/package.mask/sfc-blocks and emerge real packages again."
