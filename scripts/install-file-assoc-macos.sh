#!/bin/sh
# Wrap mdpeek in a minimal .app bundle so Finder can associate .md files with it.
# Note: macOS requires an app bundle for file associations; the bare binary
# cannot be registered. After running this, either:
#   - right-click a .md file -> Get Info -> Open with -> mdpeek.app -> Change All
#   - or: duti -s com.mdpeek.app net.daringfireball.markdown all   (needs duti)
set -e

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
EXE="$ROOT/mdpeek"
[ -x "$EXE" ] || EXE="$ROOT/target/release/mdpeek"
[ -x "$EXE" ] || { echo "mdpeek binary not found. Build first (cargo build --release) or run from release archive." >&2; exit 1; }

APP="$HOME/Applications/mdpeek.app"
mkdir -p "$APP/Contents/MacOS"
cp "$EXE" "$APP/Contents/MacOS/mdpeek"

cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.mdpeek.app</string>
  <key>CFBundleName</key><string>mdpeek</string>
  <key>CFBundleExecutable</key><string>mdpeek</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Markdown</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSItemContentTypes</key>
      <array><string>net.daringfireball.markdown</string></array>
    </dict>
  </array>
</dict>
</plist>
EOF

echo "Created $APP"
echo "Now associate .md files via Finder (Get Info -> Open with) or duti."
