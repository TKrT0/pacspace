# ◆ pacspace

TUI rápida y ligera escrita en **Rust** (`ratatui` + `crossterm`) para inspeccionar, limpiar y automatizar el espacio ocupado por **pacman**, **paru (AUR)**, paquetes huérfanos, **systemd journal** y `~/.cache` en Arch Linux.

## Características

- **Dashboard visual**: barra de disco (`LineGauge`), barra apilada de distribución de cachés y gráfico horizontal (`BarChart`) por categoría.
- **Escaneo paralelo en segundo plano**: analiza `/var/cache/pacman/pkg`, `~/.cache/paru/clone`, huérfanos, journal y `~/.cache` simultáneamente con hilos nativos y spinner animado.
- **Inspector Master/Detail para Paru (AUR)**:
  - Identifica paquetes instalados vs. desinstalados y calcula exactamente cuánto ocupan los artefactos de compilación (`.deb`, `.pkg.tar.zst`, `src/`, `pkg/`).
  - Muestra los archivos más pesados de cada repositorio antes de limpiar.
  - Limpieza segura (`git clean -fx` + `src/` y `pkg/` + repos desinstalados) sin perder tus clones ni tus paquetes instalados.
- **Gestión completa de Pacman (`paccache`)**:
  - Políticas `k=2` (recomendado), `k=1`, `k=0` y vista previa `dry-run`.
  - Gráfico comparativo de ahorro por política + top 20 paquetes más pesados en caché.
- **Explorador de `~/.cache`**: barras proporcionales, inspección previa del contenido interno, borrado selectivo e integración con `ncdu`.
- **Automatización desde la TUI** (pestaña `6 Auto`):
  - `CleanAfter` en `~/.config/paru/paru.conf` (sin `sudo`).
  - Timer semanal de usuario `pacspace-paru-clean.timer` (sin `sudo`).
  - `paccache.timer` de systemd con `PACCACHE_ARGS="-k 2"` (`sudo`).
  - Hook post-transacción `/etc/pacman.d/hooks/paccache-clean.hook` (`sudo`).
- **Ergonomía moderna**: soporte de ratón (clic en pestañas + rueda), búsqueda en vivo (`/`), ordenamiento (`s`), 3 temas incluidos (**Catppuccin Mocha**, **Tokyo Night**, **Nord** con `t`), ayuda contextual (`?`) y modo CLI (`--status`, `--dry-run`, `--auto-paru`).

## Requisitos

- Arch Linux (o derivada con `pacman`)
- `pacman-contrib` (provee `paccache`)
- `paru` (opcional, para la pestaña AUR)
- `ncdu` (opcional, para abrir el explorador interactivo desde `~/.cache`)
- Toolchain de Rust (`cargo`) para compilar desde fuente

## Instalación

```bash
git clone https://github.com/TKrT0/pacspace.git
cd pacspace
cargo build --release
install -Dm755 target/release/pacspace ~/.local/bin/pacspace
```

## Uso

```bash
# Abrir la TUI interactiva
pacspace

# Iniciar con otro tema (mocha | tokyo | nord)
pacspace --theme tokyo

# Ver resumen rápido en consola
pacspace --status

# Simular limpieza segura de Paru sin borrar nada
pacspace --dry-run

# Limpieza segura no interactiva de Paru (usada por el timer semanal)
pacspace --auto-paru
```

## Atajos de teclado

| Tecla | Acción |
| --- | --- |
| `1`–`6` / `Tab` / `Shift+Tab` | Cambiar de pestaña (o clic con ratón) |
| `↑`/`↓` o `j`/`k` | Mover selección (o rueda del ratón) |
| `Enter` | Abrir categoría / ejecutar acción / alternar automatización |
| `c` | Limpieza rápida segura desde Resumen (Paru + Pacman `k=2`) |
| `a` | En Paru: limpiar artefactos sin rastrear + repos desinstalados |
| `Space` / `d` | Marcar elementos y eliminar marcados |
| `x` | En Paru: vaciar toda `~/.cache/paru/clone` |
| `/` · `s` | Buscar en vivo · cambiar criterio de orden (Paru y `~/.cache`) |
| `n` | En `~/.cache`: abrir `ncdu` |
| `t` | Cambiar tema (`Mocha` / `Tokyo` / `Nord`) |
| `r` | Re-escanear sistema en paralelo |
| `?` / `q` | Ayuda / Salir |

## Licencia

[MIT](LICENSE)
