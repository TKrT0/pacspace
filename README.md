# ◆ pacspace

TUI rápida y moderna escrita en **Rust** (`ratatui` + `crossterm`) para inspeccionar, limpiar y automatizar el espacio ocupado por **pacman**, **paru (AUR)**, paquetes huérfanos, **systemd journal**, cachés de desarrollo (**Cargo / pnpm / npm / Flatpak / pip / Go**) y **`~/.cache`** en Arch Linux.

## Características

- **Dashboard visual**: `LineGauge` de disco (con deduplicación de subvolúmenes Btrfs), barra apilada multicolor por caché y `BarChart` horizontal comparativo.
- **Escaneo paralelo y limpiezas asíncronas**: analiza todo el sistema simultáneamente con `std::thread::scope` y ejecuta las limpiezas en segundo plano con spinner animado sin congelar la interfaz.
- **Inspector Master/Detail para Paru (AUR)**:
  - Distingue paquetes instalados vs. desinstalados y calcula exactamente los artefactos recuperables (`.deb`, `.pkg.tar.zst`, `src/`, `pkg/`).
  - Muestra los archivos más pesados de cada repositorio antes de limpiar.
  - Limpieza segura (`git clean -fx` + `src/`/`pkg/` + repos desinstalados) sin perder clones ni paquetes instalados.
- **Gestión completa de Pacman (`paccache`)**:
  - Políticas `k=2`, `k=1`, `k=0` y vista previa `dry-run`.
  - Gráfico comparativo de ahorro por política + top 20 paquetes más pesados en `/var/cache/pacman/pkg`.
- **Sistema, Journal y Cachés Dev / Flatpak**:
  - Vista previa de los errores del arranque actual (`journalctl -p err -b`) y visor en pantalla completa.
  - Limpieza de huérfanos (`sudo pacman -Rns`) y `journalctl --vacuum-*` (`100M`, `50M`, `7d`).
  - Detección y limpieza de **Cargo** (`~/.cargo/registry/{cache,src}`), **pnpm**, **npm**, **Flatpak** (`uninstall --unused`), **pip** y **Go**.
- **Explorador inteligente de `~/.cache`**:
  - Etiquetas semánticas de seguridad (`navegador (seguro)`, `dev (seguro)`, `gráfica (regenera)`, `build temporal`, etc.).
  - Inspector lateral de subcarpetas, borrado selectivo e integración con `ncdu`.
- **Automatización completa (pestaña `6 Auto`)**:
  - `CleanAfter` en `~/.config/paru/paru.conf` (sin `sudo`).
  - Timer semanal de usuario `pacspace-paru-clean.timer` (sin `sudo`).
  - `paccache.timer` semanal (`sudo`).
  - Hook post-transacción `/etc/pacman.d/hooks/paccache-clean.hook` (`sudo`).
  - Límite permanente de Journal `/etc/systemd/journald.conf.d/00-pacspace-size.conf` (`SystemMaxUse=100M`, `sudo`).
- **Configuración persistente y ergonomía**:
  - Guarda tema y `paccache_keep` (`k=1` o `k=2`) en `~/.config/pacspace/config.toml`.
  - Soporte de ratón (clic en pestañas, clic en filas y scroll con rueda), búsqueda en vivo (`/`), ordenamiento (`s`), 3 temas truecolor (**Mocha**, **Tokyo**, **Nord** con `t`) y ayuda (`?`).

## Requisitos

- Arch Linux (o derivada con `pacman`)
- `pacman-contrib` (`paccache`)
- Opcionales: `paru`, `ncdu`, `flatpak`
- Rust (`cargo`) si compilas desde fuente

## Instalación

### Desde fuente (Cargo)
```bash
git clone https://github.com/TKrT0/pacspace.git
cd pacspace
cargo build --release --locked
install -Dm755 target/release/pacspace ~/.local/bin/pacspace
```

### En Arch Linux con `PKGBUILD`
```bash
git clone https://github.com/TKrT0/pacspace.git
cd pacspace
makepkg -si
```

## Uso

```bash
# Abrir la TUI interactiva
pacspace

# Sobrescribir tema al iniciar (mocha | tokyo | nord)
pacspace --theme tokyo

# Resumen rápido en consola (con colores ANSI)
pacspace --status

# Simular limpieza segura de Paru sin borrar archivos
pacspace --dry-run

# Limpieza segura no interactiva de Paru (usada por el timer semanal)
pacspace --auto-paru
```

## Atajos de teclado

| Tecla | Acción |
| --- | --- |
| `1`–`6` / `Tab` / `Shift+Tab` | Cambiar de pestaña (también clic de ratón) |
| `↑`/`↓` o `j`/`k` | Mover selección (también clic en filas y rueda del ratón) |
| `Enter` | Abrir categoría / ejecutar acción / alternar automatización |
| `c` | Limpieza rápida segura desde Resumen (Paru + Pacman) |
| `a` | En Paru: limpiar artefactos + repos desinstalados (asíncrono) |
| `Space` / `d` | Marcar elementos y eliminar marcados |
| `x` | En Paru: vaciar toda `~/.cache/paru/clone` |
| `/` · `s` | Buscar en vivo · cambiar orden (Paru y `~/.cache`) |
| `n` | En `~/.cache`: abrir `ncdu` |
| `t` | Cambiar y guardar tema (`Mocha` / `Tokyo` / `Nord`) |
| `r` | Re-escanear sistema en paralelo |
| `?` / `q` | Ayuda / Salir |

## Licencia

[MIT](LICENSE)
