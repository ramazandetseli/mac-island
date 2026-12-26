#!/bin/bash
set -e
cd "$(dirname "$0")"
arch=()
[ "$1" = pack ] && arch=(--arch arm64 --arch x86_64)
swift build -c release "${arch[@]}"
tool=$(swift build -c release "${arch[@]}" --show-bin-path)/Kavra
app=build/Kavra.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$tool" "$app/Contents/MacOS/Kavra"
cp Kavra.icns "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>Kavra</string>
    <key>CFBundleIconFile</key><string>Kavra</string>
    <key>CFBundleIdentifier</key><string>com.ramazan.kavra</string>
    <key>CFBundleName</key><string>Kavra</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>0.22.0</string>
    <key>CFBundleVersion</key><string>31</string>
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>LSUIElement</key><true/>
    <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSCameraUsageDescription</key><string>Kavra reads your lips while a question or a panel is open, and sees if you look down while you focus. A photo goes to your own Telegram chat only when you press Selfie or Photo of the screen on your phone.</string>
    <key>NSAppleEventsUsageDescription</key><string>Kavra shows and controls your music, asks Finder which file you selected, and asks Pages, Keynote or Numbers to export it.</string>
    <key>NSMicrophoneUsageDescription</key><string>Kavra listens only while you hold the right Option key.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Kavra turns what you whisper, or say from your phone, into text.</string>
</dict>
</plist>
PLIST
if [ "$1" = pack ]; then
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    desk=$(mktemp -d)
    mv "$app" "$desk/"
    ln -s /Applications "$desk/Applications"
    for try in 1 2 3; do
        hdiutil create -volname Kavra -srcfolder "$desk" -format UDZO -ov build/Kavra-mac.dmg && break
        [ "$try" = 3 ] && exit 1
        sleep 5
    done
    exit 0
fi
identity=$(security find-identity -p codesigning | awk '/"Kavra Local"/ {print $2; exit}')
[ -n "$identity" ] || identity=$(security find-identity -v -p codesigning | awk 'NR==1 && $2 ~ /^[0-9A-F]+$/ {print $2}')
old=adhoc
codesign -d -r- /Applications/Kavra.app 2>/dev/null | grep -q "certificate leaf" && old=steady
if [ -n "$identity" ] && codesign --force --sign "$identity" "$app"; then new=steady; else new=adhoc; codesign --force --sign - "$app"; fi
if [ "$old" = adhoc ] || [ "$new" = adhoc ]; then
    tccutil reset Accessibility com.ramazan.kavra >/dev/null 2>&1 || true
    tccutil reset ScreenCapture com.ramazan.kavra >/dev/null 2>&1 || true
fi
echo "Signed: $new."
pkill -x Kavra || true
for _ in $(seq 25); do pgrep -x Kavra >/dev/null || break; sleep 0.2; done
place=/Applications
[ -w "$place" ] || { place=~/Applications; mkdir -p "$place"; }
rm -rf ~/Applications/Kavra.app "$place/Kavra.app"
mv "$app" "$place/"
sleep 0.5
extra=()
if [ -d build/check ]; then
    "$tool" --check "$PWD/build/check"
    extra=(--args --live "$PWD/build/check")
fi
open "$place/Kavra.app" "${extra[@]}" || { sleep 2; open "$place/Kavra.app" "${extra[@]}"; }
echo "Kavra is running. It is installed in $place."
