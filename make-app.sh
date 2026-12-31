#!/bin/sh
# Builds Run as a Mac app of his own. When macOS asks for a permission, it is then for
# him alone, and not for Terminal and everything that you start there.
set -e
cd "$(dirname "$0")"
cargo build --release

app=target/Rustless.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/rustless "$app/Contents/MacOS/rustless"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Rustless</string>
    <key>CFBundleIdentifier</key><string>io.github.botormi1.rustless</string>
    <key>CFBundleExecutable</key><string>rustless</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
# Signed without a paid Apple account, which is enough for the Mac that built him.
# With a certificate of his own in the keychain, macOS knows him again after an update, and
# asks you whether it may be used. Without one, he has to ask for his permission again.
# The runtime option keeps other programs from sneaking their code into his.
certificate="Rustless local signing"
if ! security find-certificate -c "$certificate" >/dev/null 2>&1; then
    certificate=-
fi
codesign --force --options runtime --sign "$certificate" "$app"
echo "Built $app. Double-click it in the Finder to start Run."
