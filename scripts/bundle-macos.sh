#!/bin/sh
# Builds IDE.app in target/release/bundle. With --install, copies it to /Applications.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
desktop="$root/apps/desktop"
id=me.you-find.ide
app="$root/target/release/bundle/IDE.app"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$desktop/Cargo.toml" | head -n 1)

cargo build --manifest-path "$root/Cargo.toml" -p my-ide --release

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/release/my-ide" "$app/Contents/MacOS/my-ide"
sed "s/@VERSION@/$version/g" "$desktop/bundle/Info.plist" > "$app/Contents/Info.plist"
plutil -lint -s "$app/Contents/Info.plist"

work=$(mktemp -d)
iconset="$work/AppIcon.iconset"
mkdir -p "$iconset"
sips -s format png "$desktop/bundle/icon.svg" --out "$work/icon.png" >/dev/null
for size in 16 32 128 256 512; do
	sips -z $size $size "$work/icon.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
	double=$((size * 2))
	sips -z $double $double "$work/icon.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$work"

# Ad-hoc signature: enough to run locally, not notarized.
codesign --force --sign - "$app"
codesign --verify --strict "$app"
echo "Built $app ($version)"

if [ "${1:-}" = "--install" ]; then
	target=/Applications/IDE.app
	if [ -e "$target" ]; then
		existing=$(defaults read "$target/Contents/Info" CFBundleIdentifier 2>/dev/null || true)
		if [ "$existing" != "$id" ]; then
			echo "$target belongs to $existing, not $id; leaving it alone." >&2
			exit 1
		fi
		rm -rf "$target"
	fi
	ditto "$app" "$target"
	echo "Installed $target"
fi
