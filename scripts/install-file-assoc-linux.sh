#!/bin/sh
# Register mdpeek as the default handler for text/markdown on Linux (current user).
set -e

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EXE="$ROOT/mdpeek"
[ -x "$EXE" ] || EXE="$ROOT/target/release/mdpeek"
[ -x "$EXE" ] || EXE="$(command -v mdpeek || true)"
if [ -z "$EXE" ]; then
  echo "mdpeek binary not found. Build it first (cargo build --release)." >&2
  exit 1
fi

APPS="$HOME/.local/share/applications"
mkdir -p "$APPS"
cat > "$APPS/mdpeek.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=mdpeek
Comment=Lightweight Markdown reader
Exec=$EXE %f
Terminal=false
MimeType=text/markdown;text/x-markdown;
Categories=Utility;TextTools;
EOF

xdg-mime default mdpeek.desktop text/markdown
xdg-mime default mdpeek.desktop text/x-markdown 2>/dev/null || true
update-desktop-database "$APPS" 2>/dev/null || true
echo "Done. .md files now open with mdpeek ($EXE)."
