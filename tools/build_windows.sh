#!/bin/sh
# Linux の上で Windows 版を作り、target/dist に zip を置く。要るもの: curl, tar, xz, python3
# 公式の Rust と llvm-mingw を target/windows-tools に置く (初回だけ取ってきて、中身を確かめる)。システムには何も入れない
set -eu
cd "$(dirname "$0")/.."; root=$PWD; t=$root/target/windows-tools; R=1.101.0; L=20261215; M=llvm-mingw-$L-ucrt-ubuntu-22.04-x86_64
if [ ! -x "$t/rust/bin/rustc" ] || [ ! -x "$t/mingw/bin/x86_64-w64-mingw32-clang" ]; then
  mkdir -p "$t/dl" "$t/raw" "$t/rust" "$t/mingw"; cd "$t/dl"
  cat > SHA256SUMS <<SUMS
e4b015cbd2cc8abd44ab79e97f813e9f6053069ef1cb3093829d2f25e1a6baed  rustc-$R-x86_64-unknown-linux-gnu.tar.xz
3e345d27736d3fd84da125f6d9023c493bceaa3a8a6d5007cb3988a28fbca20e  cargo-$R-x86_64-unknown-linux-gnu.tar.xz
6114df92459b012144a6cdefd7779549344a115cb145d55541a51cba7719b3b4  rust-std-$R-x86_64-unknown-linux-gnu.tar.xz
eea693227714dc4f48a582105d2cd794deaebf37dd0ee6fea5fae737d669c33a  rust-std-$R-x86_64-pc-windows-gnullvm.tar.xz
7f4e94c4c3a22644d55d161c15c3c0cb4aae2373a83af87e460bb8c0af7058be  $M.tar.xz
SUMS
  for f in $(awk '{print $2}' SHA256SUMS); do case $f in llvm*) u=https://github.com/mstorsjo/llvm-mingw/releases/download/$L/$f ;; *) u=https://static.rust-lang.org/dist/$f ;; esac; [ -f "$f" ] || curl -fL --retry 3 -o "$f" "$u"; done
  sha256sum -c SHA256SUMS
  tar xf "$M.tar.xz" -C ../mingw --strip-components=1
  for f in rustc cargo rust-std; do for a in "$f-$R"-*.tar.xz; do tar xf "$a" -C ../raw; done; done
  for c in ../raw/*/*/; do case $c in *docs*|*demangler*) ;; *) if [ -f "$c/manifest.in" ]; then cp -r "$c." ../rust/; fi ;; esac; done; rm -f ../rust/manifest.in; cd "$root"
fi
export PATH="$t/rust/bin:$t/mingw/bin:$PATH" RUSTC="$t/rust/bin/rustc" CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$t/mingw/bin/x86_64-w64-mingw32-clang"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); N=cozy-lofi-3D-v$V-x86_64-windows; d=$root/target/dist
# アイコンと、ファイルのプロパティに出る情報
mkdir -p "$d/$N"; n=$(echo "$V" | tr . ,),0
printf '1 ICON "%s"\n1 VERSIONINFO\nFILEVERSION %s\nPRODUCTVERSION %s\nBEGIN\nBLOCK "StringFileInfo"\nBEGIN\nBLOCK "040904b0"\nBEGIN\nVALUE "FileDescription", "cozy-room"\nVALUE "ProductName", "cozy-lofi-3D"\nVALUE "FileVersion", "%s"\nVALUE "ProductVersion", "%s"\nEND\nEND\nBLOCK "VarFileInfo"\nBEGIN\nVALUE "Translation", 0x409, 1200\nEND\nEND\n' "$root/assets/icon.ico" "$n" "$n" "$V" "$V" > "$t/app.rc"
"$t/mingw/bin/x86_64-w64-mingw32-windres" "$t/app.rc" -O coff -o "$t/app.o"
RUSTFLAGS="-C link-arg=$t/app.o" cargo build --release --target x86_64-pc-windows-gnullvm --target-dir target/windows
cp target/windows/x86_64-pc-windows-gnullvm/release/cozy-room.exe LICENSE "$d/$N/"; cp assets/claude-LICENSE assets/fish-LICENSE "$d/$N/"
cd "$d"; rm -f "$N.zip"; python3 -m zipfile -c "$N.zip" "$N"; sha256sum "$N.zip"; ls -la "$N" "$N.zip"
