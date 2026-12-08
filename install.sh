#!/bin/sh
# Builds and installs WhatsTauri for the current user (~/.local), for development.
# Everyday install is the package: see README → Install.
set -e
cargo build --release
install -Dm755 target/release/whatstauri "$HOME/.local/bin/whatstauri"
install -Dm644 data/io.github.omarmaarouf18.WhatsTauri.desktop \
  "$HOME/.local/share/applications/io.github.omarmaarouf18.WhatsTauri.desktop"
install -Dm644 icons/io.github.omarmaarouf18.WhatsTauri.svg \
  "$HOME/.local/share/icons/hicolor/scalable/apps/io.github.omarmaarouf18.WhatsTauri.svg"
echo "Installed. Open \"WhatsTauri\" from the launcher, or run: whatstauri"
