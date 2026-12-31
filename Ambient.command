#!/bin/zsh
cd "$(dirname "$0")" || exit 1
if [[ -x ./bin/celllab ]]; then
  exec ./bin/celllab --ambient
fi
export PATH="$HOME/.cargo/bin:$PATH"
exec cargo run --release --locked --features gui -- --ambient
