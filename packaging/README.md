# Instalar Cruor en Linux (x86_64)

Cruor es **pre-alpha**: muchas páginas se ven mal o no cargan. No lo uses para
navegación sensible.

## Desde un binario ya compilado

```sh
tools/install.sh ruta/al/cruor      # en ~/.local, sin sudo
tools/uninstall.sh                  # conserva ~/.cruor-data
```

El tarball de una release trae `cruor`, `libwgpu_native.so` y estos scripts:
`tools/install.sh cruor`. Se instalan `cruor` (CLI), `cruor-gui` (ventana), la
entrada de escritorio (`text/html`, `http`, `https`), icono, metainfo y
licencias. No se cambia el navegador predeterminado; para hacerlo tú:
`xdg-settings set default-web-browser com.github.juanpimg.Cruor.desktop`.

## Requisitos en ejecución

Comprobados con `ldd`: glibc, libgcc, libwayland-client, libxkbcommon, libxcb
(con xcb-randr), HarfBuzz, Fontconfig, FreeType y `libwgpu_native.so` (incluida,
versión en `linux/wgpu-native.pin`). La ventana carga además Vulkan en ejecución
(cargador y driver), y hacen falta fuentes Liberation, DejaVu o Noto.

| Distro | Paquetes |
|---|---|
| Arch | `harfbuzz fontconfig freetype2 wayland libxkbcommon libxcb vulkan-icd-loader ttf-liberation` |
| Debian/Ubuntu | `libharfbuzz0b libfontconfig1 libfreetype6 libwayland-client0 libxkbcommon0 libxcb1 libxcb-randr0 libvulkan1 fonts-liberation` |

La glibc debe ser igual o más nueva que la de la máquina que compiló el binario.

## Compilar

```sh
cd blood
BLOOD_CC="$PWD/../packaging/linux/blood-cc-wrap.sh" CRUOR_RPATH='$ORIGIN' tools/blood1 build -o out
```

El wrapper usa `clang-19` (cambiable con `CRUOR_CLANG`). Sin `CRUOR_RPATH`, el
binario queda enlazado a la carpeta del repositorio.

## Limitaciones

- Solo x86_64.
- Un binario sin `RUNPATH=$ORIGIN` se instala, pero sigue cargando la
  biblioteca de su ruta de compilación (`install.sh` avisa).
- No hay instancia única: cada enlace abre otra ventana, y abrir una URL no
  restaura la sesión guardada.
- `aur/` y `flatpak/` dependen de una release publicada.
