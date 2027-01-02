#!/bin/sh
# Linux 版の配布物 (tar.gz, .deb, Arch の .pkg.tar.zst) を target/dist に作る。要るもの: podman だけ。システムには何も入れない
# 新しい glibc でビルドすると古いディストロで動かないので、Debian 12 の中でビルドし、同じ実行ファイルを3つの形に包む
set -eu
cd "$(dirname "$0")/.."; V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); mkdir -p target/linux/cargo target/dist
case ${1:-} in '') ;; *) echo "使い方: $0" >&2; exit 2 ;; esac
run() { podman run --rm --security-opt label=disable -v "$PWD:/src:ro" -v "$PWD/target/linux:/out" -v "$PWD/target/dist:/dist" -e V="$V" "$@"; }

run -e CARGO_HOME=/out/cargo -e CARGO_TARGET_DIR=/out/build docker.io/library/rust:1.101.0-bookworm sh -euc '
  export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -y -qq --no-install-recommends libwayland-dev libxkbcommon-dev libegl-dev libasound2-dev dpkg-dev imagemagick >/dev/null
  cd /src; cargo build --release --locked; B=/out/build/release/cozy-room

  # どのディストロにも置ける tar.gz
  n=cozy-lofi-3D-v$V; r=/tmp/$n; mkdir -p $r/licenses; install -m755 $B $r/; install -m644 LICENSE $r/; install -m644 assets/claude-LICENSE $r/licenses/claude-chan-3D; install -m644 assets/fish-LICENSE $r/licenses/big-fat-fish-3D
  tar -C /tmp --owner=0 --group=0 --sort=name -czf /dist/$n-x86_64-linux.tar.gz $n

  # .deb と Arch のパッケージに共通の中身
  p=/out/root; rm -rf $p; install -Dm755 $B $p/usr/bin/cozy-room
  convert "assets/icon.ico[0]" /tmp/i.png; install -Dm644 /tmp/i.png $p/usr/share/icons/hicolor/256x256/apps/cozy-room.png; identify $p/usr/share/icons/hicolor/256x256/apps/cozy-room.png
  mkdir -p $p/usr/share/applications; printf "[Desktop Entry]\nType=Application\nName=Cozy Room\nComment=A cozy little 3D room for your desktop\nExec=cozy-room\nIcon=cozy-room\nTerminal=false\nCategories=Game;Amusement;\nStartupWMClass=cozy-room\n" > $p/usr/share/applications/cozy-room.desktop

  d=/tmp/deb; cp -r $p $d; mkdir -p $d/DEBIAN $d/usr/share/doc/cozy-room /tmp/w/debian; cd /tmp/w; printf "Source: cozy-room\n" > debian/control
  for f in LICENSE assets/claude-LICENSE assets/fish-LICENSE; do printf "== %s ==\n" "$f"; cat /src/$f; echo; done > $d/usr/share/doc/cozy-room/copyright
  deps=$(dpkg-shlibdeps -O $d/usr/bin/cozy-room | sed -n "s/^shlibs:Depends=//p"); [ -n "$deps" ]
  cat > $d/DEBIAN/control <<C
Package: cozy-room
Version: $V
Architecture: amd64
Maintainer: gloomydog <250880056+gloomydog@users.noreply.github.com>
Section: games
Priority: optional
Homepage: https://github.com/gloomydog/cozy-lofi-3D
Installed-Size: $(du -sk $d/usr | cut -f1)
Depends: $deps
Recommends: libgl1-mesa-dri
Description: cozy little 3D room for your desktop
 A small room floats on your Wayland desktop with a companion living in it.
 Rearrange the furniture, repaint the walls and play built-in lo-fi music.
C
  chmod -R u=rwX,go=rX $d; dpkg-deb --root-owner-group -Zxz -b $d /dist/cozy-room_${V}_amd64.deb; dpkg-deb -I /dist/cozy-room_${V}_amd64.deb'

run docker.io/library/archlinux:base-devel sh -euc '
  useradd -m b; w=/home/b/p; mkdir $w; cp -r /out/root $w/root; cp /src/LICENSE $w/LICENSE; cp /src/assets/claude-LICENSE $w/claude-chan-3D; cp /src/assets/fish-LICENSE $w/big-fat-fish-3D
  cat > $w/PKGBUILD <<C
pkgname=cozy-room
pkgver=$V
pkgrel=1
pkgdesc="Cozy little 3D room for your Wayland desktop"
arch=(x86_64)
url=https://github.com/gloomydog/cozy-lofi-3D
license=(MIT)
depends=(alsa-lib gcc-libs glibc hicolor-icon-theme libglvnd libxkbcommon opengl-driver wayland)
options=(!strip !debug)
package() { cp -r "\$startdir/root/." "\$pkgdir/"; install -Dm644 -t "\$pkgdir/usr/share/licenses/cozy-room" "\$startdir"/{LICENSE,claude-chan-3D,big-fat-fish-3D}; }
C
  chown -R b $w; cd $w; su b -c "PACKAGER=\"gloomydog <250880056+gloomydog@users.noreply.github.com>\" makepkg -d"; cp $w/*.pkg.tar.zst /dist/'
cd target/dist; ls -la; sha256sum cozy-lofi-3D-v"$V"-x86_64-linux.tar.gz cozy-lofi-3D-v"$V"-x86_64-windows.zip cozy-room_"$V"_amd64.deb cozy-room-"$V"-1-x86_64.pkg.tar.zst > SHA256SUMS; cat SHA256SUMS
