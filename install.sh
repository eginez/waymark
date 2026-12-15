#!/bin/sh
set -eu

REPO="${WAYMARK_REPO:-eginez/waymark}"
VERSION="${WAYMARK_VERSION:-latest}"
INSTALL_DIR="${WAYMARK_INSTALL_DIR:-$HOME/.local/bin}"

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
    Darwin) os_part="apple-darwin" ;;
    Linux) os_part="unknown-linux-gnu" ;;
    *)
      echo "error: unsupported OS: $os" >&2
      exit 1
      ;;
  esac

  case "$arch" in
    arm64|aarch64) arch_part="aarch64" ;;
    x86_64|amd64) arch_part="x86_64" ;;
    *)
      echo "error: unsupported architecture: $arch" >&2
      exit 1
      ;;
  esac

  printf '%s-%s\n' "$arch_part" "$os_part"
}

sha256_file() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  elif command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    echo "error: neither shasum nor sha256sum is available" >&2
    exit 1
  fi
}

main() {
  target="$(detect_target)"
  archive="waymark-${target}.tar.gz"

  if [ "$VERSION" = "latest" ]; then
    base_url="https://github.com/${REPO}/releases/latest/download"
  else
    base_url="https://github.com/${REPO}/releases/download/${VERSION}"
  fi

  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT INT TERM

  echo "Downloading ${archive} from ${base_url}..."
  curl -fsSL "${base_url}/${archive}" -o "${tmp_dir}/${archive}"
  curl -fsSL "${base_url}/SHA256SUMS.txt" -o "${tmp_dir}/SHA256SUMS.txt"

  expected="$(awk -v f="$archive" '$2 == f {print $1}' "${tmp_dir}/SHA256SUMS.txt")"
  if [ -z "$expected" ]; then
    echo "error: checksum entry for ${archive} not found in SHA256SUMS.txt" >&2
    exit 1
  fi

  actual="$(sha256_file "${tmp_dir}/${archive}")"
  if [ "$actual" != "$expected" ]; then
    echo "error: checksum mismatch for ${archive}" >&2
    echo "  expected: ${expected}" >&2
    echo "  actual:   ${actual}" >&2
    exit 1
  fi

  mkdir -p "$INSTALL_DIR"
  tar -xzf "${tmp_dir}/${archive}" -C "$tmp_dir"
  install -m 755 "${tmp_dir}/waymark" "${INSTALL_DIR}/waymark"
  ln -sf "${INSTALL_DIR}/waymark" "${INSTALL_DIR}/git-waymark"

  echo "Installed waymark and git-waymark to ${INSTALL_DIR}"
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      echo "Add ${INSTALL_DIR} to your PATH:"
      echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
}

main "$@"
