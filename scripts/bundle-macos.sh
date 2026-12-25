#!/bin/sh
# Builds IDE.app in target/release/bundle, or for the Rust target given with --target. With --package,
# packs a disk image and the archive for updates into target/release/bundle. With --install, copies it
# to /Applications.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
desktop="$root/apps/desktop"
id=me.you-find.ide
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$desktop/Cargo.toml" | head -n 1)

target=
package=
install=
while [ $# -gt 0 ]; do
	case $1 in
	--target) target=$2 && shift ;;
	--package) package=1 ;;
	--install) install=1 ;;
	*) echo "Unknown option: $1" >&2 && exit 2 ;;
	esac
	shift
done
build="$root/target/${target:+$target/}release"
app="$build/bundle/IDE.app"

cargo build --manifest-path "$root/Cargo.toml" -p my-ide --release ${target:+--target "$target"}

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$build/my-ide" "$app/Contents/MacOS/my-ide"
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

if [ -n "$package" ]; then
	arch=${target%%-*}
	files="$root/target/release/bundle/IDE_${version}_${arch:-$(uname -m)}"
	mkdir -p "$(dirname "$files")"
	COPYFILE_DISABLE=1 tar -czf "$files.app.tar.gz" -C "$build/bundle" IDE.app
	work=$(mktemp -d)
	ditto "$app" "$work/IDE.app"
	ln -s /Applications "$work/Applications"
	# This mounts the image for a moment, and fails when the system still scans it.
	attempt=1
	until hdiutil create -ov -volname IDE -srcfolder "$work" -format UDZO "$files.dmg" >/dev/null; do
		[ $attempt -lt 5 ] || exit 1
		attempt=$((attempt + 1))
		sleep 10
	done
	rm -rf "$work"
	echo "Packed $files.dmg and .app.tar.gz"
fi

if [ -n "$install" ]; then
	installed=/Applications/IDE.app
	if [ -e "$installed" ]; then
		existing=$(defaults read "$installed/Contents/Info" CFBundleIdentifier 2>/dev/null || true)
		if [ "$existing" != "$id" ]; then
			echo "$installed belongs to $existing, not $id; leaving it alone." >&2
			exit 1
		fi
		rm -rf "$installed"
	fi
	ditto "$app" "$installed"
	echo "Installed $installed"
fi
