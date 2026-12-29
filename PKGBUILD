# Maintainer: calebwarta-dev
#
# Local install from a clone of this repository:
#   BUILDDIR="$PWD/.makepkg" makepkg -si
#
# makepkg uses ./src as its unpack directory by default, which collides with
# this crate's Rust sources. BUILDDIR keeps the two apart.

pkgname=tailview
pkgver=0.1.0
pkgrel=1
pkgdesc='List Tailscale devices and connection status on the local tailnet'
arch=('x86_64' 'aarch64')
url='https://github.com/calebwarta-dev/tailview'
license=('MIT')
depends=('tailscale')
makedepends=('cargo')
optdepends=('tailscale: query the local tailscaled daemon')
options=('!lto')
source=()
sha256sums=()

_crate_root() {
  if [[ -f "$startdir/Cargo.toml" ]]; then
    printf '%s\n' "$startdir"
  elif [[ -f "$startdir/../Cargo.toml" ]]; then
    printf '%s\n' "$startdir/.."
  else
    printf '%s\n' "$startdir"
  fi
}

prepare() {
  local root
  root="$(_crate_root)"
  cd "$root"
  export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
  cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  local root
  root="$(_crate_root)"
  cd "$root"
  export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
  cargo build --frozen --release
}

check() {
  local root
  root="$(_crate_root)"
  cd "$root"
  export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-stable}"
  export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
  cargo test --frozen
}

package() {
  local root
  root="$(_crate_root)"
  install -Dm0755 "$root/target/release/tailview" "$pkgdir/usr/bin/tailview"
  install -Dm0644 "$root/LICENSE" "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm0644 "$root/README.md" "$pkgdir/usr/share/doc/$pkgname/README.md"
}
