# Player

Un reproductor de video minimalista y de alto rendimiento construido en **Rust**, con interfaz gráfica mediante **FLTK** y decodificación/reproducción multimedia mediante **GStreamer**.

## Capturas de pantalla

![Reproductor en funcionamiento](assets/img/img1.png)

![Pantalla completa](assets/img/img2.png)

---

## ¿Para qué sirve?

Player es un reproductor de video local para Windows. Permite abrir y reproducir archivos de video (MP4, MKV y cualquier formato soportado por GStreamer/libav), con una interfaz limpia, barra de título personalizada sin bordes y controles de reproducción completos.

---

## ¿Por qué FLTK?

[FLTK](https://www.fltk.org/) (Fast Light Toolkit) es una biblioteca GUI ligera y multiplataforma con bindings para Rust (`fltk-rs`). Se eligió por:

- **Tamaño mínimo del binario**: no arrastra runtimes pesados como Qt o GTK.
- **Renderizado propio**: dibuja sus widgets directamente sin depender del subsistema nativo, lo que permite el diseño oscuro personalizado y la barra de título sin bordes.
- **Integración sencilla con Rust**: la crate `fltk` expone toda la API de forma idiomática y permite manejar eventos, redimensionado e imágenes RGB directamente desde código Rust.
- **Loop de eventos liviano**: compatible con `app::awake()` para notificar al hilo principal desde hilos secundarios sin bloqueos.

---

## ¿Por qué GStreamer?

[GStreamer](https://gstreamer.freedesktop.org/) es un framework multimedia modular que maneja la decodificación, sincronización de audio/video y la gestión de pipelines. Se eligió por:

- **Soporte de formatos**: a través de `gstlibav` (FFmpeg) soporta prácticamente cualquier codec moderno (H.264, H.265, AV1, VP9, AAC, AC3, etc.).
- **Pipeline `playbin`**: un único elemento de alto nivel que gestiona automáticamente la demultiplexación, decodificación y reproducción.
- **`AppSink` para video**: permite extraer frames de video como buffers RGB crudos que FLTK puede mostrar directamente como `RgbImage`.
- **Control granular**: seek con flush, control de volumen, consulta de posición y duración, todo desde la API de Rust (`gstreamer-rs`).
- **Preview de timeline**: una segunda instancia de `playbin` en modo `Paused` permite buscar y extraer frames de previsualización sin interrumpir la reproducción principal.

---

## Arquitectura de la aplicación

```
main.rs
  └── ui::run_app()          ← Hilo principal FLTK (UI)
        ├── gst_worker()     ← Hilo secundario: pipeline GStreamer principal
        │     AppSink RGB → ToUi::Frame → video_frame (FLTK)
        │     autoaudiosink → audio del sistema
        └── preview_worker() ← Hilo secundario: pipeline GStreamer de preview
              AppSink RGB → ToUi::Preview → preview_frame (FLTK)
```

**Comunicación entre hilos** vía `std::sync::mpsc`:

| Canal | Dirección | Mensajes |
|-------|-----------|----------|
| `ui_tx` | Worker → UI | `Frame`, `Preview`, `Progress`, `Status`, `Ended`, `Error` |
| `cmd_tx` | UI → Worker | `PlayPause`, `Volume`, `Seek`, `Stop` |
| `preview_tx` | UI → PreviewWorker | `f64` (segundos para previsualizar) |

---

## Funcionalidades

- Abrir archivos de video mediante dialogo de archivo nativo
- Reproducir y pausar con botón o ícono SVG
- Timeline seekable con indicador de tiempo actual / total
- **Preview al hover**: al pasar el cursor por la barra de tiempo se muestra una miniatura del frame en esa posición
- Control de volumen con slider (0× a 1.5×, soporta boost)
- Ventana sin bordes con barra de título personalizada, arrastre, minimizar, maximizar/restaurar y cerrar
- Reajuste completo del layout al redimensionar
- Icono en la barra de tareas forzado mediante `WS_EX_APPWINDOW` (Win32 API)
- Empaquetado en distribución portable mediante `package.bat`

---

## Dependencias para compilar

### Herramientas del sistema

| Herramienta | Versión mínima | Propósito |
|-------------|---------------|-----------|
| [Rust](https://rustup.rs/) | 1.85+ (edition 2024) | Compilador y Cargo |
| [MSVC Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) | VS 2019+ | Linker y CRT para el target MSVC |
| [CMake](https://cmake.org/download/) | 3.15+ | Requerido por `fltk-sys` para compilar FLTK desde fuente |
| [Git](https://git-scm.com/) | cualquiera | Cargo descarga dependencias vía git |
| [LLVM / libclang](https://releases.llvm.org/) | 14+ | Requerido por los bindings de GStreamer (`gstreamer-sys` usa `bindgen`) |
| [pkg-config](https://www.freedesktop.org/wiki/Software/pkg-config/) | — | Resolución de flags de GStreamer (se puede usar la versión incluida en GStreamer) |

### GStreamer

Descargar e instalar el **GStreamer Runtime + Development** para MSVC x86_64 desde:

👉 https://gstreamer.freedesktop.org/download/

Instalar en la ruta por defecto: `C:\Program Files\gstreamer\1.0\msvc_x86_64\`

Componentes necesarios al instalar (seleccionar "Complete" o asegurarse de incluir):
- Core runtime
- GStreamer Development files
- `gst-plugins-base`, `gst-plugins-good`, `gst-plugins-bad`
- `gst-libav` (FFmpeg integration)

### Variables de entorno para compilar

El archivo `.cargo/config.toml` ya las configura automáticamente para las rutas por defecto:

```toml
[env]
LIBCLANG_PATH            = "C:\\Program Files\\LLVM\\bin"
GSTREAMER_1_0_ROOT_MSVC_X86_64 = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64"
PKG_CONFIG_PATH          = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\pkgconfig"
PKG_CONFIG_LIBDIR        = "C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\lib\\pkgconfig"
```

Si instalaste GStreamer o LLVM en una ruta diferente, edita `.cargo/config.toml` en consecuencia.

---

## Cómo compilar y ejecutar

```bat
:: Debug (desarrollo)
cargo run

:: Release optimizado
cargo build --release
```

El ejecutable se genera en `target\release\Player.exe`.

> **Nota**: en modo debug los assets se buscan en `assets/` relativo al directorio de trabajo (raíz del proyecto). En release distribuido se usa `package.bat`.

---

## Cómo empaquetar para distribución

El script `package.bat` genera una carpeta `dist\Player\` portable con el ejecutable, todos los assets y las DLLs de GStreamer necesarias:

```bat
package.bat
```

La estructura resultante es:

```
dist\Player\
  Player.exe
  assets\
    icons\   ← SVGs de botones
    img\
  lib\
    gstreamer-1.0\   ← plugins GST
  gstreamer-1.0-0.dll
  glib-2.0-0.dll
  ... (demás DLLs runtime)
```

---

## Compilación para Windows 7+

El proyecto incluye soporte para el target `x86_64-win7-windows-msvc`. Para compilar para ese target:

```bat
cargo build --release --target x86_64-win7-windows-msvc
```

Requiere agregar el target con `rustup target add x86_64-win7-windows-msvc` (disponible en Rust nightly / custom target).

---

## Estructura del proyecto

```
Player/
├── Cargo.toml          ← Dependencias del proyecto
├── package.bat         ← Script de empaquetado para distribución
├── .cargo/
│   └── config.toml     ← Variables de entorno para compilación con GStreamer/LLVM
├── assets/
│   ├── icons/          ← Íconos SVG (play, pause, min, max, close, restore)
│   └── img/            ← Imágenes del README
└── src/
    ├── main.rs         ← Punto de entrada, configura GST_PLUGIN_PATH
    ├── ui.rs           ← Construcción de la UI FLTK, layout, eventos
    ├── video.rs        ← Workers de GStreamer (reproducción + preview)
    ├── types.rs        ← Tipos de mensajes entre hilos (ToUi, ToWorker)
    └── window_win.rs   ← Bindings Win32 (taskbar, maximize, minimize)
```

---

## Crates utilizadas

| Crate | Versión | Rol |
|-------|---------|-----|
| `fltk` | 1.5 | GUI: ventana, widgets, renderizado de frames RGB |
| `gstreamer` | 0.23 | Pipeline multimedia, bus de mensajes, seek |
| `gstreamer-app` | 0.23 | `AppSink` para extraer frames como buffers raw |
| `gstreamer-video` | 0.23 | `VideoInfo`, `VideoFrameRef`, extracción de planos RGB |
| `url` | 2.5 | Conversión de rutas de archivo a URIs `file://` para GStreamer |
