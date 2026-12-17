# Dependencias y comandos de compilación

## Entorno actual de compilación (ARM64 Android + Flutter + Qt 6.9.3)

| Herramienta | Versión fijada / requerida | Uso |
| --- | --- | --- |
| Git | 2.40+ | Checkout de fuentes oficiales (`upstream/`) y aplicación de parches |
| Android SDK | `compileSdk = 36`, `targetSdk = 36`, `minSdk = 29` *(verificado también en dispositivos con Android 17 / API 37)* | Compilación y empaquetado de `android/app/build.gradle.kts` (`arm64-v8a`) |
| Android Build Tools | `36.0.0` | Empaquetado APK |
| Android NDK | `29.0.14206865` (Clang 21) | Compilación nativa C17/C++17 (`aarch64-linux-android29`) |
| JDK | OpenJDK 21 (ej. `jbr` de Android Studio) | Gradle 8.13 y compilación Java |
| CMake portable | `3.30.8` (descargado en `tools/` con SHA-256 verificado) | Cumple el mínimo 3.28 de `obs-studio` |
| Ninja | `1.10.2+` (incluido en SDK `cmake/3.22.1/bin/ninja.exe`) | Generador rápido de compilación |
| Qt 6 Android + Host | `6.9.3` (`android_arm64_v8a` + `mingw_64` en `tools/qt6/6.9.3/` o `QT6_ANDROID_DIR`) | Frontend completo de OBS en `QtObsActivity` |
| Flutter / Dart | `3.44.4` / `3.12.2`, revisión Flutter `ad70ec4617166f1c38e5d2bfd388af71fda14f06` | AAR ARM64 AOT de Mobile Studio (`FlutterStudioActivity`, arranque predeterminado) |
| w64devkit + SWIG | `2.12.0` + `4.3.0` (SHA-256 fijado en `dependencies-lock.json`) | Herramientas host para compilar LuaJIT y enlaces Lua (`obslua`) |
| .NET 8 SDK *(opcional)* | 8.0+ | Solo necesario si se compila con soporte opcional `-WithOmt` |

Todas las versiones, revisiones y hashes SHA-256 exactos están fijados en `source-lock.json` y `dependencies-lock.json`.

## Dependencias compiladas e integradas (`dependencies-lock.json`)

| Dependencia | Versión / Revisión fijada | Rol en el port Android ARM64 |
| --- | --- | --- |
| FFmpeg | `8.0.1` (`LGPL-3.0-or-later`, `--enable-mbedtls --enable-version3`, sin `--enable-gpl`/`--enable-nonfree`) | Decodificación, muxer MP4/RTMP, resampler de audio |
| x264 | Commit `0480cb05...` (`GPL-2.0-or-later`) | Codificador software H.264 (`libobs-x264.so`) |
| jansson | `2.14` (`MIT`) | Persistencia JSON del núcleo `libobs` |
| SIMDe | `0.8.2` (`MIT`) | Traducción NEON ARM64 de intrínsecos SIMD |
| Uthash | `2.3.0` (`BSD`) | Tablas hash y listas internas de `libobs` |
| Mbed TLS | `3.6.8` (`Apache-2.0`) | TLS/RTMPS para `obs-outputs` y FFmpeg |
| Haivision SRT | `1.5.4` (`MPL-2.0`) | Fuente y salida SRT Caller/Listener |
| librist | `v0.2.9`, commit `8fc343a3...` (`BSD-2-Clause`) | Fuente y salida RIST (`android-rist.cpp`) |
| LuaJIT | `2.1`, commit `b82d612f...` (`MIT`) | Motor Lua (`libluajit-5.1.so`, `libobs-scripting.so`, `libobslua.so`) |
| curl | `8.11.1` (`curl`) | Cliente HTTP/HTTPS y actualizaciones de servicios |
| nlohmann/json | `3.11.3` (`MIT`) | Mensajería JNI y configuración de módulos Android |
| Mozilla GeckoView ARM64 | `148.0.20260309125808` (`MPL-2.0`) | Motor Firefox compartido para fuentes Navegador, HTML Source, Chat y Docks |
| Qt 6 | `6.9.3` (`LGPLv3/GPLv3`) | Frontend completo OBS (`QtObsActivity`) y paneles táctiles |
| Flutter / Dart Engine | `3.44.4` / `3.12.2` (`BSD-3-Clause`) | Interfaz móvil predeterminada (`FlutterStudioActivity`) |
| LibVLC Android *(opcional)* | `3.7.8` | Reproducción multimedia adicional (`vlc-video`) |
| MediaPipe Tasks Vision | `0.10.35` (`Apache-2.0`, `Delegate.GPU` + fallback CPU) | Segmentación IA (Quitar Fondo / Bokeh) y seguimiento facial/manos VTuber |
| `obs-advanced-masks` / `obs-stroke-glow-shadow` | `v1.6.1` (`GPL-2.0-or-later`) | Filtros GPU de máscaras, bordes y sombras |
| `obs-composite-blur` / `obs-source-clone` / `obs-downstream-keyer` | `v1.6.1` / `0.2.3` / `0.4.5` (`GPL-2.0-or-later`) | Desenfoque GPU, clonado de fuentes y capas DSK |
| `waveform` (+ FFTW 3.3.11) / `html-source` | Commits `0af3367d...` / `0e810117...` (`GPL-3.0-or-later` / `GPL-2.0-or-later`) | Visualizador de espectro de audio y fuente HTML integrada |
| `advanced-scene-switcher` *(opcional)* | `1.37.2` (`GPL-2.0-or-later`) | Automatización de escenas (`-WithSceneSwitcher`) |
| OMT (`omtplugin`, `libomtnet`, `libvmx`) *(opcional)* | Fijadas en `dependencies-lock.json` (`MIT`) | Fuente y salida Open Media Transport (`-WithOmt`) |

## Flags de compilación y empaquetado (`scripts/build-apk.ps1`)

| Parámetro / Propiedad Gradle | Defecto | Descripción |
| --- | --- | --- |
| `-BuildType Debug\|Release` | `Debug` | `Debug` compila `:app:assembleDebug` (con probes de prueba); `Release` compila `:app:assembleRelease` con R8/ProGuard y firma vía `KEYSTORE_PATH`/`KEYSTORE_PASSWORD`/`KEY_ALIAS`/`KEY_PASSWORD`. |
| `-WithOmt` (`-PwithOmt=true`) | `false` | Empaqueta `libomtplugin.so`, `libvmx.so` y sus avisos de licencia. |
| `-WithSceneSwitcher` (`-PwithSceneSwitcher=true`) | `false` | Empaqueta las 3 bibliotecas de `advanced-scene-switcher` (requiere `build-scene-switcher.ps1`). |
| `-WithNdi` (`-PwithNdi=true`) | `false` | Empaqueta `libndi.so` propietario solo en `Debug`; **bloqueado en `Release`**. |
| `-RegressionApp` (`-PegmRegressionApp=true`) | `false` | Usa `applicationId = org.obsandroid.port.egmtest` y habilita probes de regresión aislados. |
| `-PgoMode OFF\|GENERATE\|USE` / `-PgoProfile` | `OFF` | Perfilado LLVM PGO sincronizado entre `build-libobs.ps1` y `build-apk.ps1`. |
| `-FlutterPath` / `$env:FLUTTER_ROOT` | Auto | Ruta al SDK Flutter fijado (`3.44.4`). |
| `-Pqt6AndroidDir` / `$env:QT6_ANDROID_DIR` | `../../tools/qt6/6.9.3/android_arm64_v8a` | Ruta configurable de Qt 6 Android ARM64. |

## Preparación de Flutter fijado

Instala un checkout de la revisión declarada en `dependencies-lock.json` y configura `FLUTTER_ROOT`:

```powershell
git clone --branch 3.44.4 --depth 1 https://github.com/flutter/flutter.git tools/flutter
$env:FLUTTER_ROOT = (Resolve-Path tools/flutter).Path
& "$env:FLUTTER_ROOT/bin/flutter.bat" --version --machine
. ./scripts/common.ps1
Resolve-FlutterSdk $env:FLUTTER_ROOT
```

El preflight compara versión `3.44.4`, revisión `ad70ec4617166f1c38e5d2bfd388af71fda14f06` y Dart `3.12.2`; una discrepancia interrumpe el empaquetado antes de copiar binarios. El AAR `flutter_ui/build/host/outputs/repo/.../flutter_release-1.0.aar` es generado automáticamente si cambian los hashes de entrada.

## Variables de entorno y compilación completa (PowerShell)

Configura `ANDROID_SDK_ROOT` y `JAVA_HOME` apuntando a tu instalación local de Android SDK y JDK 21:

```powershell
$sdkRoot = $env:ANDROID_SDK_ROOT
& "$sdkRoot\cmdline-tools\latest\bin\sdkmanager.bat" '--licenses'
& "$sdkRoot\cmdline-tools\latest\bin\sdkmanager.bat" 'platform-tools' 'platforms;android-36' 'build-tools;36.0.0' 'ndk;29.0.14206865' 'cmake;3.22.1'

& .\scripts\fetch-source.ps1
& .\scripts\bootstrap-tools.ps1
& .\scripts\build-dependencies.ps1
& .\scripts\build-stream-dependencies.ps1
& .\scripts\build-frontend-dependencies.ps1
& .\scripts\build-srt.ps1
& .\scripts\build-rist.ps1
& .\scripts\build-vlc-dependencies.ps1
& .\scripts\prepare-source.ps1
& .\scripts\build-libobs.ps1 -Frontend
& .\scripts\build-apk.ps1
```

- Hash SHA-256 verificado de `cmake-3.30.8-windows-x86_64.zip`: `ec0de3ecbc1e02ed0304d42dccdbf8f36b705af74f1783b07d612b4a02ae2808`.
- Hashes SHA-256 verificados en `dependencies-lock.json` para `w64devkit-x64-2.12.0.7z.exe` y `swigwin-4.3.0.zip`.
- Verificación de integridad de parches y manifiesto: `python scripts/verify-patch-manifest.py`.
- Reproducción histórica del diagnóstico de Fase 1 sobre `upstream/obs-studio` sin parches: `& .\scripts\audit-phase1.ps1 -SdkRoot $env:ANDROID_SDK_ROOT`.
