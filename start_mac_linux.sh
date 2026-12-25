#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$SCRIPT_DIR"

echo "=========================================="
echo "  Android Debloat Studio — Launcher"
echo "=========================================="

# Load Rust environment if installed via rustup
if [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi

OS_NAME="$(uname -s)"

find_adb() {
    if command -v adb >/dev/null 2>&1; then
        return 0
    fi
    for candidate in \
        "$SCRIPT_DIR/platform-tools/adb" \
        "/opt/homebrew/bin/adb" \
        "/usr/local/bin/adb" \
        "$HOME/Library/Android/sdk/platform-tools/adb" \
        "$HOME/Android/Sdk/platform-tools/adb"
    do
        if [ -x "$candidate" ]; then
            export PATH="$(dirname "$candidate"):$PATH"
            return 0
        fi
    done
    return 1
}

if ! find_adb; then
    echo "[!] ADB (platform-tools) не найден / not found."
    if [ "$OS_NAME" = "Darwin" ] && command -v brew >/dev/null 2>&1; then
        echo "[*] Установка android-platform-tools через Homebrew..."
        brew install android-platform-tools || true
    fi
fi

if ! find_adb; then
    echo "[*] Скачивание официального Android Platform-Tools в ./platform-tools ..."
    ZIP_URL=""
    if [ "$OS_NAME" = "Darwin" ]; then
        ZIP_URL="https://dl.google.com/android/repository/platform-tools-latest-darwin.zip"
    elif [ "$OS_NAME" = "Linux" ]; then
        ZIP_URL="https://dl.google.com/android/repository/platform-tools-latest-linux.zip"
    fi

    if [ -n "$ZIP_URL" ] && command -v curl >/dev/null 2>&1 && command -v unzip >/dev/null 2>&1; then
        TMP_ZIP="$(mktemp)"
        curl -fL "$ZIP_URL" -o "$TMP_ZIP"
        unzip -oq "$TMP_ZIP" -d "$SCRIPT_DIR"
        rm -f "$TMP_ZIP"
        chmod +x "$SCRIPT_DIR/platform-tools/adb" || true
        export PATH="$SCRIPT_DIR/platform-tools:$PATH"
        echo "[OK] ADB установлен в $SCRIPT_DIR/platform-tools/adb"
    else
        echo "[ERROR] Не удалось автоматически скачать Platform-Tools. Установите ADB вручную."
    fi
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo ""
    echo "[!] Rust (cargo) не установлен в системе."
    echo "    Для сборки из исходников нужен Rust (https://rustup.rs)."
    printf "Установить Rust автоматически сейчас? [y/N]: "
    read -r REPLY || REPLY="n"
    case "$REPLY" in
        [yY]|[yY][eE][sS]|[дД])
            curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
            # shellcheck disable=SC1091
            . "$HOME/.cargo/env"
            ;;
        *)
            echo "Установите Rust с https://rustup.rs и запустите скрипт снова."
            exit 1
            ;;
    esac
fi

echo "[*] Сборка и запуск Android Debloat Studio..."
cargo run --release --locked -p uad-gui
