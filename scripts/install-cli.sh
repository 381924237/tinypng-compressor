#!/usr/bin/env bash
# 构建 tinypng CLI 并软链到 PATH，方便在终端 / AI 流程里直接调用。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_NAME="tinypng"

echo "==> 构建 CLI..."
cargo build --release --manifest-path "$ROOT/crates/tiny-cli/Cargo.toml"
BUILT="$ROOT/crates/tiny-cli/target/release/$BIN_NAME"

# 依次尝试可写目录
for DIR in /usr/local/bin "$HOME/.local/bin" "$HOME/bin"; do
    if [ -d "$DIR" ] && [ -w "$DIR" ]; then
        ln -sf "$BUILT" "$DIR/$BIN_NAME"
        echo "==> 已安装: $DIR/$BIN_NAME"
        case ":$PATH:" in
            *":$DIR:"*) ;;
            *) echo "提示: $DIR 不在 PATH 中，请自行加入。" ;;
        esac
        exit 0
    fi
done

echo "==> 未找到可写目录，二进制位于: $BUILT"
echo "    请手动软链，例如: mkdir -p ~/.local/bin && ln -sf \"$BUILT\" ~/.local/bin/$BIN_NAME"
