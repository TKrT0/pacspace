# Maintainer: TKrT0 <jhonyhack23@gmail.com>
pkgname=pacspace
pkgver=1.1.0
pkgrel=1
pkgdesc="TUI moderna en Rust para gestionar caché y espacio de pacman, paru (AUR), huérfanos, journal, dev/flatpak y ~/.cache en Arch Linux"
arch=('x86_64' 'aarch64')
url="https://github.com/TKrT0/pacspace"
license=('MIT')
depends=('pacman' 'pacman-contrib')
makedepends=('cargo')
optdepends=(
    'paru: gestión e inspección de caché AUR'
    'ncdu: explorador interactivo desde la pestaña ~/.cache'
    'flatpak: limpieza de runtimes sin uso'
)
source=("$pkgname-$pkgver.tar.gz::https://github.com/TKrT0/$pkgname/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('SKIP')

prepare() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    export CARGO_TARGET_DIR=target
    cargo build --frozen --release
}

check() {
    cd "$pkgname-$pkgver"
    export RUSTUP_TOOLCHAIN=stable
    cargo test --frozen
}

package() {
    cd "$pkgname-$pkgver"
    install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
    install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
