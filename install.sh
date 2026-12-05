#!/bin/sh

set -eu

REPO="${MOONTASKS_REPO:-${MOONREVIEW_REPO:-antoineMoPa/moontasks}}"
INSTALL_DIR="${MOONTASKS_INSTALL_DIR:-${MOONREVIEW_INSTALL_DIR:-$HOME/.local/bin}}"
# What to install, from the first argument: `moon` with its windows, or `mux` for
# moon-mux.
FLAVOR="${1:-moon}"
case "$FLAVOR" in
    moon)
        ARCHIVE_PREFIX="moontasks"
        PROGRAM="moon"
        ;;
    mux)
        ARCHIVE_PREFIX="moon-mux"
        PROGRAM="moon-mux"
        ;;
    *)
        echo "moontasks installer: unknown flavor $FLAVOR (moon or mux)" >&2
        exit 1
        ;;
esac
INSTALL_PATH="${INSTALL_DIR}/${PROGRAM}"
DOWNLOAD_BASE_URL="${MOONTASKS_DOWNLOAD_BASE_URL:-${MOONREVIEW_DOWNLOAD_BASE_URL:-}}"

need_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "moontasks installer: missing required command: $1" >&2
        exit 1
    fi
}

detect_rc_file() {
    shell_name="$(basename "${SHELL:-}")"
    case "$shell_name" in
        zsh)
            echo "$HOME/.zshrc"
            ;;
        bash)
            if [ -f "$HOME/.bashrc" ]; then
                echo "$HOME/.bashrc"
            else
                echo "$HOME/.bash_profile"
            fi
            ;;
        *)
            if [ -f "$HOME/.zshrc" ]; then
                echo "$HOME/.zshrc"
            elif [ -f "$HOME/.bashrc" ]; then
                echo "$HOME/.bashrc"
            else
                echo "$HOME/.profile"
            fi
            ;;
    esac
}

append_path_export() {
    rc_file="$1"
    export_line='export PATH="$HOME/.local/bin:$PATH"'

    if [ "$INSTALL_DIR" != "$HOME/.local/bin" ]; then
        return 1
    fi

    mkdir -p "$(dirname "$rc_file")"
    touch "$rc_file"

    if grep -F "$export_line" "$rc_file" >/dev/null 2>&1; then
        return 0
    fi

    printf '\n%s\n' "$export_line" >>"$rc_file"
    return 2
}

verify_platform() {
    os="$(uname -s)"
    arch="$(uname -m)"

    case "${os}:${arch}" in
        Darwin:arm64)
            echo "aarch64-apple-darwin"
            ;;
        Linux:x86_64 | Linux:amd64)
            echo "x86_64-unknown-linux-gnu"
            ;;
        Linux:aarch64 | Linux:arm64)
            echo "aarch64-unknown-linux-gnu"
            ;;
        *)
            echo "moontasks installer supports macOS arm64, Linux amd64, and Linux arm64 only (detected ${os} ${arch})." >&2
            exit 1
            ;;
    esac
}

checksum_cmd() {
    if command -v shasum >/dev/null 2>&1; then
        echo "shasum -a 256"
        return
    fi

    if command -v sha256sum >/dev/null 2>&1; then
        echo "sha256sum"
        return
    fi

    echo ""
}

need_cmd curl
need_cmd tar
need_cmd mktemp

TARGET_TRIPLE="$(verify_platform)"
ASSET_BASENAME="${ARCHIVE_PREFIX}-${TARGET_TRIPLE}"
ARCHIVE_NAME="${ASSET_BASENAME}.tar.gz"
CHECKSUM_NAME="${ARCHIVE_NAME}.sha256"

SUM_CMD="$(checksum_cmd)"
if [ -z "$SUM_CMD" ]; then
    echo "moontasks installer: missing checksum tool (shasum or sha256sum)." >&2
    exit 1
fi

TMP_DIR="$(mktemp -d)"
STAGING_DIR=""
cleanup() {
    rm -rf "$TMP_DIR"
    if [ -n "$STAGING_DIR" ]; then
        rm -rf "$STAGING_DIR"
    fi
}
trap cleanup EXIT INT TERM

if [ -n "$DOWNLOAD_BASE_URL" ]; then
    ARCHIVE_URL="${DOWNLOAD_BASE_URL}/${ARCHIVE_NAME}"
    CHECKSUM_URL="${DOWNLOAD_BASE_URL}/${CHECKSUM_NAME}"
else
    ARCHIVE_URL="https://github.com/${REPO}/releases/latest/download/${ARCHIVE_NAME}"
    CHECKSUM_URL="https://github.com/${REPO}/releases/latest/download/${CHECKSUM_NAME}"
fi

echo "Downloading ${ARCHIVE_PREFIX} from ${REPO}..."
if ! curl -fsSL "$ARCHIVE_URL" -o "${TMP_DIR}/${ARCHIVE_NAME}" 2>/dev/null; then
    if [ "$FLAVOR" != moon ]; then
        echo "moontasks installer: the latest release has no ${ARCHIVE_NAME}" >&2
        exit 1
    fi
    # Releases before the rename named their archives moonreview-<target>.
    OLD_ARCHIVE_NAME="moonreview-${TARGET_TRIPLE}.tar.gz"
    ARCHIVE_URL="${ARCHIVE_URL%/*}/${OLD_ARCHIVE_NAME}"
    CHECKSUM_URL="${CHECKSUM_URL%/*}/${OLD_ARCHIVE_NAME}.sha256"
    ARCHIVE_NAME="$OLD_ARCHIVE_NAME"
    CHECKSUM_NAME="${ARCHIVE_NAME}.sha256"
    curl -fsSL "$ARCHIVE_URL" -o "${TMP_DIR}/${ARCHIVE_NAME}"
fi
curl -fsSL "$CHECKSUM_URL" -o "${TMP_DIR}/${CHECKSUM_NAME}"

(
    cd "$TMP_DIR"
    $SUM_CMD -c "$CHECKSUM_NAME"
)

mkdir -p "$INSTALL_DIR"
tar -xzf "${TMP_DIR}/${ARCHIVE_NAME}" -C "$TMP_DIR"

if [ ! -f "${TMP_DIR}/${PROGRAM}" ]; then
    echo "moontasks installer: the archive does not contain ${PROGRAM}." >&2
    exit 1
fi

STAGING_DIR="$(mktemp -d "${INSTALL_DIR}/.${PROGRAM}.XXXXXX")"
install -m 0755 "${TMP_DIR}/${PROGRAM}" "${STAGING_DIR}/${PROGRAM}"
if "${STAGING_DIR}/${PROGRAM}" --help >/dev/null; then
    mv -f "${STAGING_DIR}/${PROGRAM}" "$INSTALL_PATH"
else
    status="$?"
    echo "moontasks installer: ${PROGRAM} failed to start on ${TARGET_TRIPLE} (exit status ${status})." >&2
    exit "$status"
fi

path_updated="no"
current_shell_hint=""

case ":$PATH:" in
    *":$INSTALL_DIR:"*)
        ;;
    *)
        rc_file="$(detect_rc_file)"
        if append_path_export "$rc_file"; then
            :
        else
            status="$?"
            if [ "$status" -eq 2 ]; then
                path_updated="yes"
            fi
        fi
        current_shell_hint="export PATH=\"$INSTALL_DIR:\$PATH\""
        ;;
esac

echo "Installed ${PROGRAM} to ${INSTALL_DIR}"

# The executables are on PATH now; this is what puts them in Spotlight, Launchpad or an
# application menu as well. A platform with nowhere to write a launcher refuses here, which is
# not a failed install. Only the `moon` with windows has any.
if [ "$FLAVOR" = moon ] && "$INSTALL_PATH" install-launchers >/dev/null 2>&1; then
    echo "Installed desktop launchers"
fi

if [ "$path_updated" = "yes" ]; then
    echo "Added $INSTALL_DIR to PATH in $(detect_rc_file)"
fi

if [ -n "$current_shell_hint" ]; then
    echo "For this shell, run:"
    echo "  ${current_shell_hint}"
fi

case "$FLAVOR" in
    moon)
        echo "Run: moon tasks       — the task board"
        echo "     moon review      — a review of the repo"
        echo "     moon shell       — a shell in the repo"
        echo "     moon open <file> — a file, in the window already open on it"
        ;;
    mux)
        echo "Run: moon-mux         — shells in tabs and splits"
        ;;
esac
