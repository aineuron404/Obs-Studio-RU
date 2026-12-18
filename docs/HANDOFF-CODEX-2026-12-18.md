# Handoff para Codex · OBS Android (18 de diciembre de 2026)

> **Registro histórico.** Consultá el [informe para Gemini](HANDOFF-GEMINI-2026-12-18.md) para la instalación más reciente y los resultados de la prueba posterior. Las [verificaciones de reproducción y paneles](VERIFICACION-MULTIMEDIA-2026-12-18.md) corresponden a los parches 0050 y 0051.

## Encargo resumido para pegar en Codex

> Continuá el trabajo local de OBS Android en Windows (`%USERPROFILE%\Downloads\obs port`). Leé primero este documento (`docs/HANDOFF-CODEX-2026-12-18.md`) y `docs/PLAN-GEMINI-NEON-2026-12-18.md`. En la sesión anterior se completaron la optimización térmica completa (ByteBuffer `AMediaCodec` + Zero-Copy `AMediaCodec → AImageReader / AHardwareBuffer → EGLImageKHR → GL_TEXTURE_EXTERNAL_OES`, Gecko a 30 Hz, pausa en segundo plano en Flutter y Qt), la corrección del bug de fuentes multimedia congeladas tras el fotograma 0, y la corrección de proporción del lienzo general vertical (`1080×1920`) en Flutter. Todo está compilado, verificado en pruebas aisladas de 180 s y 600 s, sincronizado en parches (`0048` y `0049`, `49` parches / `171` entradas sin drift) e instalado en `org.obsandroid.port` con aprobación del usuario. Revisá la sección de pendientes (casos borde de rotación OES, preview vertical con `close_when_inactive`, verificación de teclado/emisión Qt y posibles ahorros adicionales en Flutter/audio) antes de tocar código. Respetá las reglas de seguridad (pruebas solo en `org.obsandroid.port.egmtest`, sin `git reset --hard`, sin `git clean`, sin `push` y sin sobrescribir la APK de referencia).

---

## 1. Estado actual del workspace y del dispositivo

- **Workspace**: `%USERPROFILE%\Downloads\obs port` (Windows PowerShell 5.1, rama `main`).
- **Dispositivo físico de pruebas**. Samsung SM-S931B (ARM64). Elegir un solo transporte en `adb devices -l` y usar `adb -s $serial` en cada comando.
- **Aplicación principal instalada (`org.obsandroid.port`)**:
  - Actualizada in-place con aprobación explícita del usuario a la build **Zero-Copy OES** (`OBS-Android-Estudio-Vertical-Thermal-OES-20261218-arm64.apk`).
  - Se verificaron 14 archivos de configuración comparando las huellas SHA-256 antes y después de la instalación.
  - `org.obsandroid.port.egmtest` fue desinstalada y `adb -s $serial reverse --list` quedó vacío.
- **APKs en `out/artifacts/` (18/12/2026)**:

| Archivo | Propósito / Paquete | Tamaño | SHA-256 |
|---|---|---:|---|
| `OBS-Android-Estudio-Vertical-20261218-arm64.apk` | **Referencia original (NO sobrescribir ni borrar)** (`org.obsandroid.port`) | 263.968.399 B | `8F3490F06A7804E438F594D695962B3389A46B4B9EC7AA1CF2DBD7E00BA6A1E8` |
| `OBS-Android-Estudio-Vertical-Thermal-20261218-arm64.apk` | Hito intermedio: ByteBuffer `AMediaCodec` + fix BSF + fix lienzo vertical Flutter (`org.obsandroid.port`) | 273.041.353 B | `75A0F0E163E051A85E835AA745B139EA3C623318B05D8E18BD19898C99C9C950` |
| `OBS-Android-Estudio-Vertical-Thermal-OES-20261218-arm64.apk` | **Última build instalada en el teléfono**: Zero-Copy OES + recorte exacto Codec2 + mejoras anteriores (`org.obsandroid.port`) | 223.497.432 B | `107329B8FD4EAE9EB52EDCD883A9601E90E69A5E6FE95B3B65130300FBF80D03` |
| `OBS-Android-Thermal-OES-egmtest-20261218-arm64.apk` | Variante aislada usada en los benchmarks OES (`org.obsandroid.port.egmtest`) | 223.497.412 B | `0634590AEA906B52D7FE727F9279FCBEE65169E00790552B3D664A3EAC21B364` |
| `OBS-Android-Thermal-Opt-egmtest-20261218-arm64.apk` | Variante aislada previa (ByteBuffer, `org.obsandroid.port.egmtest`) | 263.981.771 B | `161669E49132B0A6874FC6067418681E6CF600530B25EE3644CA007BD2DD38E6` |

- **Estado de parches OBS (`out/src/obs-studio`)**:
  - `python scripts/verify-patch-manifest.py --local-source upstream/obs-studio --check-local-tree out/src/obs-studio` → **`Verified 49 OBS patches and 171 manifest entries.`** (0 drift).
- **Nota de entorno Windows / Gradle**:
  - El JDK por defecto del sistema es Java 25, incompatible con Gradle 8.13 (`FAILURE: 25.0.2`). Para compilar Gradle usar siempre `$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"`.
  - `cmake.exe` no está en `PATH`; usar `$env:LOCALAPPDATA\Android\Sdk\cmake\3.22.1\bin\cmake.exe` contra el directorio de build `out/libobs-arm64`.
  - En PowerShell 5.1 evitar `python -c` con comillas anidadas o redirección `>` de binarios (convierte stdout binario a UTF-16LE).

---

## 2. Qué se implementó y corrigió en esta sesión

### 2.1. Fix de proporción del lienzo general vertical en Flutter (`1080×1920`)
- **Problema reportado por el usuario**: al cambiar el lienzo general (`baseW × baseH`) a vertical (`1080×1920`) en Flutter (no el plugin vertical 9:16), todas las escenas y recursos se veían aplastados ~3,16× horizontalmente.
- **Causa raíz**: `obs-session.cpp` (`draw_external_program`) y `obs-flutter-engine.cpp` (`draw_flutter_studio_preview`) hacían pillarbox de `baseW×baseH` dentro de un `SurfaceTexture` fijo horizontal (`1280×720` / `960×540`), y el widget `Texture` de Flutter estiraba ese buffer dentro de un `AspectRatio(baseW / baseH)`.
- **Cambios**:
  - `flutter_ui/lib/main.dart`: se agregó `previewTextureSizeForCanvas(baseW, baseH, maxEdge: ...)` (devuelve `720×1280` / `540×960` cuando el lienzo general es vertical), detach/re-attach seguro al cambiar `baseW×baseH` en caliente, y altura proporcional para la tarjeta de vista previa vertical (`LayoutBuilder`, tope `34 %` de pantalla).
  - `flutter_ui/test/preview_aspect_test.dart`: pruebas unitarias añadidas.
  - **Validación**: `dart analyze lib test` sin advertencias y `flutter test --no-pub -r expanded` (`25/25` OK). El AAR `flutter_release:1.0` ya quedó recompilado e integrado en la APK.

### 2.2. Harness reproducible de telemetría y benchmarks térmicos aislados
- `android/app/src/debug/java/org/obsandroid/port/ThermalTelemetryReceiver.java` y registro en `android/app/src/debug/AndroidManifest.xml`: receptor solo en build debug/regression que muestrea cada 2 s métricas compactas de OBS (`flutterGetStateCompact()`, `vertical.stats`) y permite iniciar/detener ambas salidas loopback (`start_both` / `stop_both`) sin exponer secretos ni configuración completa.
- `scripts/test-thermal-dual-output.py`: ejecuta pruebas reproducibles en `org.obsandroid.port.egmtest` con receptores FFmpeg locales `127.0.0.1` (`-f framecrc`, sin grabar medios), servidor local de chat animado (`--chat-port`), muestreo HAL real de `dumpsys thermalservice` / `dumpsys battery` cada 5 s, desglose de hilos por proceso/TID y corte térmico de seguridad.

### 2.3. Optimización térmica Fase 1: HW Decode `AMediaCodec` (ByteBuffer) + Gecko 30 Hz + reposo + Qt foreground
- `patches/obs-studio/0048-android-mediacodec-media-playback.patch` (sobre `shared/media-playback/media-playback/{decode.h,decode.c,media.c}`):
  - Decodificación HW NDK `AMediaCodec` para H.264/HEVC 8-bit 4:2:0 con conversión AVCC/HVCC → Annex-B (`h264_mp4toannexb` / `hevc_mp4toannexb`), `AMEDIAFORMAT_KEY_FRAME_RATE`, fallback automático a FFmpeg SW ante formatos no soportados o atascos (`>45` paquetes sin salida) y pausa en segundo plano para archivos locales en bucle cuando la app está oculta y sin salidas activas.
  - **Fix crítico del bug de video estático tras fotograma 0**: `av_bsf_send_packet(bsf, d->pkt)` vacía `d->pkt` (`size = 0`), lo que devolvía `0` a `mp_decode_next`, activaba `d->eof = true` y causaba EOS prematuro (`buffers after EOS ignored (33333 us)`). Se corrigió guardando `orig_pkt_size` y pasando una copia referenciada con `av_packet_ref(d->android_bsf_pkt, d->pkt)`. Además, en `mp_decode_flush` se recrea limpiamente `AMediaCodec` + `AVBSFContext` cuando `d->android_mc_used == true` (evitando atascos al reiniciar bucles de 30 s).
- `android/app/src/main/java/org/obsandroid/port/CustomBrowserDockManager.java`: fija `layout.frame_rate = 30` en GeckoView y agrega `hasVisibleDock()` sin bloqueos.
- `android/app/src/main/java/org/obsandroid/port/QtObsActivity.java`: agrega llamadas a `NativeBridge.setAppForeground(true/false)` en `onResume()` / `onPause()` para que el modo reposo funcione también en Qt.

### 2.4. Optimización térmica Fase 2: Zero-Copy `AMediaCodec → AImageReader (AHardwareBuffer) → EGLImageKHR → GL_TEXTURE_EXTERNAL_OES`
- `patches/obs-studio/0049-android-mediacodec-zero-copy-oes.patch` + `android/source-manifest.json` (`49` parches OBS, `171` entradas):
  - **`libobs/obs.h` y `libobs/obs-source.c`**: exporta en Android `obs_source_get_async_width`, `obs_source_get_async_height` y `obs_source_render_async_video_default` para que `ffmpeg_source` delegue sin cambios cualquier fuente no-OES (stingers, track mattes, `linear_alpha`, WebM/VP9, fallback SW).
  - **`shared/media-playback/CMakeLists.txt` y `media-playback/{media-playback.h,media.h,decode.h,decode.c,media.c}`**:
    - Enlaza `mediandk` y `android`.
    - Estructura ref-counted `mp_android_reader_ref` + `mp_android_oes_frame` con `atomic_int` que garantiza que `AImage_delete` siempre corre **antes** de `AImageReader_delete` en bucles, seeks y cierre.
    - Jerarquía automática de 3 niveles:
      1. **Tier 1 (Zero-Copy OES)**: `AImageReader_newWithUsage(w, h, AIMAGE_FORMAT_PRIVATE, AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE, 5, &reader)` + `AMediaCodec_configure(..., win, NULL, 0)` (sin forzar `COLOR_FormatYUV420SemiPlanar`). Entrega `AHardwareBuffer` vía callback `v_oes_cb` en `mp_media_next_video` al timestamp exacto de `mp_media_sleep` con cero copia en CPU.
      2. **Tier 2**: ByteBuffer NV12 `AMediaCodec`.
      3. **Tier 3**: FFmpeg SW.
    - **Recorte exacto Codec2 (`1920×1080` y `1080×1920`)**: en `android_mc_update_format` lee `AMediaFormat_getRect(fmt, AMEDIAFORMAT_KEY_DISPLAY_CROP, &cl, &ct, &cr, &cb)` (Codec2 en NDK API 28+ no usa las 4 claves `crop-*` int32), con respaldo a `crop-left/top/right/bottom` y a `stream->codecpar->width/height`, recortando limpiamente los 8 px de relleno macroblock (`1920×1088 → 1920×1080`, `1088×1920 → 1080×1920`).
  - **`plugins/obs-ffmpeg/cmake/android.cmake` y `plugins/obs-ffmpeg/obs-ffmpeg-source.c`**:
    - Enlaza `EGL`, `GLESv3`, `android`.
    - Añade `OBS_SOURCE_CUSTOM_DRAW`, `.get_width`, `.get_height` y `.video_render` en `#ifdef __ANDROID__`.
    - Runtime GLES3 por `EGLContext` (recrea shader/FBO/tex al cambiar entre Flutter y Qt) que hace un único blit GPU por nuevo fotograma decodificado (`eglCreateImageKHR(EGL_NATIVE_BUFFER_ANDROID)` transitorio → `glEGLImageTargetTexture2DOES` → fullscreen triangle con `u_uv_rect` → `s->oes_tex` `GS_RGBA` → `eglDestroyImageKHR`).
    - El `EGLImageKHR` transitorio evita metadatos UBWC obsoletos en Qualcomm Adreno y evita clavar slots del `BufferQueue`; retener 1 `s->oes_cur` hasta el siguiente blit elimina tearing sin usar `glFinish()`.
    - Luego `gs_draw_sprite(s->oes_tex)` participa normalmente en transformaciones, transiciones, filtros, sRGB y doble lienzo.
- **Binarios compilados y sincronizados**: `out/libobs-arm64/libobs/libobs.so` y `out/libobs-arm64/plugins/obs-ffmpeg/libobs-ffmpeg.so` están copiados en `out/android/jniLibs/arm64-v8a/`.

---

## 3. Benchmarks medidos (doble salida H `1080p30 6000 kbps` + V `720p30 3500 kbps`)

Todas las corridas de ByteBuffer (`out/thermal-session-20261218-retest/`) y Zero-Copy OES (`out/thermal-session-20261218-oes/`) se hicieron con `org.obsandroid.port` detenido (`orig_main = 0.0 %`) y reproducción real verificada a 30 FPS continuos en ambos lienzos.

### 3.1. Ensayo de **180 s con chat animado** (Gecko visible)
| Métrica | SW Base (`trial-C`) | ByteBuffer `AMediaCodec` (`D2-real`) | **Zero-Copy OES (`D2-oes`)** | Delta OES vs ByteBuffer |
|---|---:|---:|---:|---:|
| `test_main` CPU avg | `150,47 %` | `90,81 %` | **`88,34 %`** *(estable `73–86 %`)* | `-2,5 pts` (`-41,3 %` vs SW) |
| `test_gecko` CPU avg | `34,24 %` | `36,71 %` | **`30,02 %`** | `-6,7 pts` |
| `render_ms` avg / pico | `6,04 / 7,78 ms` | `4,22 / 5,48 ms` | **`2,27 / 3,22 ms`** | **`-46,2 %` avg / `-41,2 %` pico** |
| RAM `test_main` RSS avg | `716,5 MB` | `465,5 MB` | **`315,9 MB`** | **`-149,6 MB` (`-32,1 %`)** |
| BAT / SKIN / AP delta | `+2,3 / +2,2 / +4,0 °C` | `+1,3 / +1,1 / +1,9 °C` | **`+1,4 / +1,1 / +0,1 °C`** | AP `44,5 → 44,6 °C` |
| `thermal_peak` | `1` | `2` | **`0`** | Sin throttling |
| RTMP H / V / Drops | `30 FPS`, `0` | `30 FPS`, `0` | **`30,0 FPS`, `0` drops**, `max_gap 34 ms` | `20` inicios/ciclos OES, `0` errores |

### 3.2. Ensayo de **600 s (10 min) con panel Facebook**
| Métrica | SW Base *(ref.)* | ByteBuffer `AMediaCodec` (`E-real`) | **Zero-Copy OES (`E-oes`)** | Delta OES vs ByteBuffer |
|---|---:|---:|---:|---:|
| `test_main` CPU avg | `~133 %` | `86,64 %` | **`68,02 %`** *(estable `65–71 %`)* | **`-18,62 pts` (`-21,5 %`; `-48,9 %` vs SW)** |
| `test_gecko` CPU avg | — | `0,53 %` | **`1,18 %`** | ~1 % |
| `render_ms` avg / pico | `>6 ms` | `7,52 / 9,84 ms` | **`3,19 / 4,96 ms`** | **`-57,6 %` avg / `-49,6 %` pico** |
| RAM `test_main` RSS avg | `~730 MB` | `454,7 MB` | **`249,6 MB`** | **`-205,1 MB` (`-45,1 %`)** |
| AP SoC avg / pico / fin | — | `47,14 / 50,7 / 46,6 °C` | **`44,62 / 46,8 / 44,7 °C`** | **`-2,52 °C` avg / `-3,9 °C` pico** |
| SKIN avg / pico | — | `41,51 / 42,3 °C` | **`40,14 / 40,7 °C`** | **`-1,37 °C` avg / `-1,6 °C` pico** |
| BAT avg / pico | — | `41,84 / 42,4 °C` | **`40,24 / 40,7 °C`** | **`-1,60 °C` avg / `-1,7 °C` pico** |
| `thermal_peak` | — | `2` | **`1`** | Sin throttling moderado |
| RTMP H / V (`1800/min × 10`) | — | `18054 H / 18061 V`, `0` drops | **`18051 H / 18063 V`, `0` drops** | `30,0 FPS`, `max_gap 34,0 ms` |

### 3.3. Perfil de hilos en `t=590 s` (600 s Facebook, `trial-E-600s-facebook-oes/threads.txt`)
- `JNISurfaceTextu` (`obs_graphics_thread`): **`18,6 % → 7,3 %`** (`-60,8 %`).
- `mp_media_thread` (×2 decodificadores activos H + V): **`11,2 % (5,6 + 5,6) → 4,0 % (2,0 + 2,0)`** (`-64,3 %`).
- Encoders HW (`Thread-7` 5,1 % + `Thread-5` 3,8 % + `NDK MediaCodec_` ×2 6,5 %): `~15,4 %`.
- Flutter UI (`1.raster` 6,1 % + `1.raster` 1,2 % + `AndroidUI` 2,6 % + `OBS-FlutterCore` 2,0 %): `~11,9 %`.
- `audio-io: audio`: `4,7 %`.
- `rtmp-stream: se`: `~2,0 %`.
- Contadores de salud logcat en 600 s: **`48` ciclos `ZERO-COPY OES active`**, **`0` `buffers after EOS ignored`**, **`0` `audio is lagging`**, **`0` `falling back to SW`**.

### 3.4. Verificaciones visuales y de regresión completadas
- **Visual H (`1920×1080`) y V (`1080×1920`)**: orientación correcta (sin inversión vertical), recorte exacto sin franjas verdes/negras, colores BT.709 fieles, movimiento fluido en bucles de 30 s, moscas y transición `Desvanecimiento` correctas.
- Se verificaron escenas vinculadas y el modo Estudio con tres escenas horizontales y sus cambios verticales.
- **Reposo en segundo plano**: **`4,42 %`** CPU en `egmtest`.
- **Cambio Flutter → Qt (`QtObsActivity`)**: ambos videos (`1920×1080` y `1080×1920`) renderizaron en Zero-Copy OES tras el cambio de `EGLContext` sin errores ni cierres.
- En la app principal se comprobó el arranque de las dos fuentes multimedia en OES, una de 1920 × 1080 y otra de 1080 × 1920.

---

## 4. Pendientes y próximos pasos recomendados para Codex

### Prioridad alta (calidad / casos borde / regresiones pendientes del plan)
1. **Metadatos de rotación en videos grabados con cámara de teléfono (`rotation-degrees` / `AV_PKT_DATA_DISPLAYMATRIX`)**:
   - Actualmente `decode.c` / `obs-ffmpeg-source.c` asumen `rotation = 0` en el blit OES (`u_uv_rect` sin matriz de rotación). Si el usuario agrega un `.mp4` grabado vertical con un celular que almacena `1920×1080` + metadato `rotation = 90°/270°`, conviene leer `AMEDIAFORMAT_KEY_ROTATION` (`"rotation-degrees"`) o `av_display_rotation_get` en `decode.c` y aplicar la rotación (o caer a `obs-ffmpeg`/SW o rotar UV en `kFfOesVS` intercambiando `out_w`/`out_h`).
2. **Pruebas manuales/automatizadas de teclado en panel Gecko y arranque de emisión desde Qt**:
   - Quedaron pendientes de re-verificar tras los cambios de `CustomBrowserDockManager.java` y `QtObsActivity.java`: foco y escritura en campos de formulario ficticios dentro del dock Gecko, y verificar que empezar emisión desde Qt no desplaza la disposición de paneles.
3. **Casos borde de Zero-Copy OES**:
   - Verificar explícitamente con fuentes reales: filtros sobre fuente multimedia (Corrección de color, Chroma Key, Recorte), stinger con canal alfa (WebM VP9 / MOV con `is_stinger`/`is_linear_alpha` → debe seguir cayendo a ruta async normal), `seek` manual con barra de tiempo, y streams de red RTSP/RTMP.
4. **Hallazgo técnico en vista previa 9:16 sin emisión vertical activa**:
   - `attach_studio_surface()` en `android/app/src/main/cpp/obs-flutter-engine.cpp:3148` solo llama `obs_source_inc_showing(g_editor_source)` (no `obs_source_inc_active`). Por eso, al abrir `Ver salida 9:16` cuando **no** se está emitiendo en vertical, una escena vertical cuya fuente multimedia tenga `close_when_inactive = true` o `restart_on_activate = true` aparece negra aunque la mosca/overlay sí se dibuje; en cuanto inicia la emisión vertical (`android-multistream.cpp:1107` llama `obs_source_inc_active`), el video aparece normal. Evaluar si el editor/preview 9:16 debe activar temporalmente la fuente o pre-cargar un fotograma.

### Prioridad media (siguientes focos si se busca reducir más de `68 %` CPU)
Según el perfil `t=590 s`, los decodificadores y el render ya no son el cuello de botella principal (`mp_media_thread` = `4,0 %`, `obs_graphics_thread` = `7,3 %`). Lo que queda arriba es:
1. **Flutter UI (`1.raster` + `AndroidUI` + `RenderThread`: `~12 %` en Facebook, `~22 %` con chat)**: revisar si la vista previa Flutter y los vúmetros fuerzan 60/120 Hz de refresco en pantalla cuando OBS entrega a 30 FPS.
2. **Gecko bajo chat continuo (`30,0 %` en 180 s)**: el proceso `:gpu` (`Renderer` `14,2 %`) + `:tab` (`5,0 %`) siguen siendo el mayor costo con chat muy activo; revisar si el tamaño de superficie del dock o `will-change`/animaciones CSS se pueden acotar sin romper interactividad.
3. **`audio-io: audio` (`4,7 %`)**: confirmar con perfil si el coste viene de mezcla/resampling de pistas inactivas o de `android-audio-simd.cpp` (ARM NEON).
4. **Higiene de Git / scripts de build**:
   - Hay numerosos archivos modificados/sin seguimiento acumulados en la rama `main` (ver `git status --short`). **No hacer `git reset --hard`, `git clean` ni `git push`**; si el usuario pide preparar commit o PR, revisar primero qué archivos pertenecen a cada cambio y verificar `scripts/build-libobs.ps1` / `scripts/build-apk.ps1` para que apliquen los 49 parches de extremo a extremo.

---

## 5. Mapa rápido de archivos modificados/nuevos en esta sesión

- **Parches y manifiesto OBS**:
  - `patches/obs-studio/0048-android-mediacodec-media-playback.patch`
  - `patches/obs-studio/0049-android-mediacodec-zero-copy-oes.patch`
  - `android/source-manifest.json`
  - Árbol generado sincronizado: `out/src/obs-studio/{libobs/{obs.h,obs-source.c},plugins/obs-ffmpeg/{cmake/android.cmake,obs-ffmpeg-source.c},shared/media-playback/{CMakeLists.txt,media-playback/{media-playback.h,media.h,decode.h,decode.c,media.c}}}`
- **Android Java / Debug**:
  - `android/app/src/main/java/org/obsandroid/port/CustomBrowserDockManager.java`
  - `android/app/src/main/java/org/obsandroid/port/QtObsActivity.java`
  - `android/app/src/debug/java/org/obsandroid/port/ThermalTelemetryReceiver.java`
  - `android/app/src/debug/AndroidManifest.xml`
- **Flutter**:
  - `flutter_ui/lib/main.dart`
  - `flutter_ui/test/preview_aspect_test.dart`
- **Scripts y evidencia de pruebas**:
  - `scripts/test-thermal-dual-output.py`
  - `out/thermal-session-20261218/` (baseline SW)
  - `out/thermal-session-20261218-retest/` (ByteBuffer `AMediaCodec` real)
  - `out/thermal-session-20261218-oes/` (Zero-Copy OES + digests antes/después)

---

## 6. Comandos verificados en PowerShell 5.1

```powershell
# Ejecutar desde la raíz del repositorio.
adb devices -l
$serial = Read-Host 'Transporte ADB del Samsung'

# 1) Recompilar libobs + obs-ffmpeg (ARM64) y sincronizar jniLibs
$cmake = "$env:LOCALAPPDATA\Android\Sdk\cmake\3.22.1\bin\cmake.exe"
& $cmake --build "out/libobs-arm64" --target libobs obs-ffmpeg --parallel
Copy-Item "out/libobs-arm64/libobs/libobs.so" "out/android/jniLibs/arm64-v8a/libobs.so" -Force
Copy-Item "out/libobs-arm64/plugins/obs-ffmpeg/libobs-ffmpeg.so" "out/android/jniLibs/arm64-v8a/libobs-ffmpeg.so" -Force

# 2) Verificar los 49 parches OBS y 171 entradas del manifiesto (0 drift)
python scripts/verify-patch-manifest.py --local-source upstream/obs-studio --check-local-tree out/src/obs-studio

# 3) Pruebas y análisis de Flutter
Push-Location flutter_ui
dart analyze lib test
flutter test --no-pub -r expanded
Pop-Location

# 4) Compilar APK aislada de pruebas (org.obsandroid.port.egmtest)
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
Push-Location android
.\gradlew.bat :app:assembleDebug -PegmRegressionApp=true
Pop-Location

# 5) Compilar APK principal (org.obsandroid.port) — instalar SOLO si el usuario lo pide
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
Push-Location android
.\gradlew.bat :app:assembleDebug
Pop-Location

# 6) Benchmark térmico aislado de 180 s (chat) o 600 s (Facebook) sobre egmtest
python scripts/test-thermal-dual-output.py --serial $serial --seconds 180 `
  --h-port 19753 --v-port 19754 --chat-port 19755 --tap-after-ready 964,1256 `
  --auto-start-streams --output-dir "out/thermal-session-20261218-next/trial-chat"
```
