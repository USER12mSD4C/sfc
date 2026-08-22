#!/bin/bash
set -Eeuo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OVERLAY_DIR="/var/db/repos/sfc-overlay"
SFC_BIN="$PROJECT_ROOT/target/release"

echo "=== SFC Gentoo Installer ==="
echo "Project root: $PROJECT_ROOT"

if [[ ! -f "$PROJECT_ROOT/Cargo.toml" ]]; then
    echo "Error: Cargo.toml not found in $PROJECT_ROOT"
    exit 1
fi

echo "=== Step 1: Building project ==="
if [ "$EUID" -eq 0 ]; then
    if [ -n "$SUDO_USER" ]; then
        echo "Running as root, building as user: $SUDO_USER"
        su - "$SUDO_USER" -c "cd '$PROJECT_ROOT' && ./scripts/build.sh"
    else
        echo "Error: Please run with sudo (not as root directly)"
        exit 1
    fi
else
    ./scripts/build.sh
fi

echo "=== Step 2: Switching to root for installation ==="
echo "Warning: This will replace coreutils and bash with SFC."
echo "Make sure you have a recovery method (live USB)."
read -p "Continue? (y/N): " -n 1 -r
echo
if [[ ! $REPLY =~ ^[Yy]$ ]]; then
    exit 1
fi

if [ "$EUID" -ne 0 ]; then
    exec sudo "$0" "$@"
fi

echo "=== Step 3: Creating overlay (using system utils) ==="
mkdir -p "$OVERLAY_DIR"/{sys-apps/sfc,sys-apps/coreutils,app-shells/bash,metadata,profiles,sys-process/procps}
chown -R portage:portage "$OVERLAY_DIR"
chmod -R 755 "$OVERLAY_DIR"

echo "=== Step 4: Creating repo_name ==="
echo "sfc-overlay" > "$OVERLAY_DIR/profiles/repo_name"

echo "=== Step 5: Creating layout.conf ==="
cat > "$OVERLAY_DIR/metadata/layout.conf" <<'EOF'
masters = gentoo
thin-manifests = true
EOF

echo "=== Step 6: Creating sfc ebuild ==="
cat > "$OVERLAY_DIR/sys-apps/sfc/sfc-0.1.0.ebuild" <<EOF
EAPI=8

DESCRIPTION="SFC - Simple & Fast Coreutils in Rust"
HOMEPAGE="https://github.com/user12msd4c/sfc"
SRC_URI=""

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"

RDEPEND="!!sys-apps/coreutils !!app-shells/bash !!sys-process/procps"

S="\${WORKDIR}"

src_unpack() {
    cp -r "$PROJECT_ROOT" "\${WORKDIR}/sfc" || die "Failed to copy source"
}

src_compile() {
    true
}

src_install() {
    cd "\${WORKDIR}/sfc/target/release" || die "target/release not found"
    for bin in *; do
        if [[ -f "\$bin" && -x "\$bin" && ! "\$bin" =~ \.[a-z]+\$ ]]; then
            dobin "\$bin"
        fi
    done

    dosym ls /usr/bin/dir
    dosym ls /usr/bin/vdir
    dosym touch /usr/bin/mk
    dosym id /usr/bin/whoami
    dosym sfsh /usr/bin/sh
    dosym sfsh /usr/bin/bash
}
EOF

echo "=== Step 7: Creating coreutils stub ==="
cat > "$OVERLAY_DIR/sys-apps/coreutils/coreutils-9999.ebuild" <<'EOF'
EAPI=8

DESCRIPTION="Stub for sys-apps/coreutils provided by sfc"
HOMEPAGE=""
SRC_URI=""

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"

RDEPEND="sys-apps/sfc"

S="${WORKDIR}"

src_install() {
    :
}
EOF

echo "=== Step 8: Creating bash stub ==="
cat > "$OVERLAY_DIR/app-shells/bash/bash-9999.ebuild" <<'EOF'
EAPI=8

DESCRIPTION="Stub for app-shells/bash provided by sfc"
HOMEPAGE=""
SRC_URI=""

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"

RDEPEND="sys-apps/sfc"

S="${WORKDIR}"

src_install() {
    :
}
EOF

echo "=== Step 9: Creating procps stub ==="
cat > "$OVERLAY_DIR/sys-process/procps/procps-9999.ebuild" <<'EOF'
EAPI=8

DESCRIPTION="Stub for sys-process/procps provided by sfc"
HOMEPAGE=""
SRC_URI=""

LICENSE="MIT"
SLOT="0"
KEYWORDS="~amd64"

RDEPEND="sys-apps/sfc"

S="${WORKDIR}"

src_install() {
    :
}
EOF

echo "=== Step 10: Creating manifests ==="
cd "$OVERLAY_DIR"
ebuild sys-apps/sfc/sfc-0.1.0.ebuild manifest
ebuild sys-apps/coreutils/coreutils-9999.ebuild manifest
ebuild app-shells/bash/bash-9999.ebuild manifest
ebuild sys-process/procps/procps-9999.ebuild manifest

echo "=== Step 11: Configuring overlay ==="
mkdir -p /etc/portage/repos.conf
cat > /etc/portage/repos.conf/sfc-overlay.conf <<'EOF'
[sfc-overlay]
location = /var/db/repos/sfc-overlay
auto-sync = no
EOF

echo "=== Step 12: Masking real packages ==="
mkdir -p /etc/portage/package.mask
cat > /etc/portage/package.mask/sfc-blocks <<'EOF'
>=sys-apps/coreutils-0
>=app-shells/bash-0
>=sys-process/procps-0
EOF

echo "=== Step 13: Accepting keywords ==="
mkdir -p /etc/portage/package.accept_keywords
cat > /etc/portage/package.accept_keywords/sfc <<'EOF'
sys-apps/sfc ~amd64
sys-apps/coreutils ~amd64
app-shells/bash ~amd64
sys-process/procps ~amd64
EOF

echo "=== Step 14: Removing stale symlinks ==="
rm -f /bin/sh /usr/bin/sh /bin/bash /usr/bin/bash
rm -f /usr/bin/dir /usr/bin/vdir /usr/bin/mk /usr/bin/whoami

echo "=== Step 15: Installing sfc ==="
FEATURES="collision-protect protect-owned" emerge -av sys-apps/sfc || \
COLLISION_IGNORE="*" emerge -av sys-apps/sfc

echo "=== Step 16: Copying .sfshrc to root ==="
if [[ -f "$HOME/.sfshrc" ]]; then
    "$SFC_BIN/cp" "$HOME/.sfshrc" /root/.sfshrc 2>/dev/null || cp "$HOME/.sfshrc" /root/.sfshrc
fi

echo "=== Step 17: Verification (using sfc binaries) ==="
echo "Checking /bin/sh:"
"$SFC_BIN/ls" -l /bin/sh 2>/dev/null || ls -l /bin/sh
echo "Checking /usr/bin/bash:"
"$SFC_BIN/ls" -l /usr/bin/bash 2>/dev/null || ls -l /usr/bin/bash
echo "Checking which ls:"
"$SFC_BIN/which" ls 2>/dev/null || which ls
echo "Checking symlinks:"
"$SFC_BIN/ls" -l /usr/bin/dir /usr/bin/vdir /usr/bin/mk /usr/bin/whoami 2>/dev/null || \
ls -l /usr/bin/dir /usr/bin/vdir /usr/bin/mk /usr/bin/whoami

echo "=== Installation complete ==="
echo "To uninstall: emerge -C sys-apps/sfc && rm /etc/portage/package.mask/sfc-blocks && emerge -av sys-apps/coreutils app-shells/bash sys-process/procps"
