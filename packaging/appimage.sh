#!/bin/sh
set -eu
test "$(uname -m)" = x86_64
mkdir -p dist
work=$(mktemp -d dist/.pack.XXXXXX)
trap 'rm -rf "$work"' EXIT
app=$work/AppDir
mkdir "$app"
cp LICENSE target/release/rus3b packaging/rus3b.desktop packaging/rus3b.png "$app/"
ln -s rus3b "$app/AppRun"
ln -s rus3b.png "$app/.DirIcon"
runtime=$work/runtime
curl -fsSL --retry 3 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$runtime"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
mksquashfs "$app" "$work/fs" -noappend -all-root -comp zstd -no-progress
cat "$runtime" "$work/fs" > "$work/image"
chmod +x "$work/image"
mv -f "$work/image" dist/rus3b-x86_64.AppImage
