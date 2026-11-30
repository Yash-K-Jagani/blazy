#!/usr/bin/env sh
set -eu

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    ASSET="blazy-linux-x86_64.tar.gz"
    ;;
  Darwin)
    if [ "$ARCH" = "arm64" ]; then
      ASSET="blazy-macos-aarch64.tar.gz"
    else
      ASSET="blazy-macos-x86_64.tar.gz"
    fi
    ;;
  *)
    echo "Unsupported OS: $OS" >&2
    exit 1
    ;;
esac

INSTALL_DIR="${HOME}/.local/bin"
mkdir -p "$INSTALL_DIR"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

URL="https://github.com/Yash-K-Jagani/blazy/releases/latest/download/${ASSET}"
echo "Downloading ${URL}..."
curl -fsSL "$URL" -o "${TMP_DIR}/${ASSET}"
tar -xzf "${TMP_DIR}/${ASSET}" -C "$INSTALL_DIR"
chmod +x "${INSTALL_DIR}/blazy"

echo "Installed blazy to ${INSTALL_DIR}/blazy"
case ":$PATH:" in
  *":${INSTALL_DIR}:"*) ;;
  *) echo "Add ${INSTALL_DIR} to your PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac
"${INSTALL_DIR}/blazy" --version
