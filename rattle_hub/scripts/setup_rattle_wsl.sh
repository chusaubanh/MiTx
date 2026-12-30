#!/usr/bin/env bash
# Pha 0: Cài đặt toolchain & bootstrap anthropics/rattle trong WSL2 Ubuntu (ext4)
# Yêu cầu trước khi chạy: C:\Users\<USER>\.wslconfig đã cấp memory>=24GB, swap>=12GB và đã chạy `wsl --shutdown`.

set -euo pipefail

BUILD_ROOT="$HOME/rattle-build"
mkdir -p "$BUILD_ROOT"

echo "=== 1. Kiểm tra RAM/CPU/AVX2 ==="
echo "CPU: $(nproc)"
free -h
grep -q avx2 /proc/cpuinfo || { echo "ERROR: CPU không hỗ trợ AVX2"; exit 1; }

echo "=== 2. Cài gcc, g++, curl, unzip ==="
sudo apt-get update -y
sudo apt-get install -y build-essential curl unzip git

echo "=== 3. Cài rustup nếu chưa có ==="
if ! command -v rustup >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

echo "=== 4. Cài Bazelisk thành /usr/local/bin/bazel ==="
if ! command -v bazel >/dev/null 2>&1; then
  sudo curl -L "https://github.com/bazelbuild/bazelisk/releases/latest/download/bazelisk-linux-amd64" -o /usr/local/bin/bazel
  sudo chmod +x /usr/local/bin/bazel
fi

echo "=== 5. Clone anthropics/rattle vào ext4 ($BUILD_ROOT/rattle) ==="
if [ ! -d "$BUILD_ROOT/rattle/.git" ]; then
  git clone --depth 1 https://github.com/anthropics/rattle.git "$BUILD_ROOT/rattle"
fi

echo "=== 6. Sẵn sàng bootstrap Rattle (mất 4-6 giờ, chạy lệnh sau khi đã đủ RAM) ==="
echo "cd $BUILD_ROOT/rattle/rattle && bazel run //tests/programs/cat"
