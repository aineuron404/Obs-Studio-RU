# Informe y Handoff para Gemini · OBS Android (18 de diciembre de 2026)

## Encargo resumido para continuar en Gemini

> Continuá el trabajo de OBS Android desde la rama `main` ya actualizada en GitHub. Leé primero este documento (`docs/HANDOFF-GEMINI-2026-12-18.md`) y [VERIFICACION-MULTIMEDIA-2026-12-18.md](VERIFICACION-MULTIMEDIA-2026-12-18.md). La serie de parches OBS llegó hasta `0051` (`51` parches y `171` entradas verificadas sin drift), la APK principal (`org.obsandroid.port`) quedó actualizada en el Samsung SM-S931B con Zero-Copy OES, rotación de medios verticales, vista previa 9:16 previa a emitir y soporte de alfa WebM VP8/VP9, y superó la prueba térmica de 10 minutos con doble salida simultánea y Facebook visible en **nivel térmico 0** (`56,73 %` CPU, `2,11 ms` render medio, `0` cuadros perdidos). Respetá las reglas de seguridad: probar siempre en `org.obsandroid.port.egmtest`, preservar la APK de referencia y las configuraciones del usuario, y no subir secretos, datos personales ni binarios de distribución restringida.

---

## 1. Resumen ejecutivo de lo completado (parches `0048`–`0051`)

### Trabajo acumulado del 18/12/2026
1. **Fase 1 y 2 — Decodificación HW y Zero-Copy OES (`0048` y `0049`)**:
   - `AMediaCodec → AImageReader (AHardwareBuffer) → EGLImageKHR → GL_TEXTURE_EXTERNAL_OES` en `shared/media-playback` y `plugins/obs-ffmpeg`, con recorte exacto Codec2 (`AMEDIAFORMAT_KEY_DISPLAY_CROP`), respaldo automático a ByteBuffer NV12 y FFmpeg SW, Gecko a 30 Hz, pausa en reposo en Flutter y Qt, y corrección de proporción del lienzo general vertical (`1080×1920`) en Flutter.
2. **Fase 3 — Rotación, vista previa 9:16 inactiva, pausa/búsqueda y alfa WebM (`0050` y `0051`)**:
   - **Parche `0050` (`0050-android-media-display-rotation-and-inactive-preview.patch`)**:
     - Lee la matriz de visualización de FFmpeg (`av_display_rotation_get` / `displaymatrix`) y aplica giros de `0°`, `90°`, `180°` y `270°` en el shader OES (`u_turns` en `kFfOesVS`, intercambiando `out_w`/`out_h`) y en las rutas asíncronas de OBS.
     - Permite que una vista auxiliar (como la vista previa 9:16 antes de iniciar la emisión vertical) muestre el primer fotograma de fuentes locales con `restart_on_activate` / `close_when_inactive` sin activar Programa ni iniciar audio, y libere el archivo al ocultarse.
     - Corrige la búsqueda (`seek`) con medios en pausa y el procesamiento de órdenes durante el reposo, además de preservar el contexto de la fuente en decodificación completa en caché.
   - **Parche `0051` (`0051-android-webm-alpha-fallback.patch`)**:
     - Conserva el canal alfa de 8 bits en WebM VP8/VP9 mediante la ruta nativa de FFmpeg (decodificando el bloque `BlockAdditional` ID 1 y emparejándolo vía `AV_CODEC_FLAG_COPY_OPAQUE`) cuando el build no incluye `libvpx`.
   - **Automatización de pruebas multimedia**: se añadieron `scripts/test-media-preview-device.py` y `android/app/src/debug/java/org/obsandroid/port/MediaPreviewReceiver.java`.

---

## 2. Estado del dispositivo, APK instalada y verificaciones

- **Dispositivo**: Samsung SM-S931B (ARM64). Elegir un solo transporte con `adb devices -l` y `adb -s $serial`.
- **Instalación principal (`org.obsandroid.port`)**:
  - Actualizada in-place con `out/artifacts/OBS-Android-Vertical-OES-Rotacion-20261218-arm64.apk`.
  - **SHA-256 verificado directamente en el dispositivo (`base.apk`)**: `7DBC3DAF0C72C0897C9F2E6AC71D2682E77A22B28F603EA7F8FEF7DDB5123077`.
  - Las 60 bibliotecas nativas de la variante de prueba coincidieron con las de la app principal.
  - Los **17 archivos de configuración** del usuario permanecieron idénticos antes y después de la instalación y las pruebas (respaldo local cifrado en `out/thermal-rotacion-20261218/config-before.tar.dpapi` y huellas en `before.json` / `installed.json`).
- **Limpieza**:
  - `org.obsandroid.port.egmtest` fue desinstalada tras completar la prueba de 10 minutos.
  - `adb reverse --list` quedó vacío.
  - La APK de referencia original `out/artifacts/OBS-Android-Estudio-Vertical-20261218-arm64.apk` (`8F3490F06A7804E438F594D695962B3389A46B4B9EC7AA1CF2DBD7E00BA6A1E8`) sigue intacta.
- **Política de publicación en GitHub**:
  - Se suben únicamente código fuente, parches, pruebas y documentación saneada (sin número de serie del teléfono, rutas personales, nombres de escenas, credenciales ni APKs locales con componentes de distribución restringida).

### Verificaciones automatizadas previas al cierre
| Verificación | Resultado |
|---|---|
| Manifiesto de parches (`verify-patch-manifest.py`) | **51 parches OBS y 171 entradas verificadas** (0 drift) |
| Análisis y pruebas Flutter (`dart analyze`, `flutter test`) | **Sin advertencias · 25/25 pruebas correctas** |
| Pruebas nativas C++ en host (`session-gate`, `bitrate-policy`, `move-motion`, `uvc-frame-rate`, `preview-pacing`, `audio-buffer-policy`, `source-warmup-policy`) | **Todas PASS** |
| Pruebas Java en host (`ThermalBudgetTest`, `CadenceTest`, `SourceWorkBudgetTest`, `MobilePluginsTest`, `SecurityAndProtocolTest`) | **Todas PASS** (`DIRECTOR_MIDI_PASS`, `SRTLA_LOOPBACK_PASS`, `24` simulaciones de cadencia) |
| Suite multimedia en dispositivo (`test-media-preview-device.py --rtmp --rtsp`) | **56/56 verificaciones correctas** (rotación 9:16, OES/ByteBuffer/caché, pausa/seek, filtros, WebM VP9 alfa `127/255`, RTMP/RTSP, teclado Flutter, paneles Flutter → Qt y emisión Qt 30 FPS) |

---

## 3. Resultados de la prueba térmica prolongada de 600 s (10 minutos)

**Condiciones**: copia aislada de la colección y perfil en `org.obsandroid.port.egmtest` con cinco vínculos verticales y reproducción en bucle, ambas salidas RTMP activas simultáneamente hacia receptores FFmpeg locales (`127.0.0.1` en modo `framecrc`, sin grabar contenido), panel Gecko visible con la página de inicio de sesión de Facebook (sin iniciar sesión ni copiar cookies), Samsung conectado por USB y app principal `org.obsandroid.port` inactiva (`orig_main = 0,0 %`).

### 3.1. Resumen de 600 s (`rotacion-facebook`)
| Métrica | Horizontal (`1920×1080`) | Vertical (`720×1280`) |
|---|---:|---:|
| Cuadros recibidos en los primeros 600 s | **18.000** (`1.800/min × 10`) | **18.000** (`1.800/min × 10`) |
| Paquetes totales con cierre (`~601,8 s`) | `18.052` | `18.059` |
| FPS medio / mínimo OBS | **30,0 / 30,0 FPS** | **30,0 / 30,0 FPS** |
| Bitrate efectivo medido | `5.714,9 kbps` *(objetivo 6000)* | `3.285,0 kbps` *(objetivo 3500)* |
| Separación min / máx entre cuadros | `33 ms / 34 ms` | `33 ms / 34 ms` |
| Retrasados / omitidos / descartados / reconexiones | **0 / 0 / 0 / 0** | **0 / 0 / 0 / 0** |

- **Renderizado medio OBS**: **`2,11 ms`** (pico **`2,63 ms`**).
- **CPU promedio (`test_main` / procesos auxiliares Gecko)**: **`56,73 %`** / **`3,40 %`** (en minutos 2–8 estable en `46,5–58,5 %`; en minutos 9–10 hubo un pico puntual de actividad en Gecko `11,9–21,1 %` que elevó `test_main` a `61–76 %` sin impactar FPS ni disparar aviso térmico).
- **RAM promedio (`test_main` / Gecko)**: `473,7 MB` / `514,2 MB` (4 procesos Gecko máx.).
- **Nivel térmico máximo de Android (`thermal_peak`)**: **`0`** en las 120 muestras (nunca alcanzó nivel 1).
- **Panel visible**: `295` de `301` muestras con ambas salidas activas; app en primer plano en `118/120` muestras.

### 3.2. Evolución minuto a minuto (`out/thermal-rotacion-20261218/Por-minuto.csv`)
| Min | Batería (°C) | Superficie SKIN (°C) | AP SoC (°C) | Nivel térmico | Cuadros H / V | CPU OBS (%) | CPU Gecko (%) | Render medio (ms) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 37,0 | 37,9 | 42,7 | 0 | — | — | — | — |
| 1 | 37,5 | 37,7 | 41,2 | 0 | 1.800 / 1.800 | 64,88 | 0,26 | 2,044 |
| 2 | 37,2 | 37,4 | 40,6 | 0 | 1.800 / 1.800 | 53,98 | 0,13 | 2,136 |
| 3 | 36,9 | 37,0 | 39,7 | 0 | 1.800 / 1.800 | 58,49 | 0,00 | 2,270 |
| 4 | 36,8 | 36,9 | 39,9 | 0 | 1.800 / 1.800 | 57,45 | 0,03 | 2,285 |
| 5 | 36,9 | 37,1 | 40,3 | 0 | 1.800 / 1.800 | 50,55 | 0,23 | 2,212 |
| 6 | 36,9 | 37,1 | 40,4 | 0 | 1.800 / 1.800 | 49,46 | 0,12 | 2,165 |
| 7 | 36,9 | 37,2 | 40,4 | 0 | 1.800 / 1.800 | 46,50 | 0,02 | 2,056 |
| 8 | 37,0 | 37,2 | 41,2 | 0 | 1.800 / 1.800 | 49,18 | 0,00 | 2,155 |
| 9 | 37,3 | 38,2 | 45,1 | 0 | 1.800 / 1.800 | 61,19 | 11,89 | 1,934 |
| 10 | 37,9 | 38,0 | 42,4 | 0 | 1.800 / 1.800 | 76,34 | 21,07 | 1,845 |
| **Resumen** | **37,0 → 37,9 (+0,9)** | **37,9 → 38,0 (+0,1, máx 38,4)** | **42,7 → 42,4 (-0,3, máx 45,1)** | **Máx 0** | **18.000 / 18.000** | **56,73 avg** | **3,40 avg** | **2,11 avg (2,63 pico)** |

### 3.3. Comparativa histórica (600 s con doble salida y Facebook visible)
| Ensayo | Batería inicio → fin (máx) | SKIN inicio → fin (máx) | AP inicio → fin (máx) | `thermal_peak` | `test_main` CPU avg | Render medio / pico |
|---|---|---|---|---:|---:|---:|
| Referencia SW inicial (`PLAN-GEMINI-NEON`) | `36,9 → 40,0 °C` (+3,1) | `38,0 → 40,6 °C` (+2,6) | `43,0 → 48,1 °C` (+5,1) | `1` (a 6m58s) | `~133 %` | `6,52 ms` |
| ByteBuffer `AMediaCodec` (`0048`) | `41,3 → 41,5 °C` (42,4) | `41,2 → 41,2 °C` (42,3) | `47,5 → 46,6 °C` (50,7) | `2` | `86,64 %` | `7,52 / 9,84 ms` |
| Zero-Copy OES (`0049`) | `39,4 → 40,7 °C` (40,7) | `40,2 → 40,4 °C` (40,7) | `46,3 → 44,7 °C` (46,8) | `1` | `68,02 %` | `3,19 / 4,96 ms` |
| **OES + Rotación + WebM alfa (`0050`–`0051`)** | **`37,0 → 37,9 °C` (37,9)** | **`37,9 → 38,0 °C` (38,4)** | **`42,7 → 42,4 °C` (45,1)** | **`0`** | **`56,73 %`** | **`2,11 / 2,63 ms`** |

> **Límite metodológico importante**: esta corrida comenzó con el Samsung más frío (`37,0 °C` de batería frente a `39,4 °C` en `0049` y `41,3 °C` en `0048`), lo que explica parte de la menor temperatura máxima y del nivel térmico `0`. Además, el panel mostró el formulario estático de Facebook (con menor carga continua que un chat en vivo; el pico de Gecko ocurrió solo en los minutos 9–10). Aun así, la reducción de **`render_ms` (`2,11 ms`)** y **`test_main` CPU (`56,73 %`)** confirma que los parches `0050` y `0051` no introdujeron regresión alguna sobre Zero-Copy OES.

### 3.4. Perfil de hilos en `t=590 s` (`out/thermal-rotacion-20261218/trial-final/threads.txt`)
- `JNISurfaceTextu` (`obs_graphics_thread`): **`6,0 %`**
- Encoders HW (`Thread-31` `5,0 %`, `Thread-7` `2,8 %`, `NDK MediaCodec_` ×3 `6,7 %`): `~14,5 %`
- Flutter UI (`1.raster` `4,1 %`, `AndroidUI` `3,2 %`, `RenderThread` `1,7 %`, `OBS-FlutterCore` `1,4 %`): `~10,4 %`
- `audio-io: audio`: `4,3 %`
- `mp_media_thread` (×2 decodificadores activos H + V): **`1,7 % + 1,8 % = 3,5 %`**
- `rtmp-stream: se` (×2): `0,9 % + 0,9 % = 1,8 %`
- `:gpu` (`Renderer`): `2,4 %` (subió en los minutos 9–10).

---

## 4. Qué queda pendiente para próximas sesiones

1. **Ronda térmica con chat en movimiento continuo (`--chat-port`) sobre `0050`–`0051`**: confirmar que el ahorro térmico y de CPU se mantiene bajo animación constante en GeckoView con los parches actuales.
2. **Transición stinger completa con WebM con alfa**: en `0051` se validó la fuente WebM VP9 con indicador de stinger (`alfa = 127/255`), pero falta probar una transición stinger completa de extremo a extremo y su rendimiento sostenido.
3. **Casos borde de matrices de transformación**: quedan fuera del alcance actual las matrices de video con espejo/reflejo o ángulos arbitrarios distintos de `0°/90°/180°/270°`, y cámaras de red reales (RTSP/RTMP externas).
4. **Siguientes focos de eficiencia (si se busca bajar aún más de `56 %` CPU)**:
   - **Flutter UI (`~10,4 %`)**: revisar si los vúmetros y la vista previa despiertan el rasterizador a 60/120 Hz cuando OBS entrega a 30 FPS.
   - **Gecko bajo chat activo**: limitar trabajo de `:gpu` (`Renderer`) sin afectar interactividad ni teclado.
   - **`audio-io: audio` (`4,3 %`)**: revisar mezcla/resampling de pistas inactivas y cobertura ARM NEON.
5. **Evidencia local (fuera de Git)**:
   - Informe interactivo HTML y tabla por minuto: `out/thermal-rotacion-20261218/Informe-Samsung.html`, `out/thermal-rotacion-20261218/Por-minuto.csv` y `out/thermal-rotacion-20261218/validacion.json`.
   - Logs de validación en host: `out/thermal-rotacion-20261218/{host-tests,flutter-analyze,flutter-test,manifest}.log`.
   - Evidencia de la suite 56/56: `out/handoff-codex-20261218/`.
