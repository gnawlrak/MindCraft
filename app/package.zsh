#!/bin/zsh
set -eu
cd "${0:A:h}"
cargo build --release --locked
name=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' packaging/Info.plist)
bundle="$name.app/Contents"
mkdir -p "$bundle/MacOS" "$bundle/Resources"
install -m 755 target/release/MindCraft "$bundle/MacOS/$name"
install -m 644 packaging/Info.plist "$bundle/Info.plist"
install -m 644 LUCIDE-LICENSE "$bundle/Resources/LUCIDE-LICENSE"
install -m 644 packaging/AppIcon.icns "$bundle/Resources/AppIcon.icns"
install -m 644 packaging/Assets.car "$bundle/Resources/Assets.car"
codesign --force --sign - "$name.app"
codesign --verify --strict "$name.app"
touch "$name.app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$name.app" >/dev/null 2>&1 || true
