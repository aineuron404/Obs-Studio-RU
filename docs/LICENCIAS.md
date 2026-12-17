# Licencias y procedencia

## Licencia efectiva de la obra combinada (`GPL-3.0-or-later`)

`obs-studio` upstream se licencia bajo `GPL-2.0-or-later` (texto original en `COPYING` / `upstream/obs-studio/COPYING`). Sin embargo, el APK Android combina `libobs` y plugins `GPL-2.0-or-later` con componentes bajo **`LGPL-3.0-or-later`** (FFmpeg compilado con `--enable-version3` para enlazar Mbed TLS), **`GPL-3.0-or-later`** (`waveform`), **`LGPLv3`/`GPLv3`** (Qt 6.9.3), **`Apache-2.0`** (Mbed TLS 3.6.8, MediaPipe Tasks Vision, AndroidX) y **`MPL-2.0`** (GeckoView, Haivision SRT).

De acuerdo con las reglas de compatibilidad de licencias de la FSF, **toda distribución binaria de la obra combinada resultante debe regirse por `GPL-3.0-or-later`**, acompañando el APK con el texto de GPLv3, los avisos de terceros en `assets/licenses/` y el acceso al código fuente correspondiente (incluidos parches, `source-lock.json`, `dependencies-lock.json` y scripts de compilación). Los archivos de código original de este repositorio conservan `SPDX-License-Identifier: GPL-2.0-or-later` (compatible ascendentemente con GPLv3+).

> [!WARNING]
> **Bloqueo previo a publicación pública:** El texto `Biblia RV1909` (`BibleDatabase.java` / assets) requiere verificación documental de la procedencia exacta de su transcripción y avisos antes de redistribuir un APK público.

## Inventario de componentes y licencias

| Componente | Licencia o procedencia a conservar |
| --- | --- |
| `obs-studio` / `libobs` | `GPL-2.0-or-later` (`upstream/obs-studio/COPYING`, commit en `source-lock.json`) |
| FFmpeg `8.0.1` | **`LGPL-3.0-or-later`** (`scripts/build-ffmpeg.sh`: `--disable-gpl --disable-nonfree --enable-zlib --enable-mbedtls --enable-version3`) |
| x264 (`0480cb05...`) | `GPL-2.0-or-later` (enlazado en `libobs-x264.so`) |
| jansson `2.14` / SIMDe `0.8.2` / Uthash `2.3.0` | `MIT` / `MIT` / `BSD-1-Clause` |
| Mbed TLS `3.6.8` | `Apache-2.0` |
| Haivision SRT `1.5.4` | `MPL-2.0` |
| librist `v0.2.9` | `BSD-2-Clause` |
| LuaJIT `2.1` | `MIT` (`libluajit-5.1.so`) |
| curl `8.11.1` | Licencia `curl` |
| nlohmann/json `3.11.3` | `MIT` |
| Qt `6.9.3` | `LGPL-3.0-only` / `GPL-3.0-only` según módulos de la instalación |
| Flutter / Dart Engine `3.44.4` / `3.12.2` | `BSD-3-Clause` |
| Mozilla GeckoView ARM64 `148.0.20260309125808` | `MPL-2.0` (revisión `15542f265e9e...`, avisos en `assets/licenses/geckoview/`) |
| MediaPipe Tasks Vision `0.10.35` + modelos TFLite | `Apache-2.0` (avisos y SHA-256 en `assets/licenses/mediapipe/`) |
| LibVLC Android `3.7.8` *(cuando se incorpora)* | `LGPL-2.1-or-later` / avisos de VideoLAN del AAR |
| `obs-advanced-masks` / `obs-stroke-glow-shadow` / `obs-composite-blur` / `obs-source-clone` / `obs-downstream-keyer` | `GPL-2.0-or-later` (avisos en `assets/licenses/`) |
| `waveform` (`0af3367d...`) + `FFTW 3.3.11` | **`GPL-3.0-or-later`** + **`GPL-2.0-or-later`** (`assets/licenses/waveform/`) |
| `html-source` (`0e810117...`) | `GPL-2.0-or-later` (`assets/licenses/html-source/`) |
| `advanced-scene-switcher` `1.37.2` *(opcional `-WithSceneSwitcher`)* | `GPL-2.0-or-later` + avisos de `json`/`asio`/`websocketpp` en `assets/licenses/advanced-scene-switcher/` |
| OMT (`omtplugin`, `libomtnet`, `libvmx`) *(opcional `-WithOmt`)* | `MIT` (avisos en `assets/licenses/omt/`) |
| Three.js, PixiJS, `@pixiv/three-vrm`, `@pixiv/three-vrm-animation` `3.1.2` | `MIT` (assets en `vtuber/lib/`) |
| Inochi2D (`.inp` / `.inx`) | Lector propio JavaScript/Canvas2D; sin redistribución de código de terceros |
| Open-Meteo (API externa opcional) | `CC-BY-4.0` para datos meteorológicos cuando el usuario habilita clima automático |
| VDO.Ninja (servicio externo opcional) | URL remota configurable; no se redistribuye código de VDO.Ninja |
| Biblia RV1909 | Reina-Valera 1909 — **verificar procedencia de la transcripción antes de publicar** |

## Exclusiones obligatorias en compilaciones distribuibles

- **Runtime NDI propietario (`libndi.so`):** excluido por defecto y **bloqueado en compilaciones `Release`** tanto en `android/app/build.gradle.kts` como en `scripts/build-apk.ps1`. El usuario puede importarlo por separado desde el selector en el dispositivo.
- **Live2D Cubism Core (`live2dcubismcore.min.js`):** excluido explícitamente en `stageDistributableAssets` (`build.gradle.kts`). El usuario lo importa localmente en el dispositivo si cuenta con licencia de Live2D.
- No se presenta esta derivación como un producto oficial de `obsproject`.
