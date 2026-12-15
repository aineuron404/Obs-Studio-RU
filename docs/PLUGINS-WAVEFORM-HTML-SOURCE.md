# Waveform y HTML Source en Android

Los dos plugins aparecen en el catálogo nativo de fuentes que consumen Qt,
Compose y Flutter. Se agregan desde **Agregar fuente** y se configuran desde
**Propiedades**.

| Plugin original | Revisión fijada | Adaptación |
| --- | --- | --- |
| [Waveform 1.9.1](https://github.com/phandasm/waveform) | `0af3367d5def951405264bcb71d14f2845c5e292` | FFTW float estático incluido en el proyecto original, sin instrucciones AVX/x86; conserva el analizador, la captura de audio, los modos y shaders originales. |
| [HTML Source 0.1.0](https://github.com/exeldro/obs-html-source) | `0e8101175e9bfab262b21061b1aab3a686304fa4` | Conserva entradas, propiedades y actualización del plugin; sustituye QTextDocument por una fuente privada del compositor Firefox GeckoView para funcionar en las tres interfaces. |

Waveform permite elegir una fuente de audio o **Output Bus** (mezcla de salida).
Necesita audio real en esa ruta para animar el gráfico. HTML Source admite
transparencia, tipografía, documentos locales y URL HTTP/HTTPS con recursos
relativos. Los scripts del documento se bloquean para conservar su uso como
fuente de documentos HTML; para páginas interactivas se utiliza Navegador.
El tamaño se limita a 3840 × 2160, con un mínimo de 64 × 64, de acuerdo con el
compositor Firefox GeckoView compartido. El tamaño automático mide el documento después
de cargarlo.

Las revisiones están en `dependencies-lock.json`; los parches Android se
conservan en `patches/waveform`, `patches/html-source` y el parche OBS `0038`.
`scripts/prepare-visual-source-plugins.ps1` descarga y verifica esas revisiones
sin reemplazar modificaciones locales. `build-libobs.ps1 -Frontend` prepara y
compila ambos módulos. `build-apk.ps1` incluye sus bibliotecas, recursos,
licencias y la licencia FFTW. Waveform se distribuye bajo GPL-3.0-or-later;
HTML Source y FFTW conservan sus respectivas licencias incluidas en el APK.

La prueba `VisualSourcePluginTestActivity`, habilitada solamente en el paquete
de regresión, usa almacenamiento y proceso aislados, sin cámara ni micrófono.
Verifica el catálogo de Compose/Flutter sin Qt, inspecciona píxeles de HTML
transparente y dimensiones automáticas, cambia archivos y una URL HTTP local,
comprueba la tipografía y alimenta audio PCM de 1 kHz al plugin Waveform.
El runner es `scripts/test-visual-source-plugins-device.ps1 -Serial <serial>` y
requiere una APK generada con `build-apk.ps1 -RegressionApp`, copiada a
`out/visual-source-plugins/visual-plugins-test.apk`.

La evidencia de esta ejecución queda en `out/visual-source-plugins/`.

Validación del 11 de diciembre de 2026 en Samsung SM-S931B: `pass: true` en
`device-report.json`, con transparencia, tamaño automático, tipografía y
actualizaciones de archivo/URL comprobadas mediante píxeles. Waveform pasó de
0 píxeles activos en la zona superior con silencio a 216 con PCM de 1 kHz.
El catálogo móvil incluyó ambos plugins sin cargar bibliotecas Qt. En el inicio
de la app Qt también se verificó la carga de `libwaveform.so` (1.9.1 ARM64) y
`libhtml-source.so` (0.1.0). El APK final se instaló por ADB con `Success`, abrió
Qt correctamente y contiene las mismas bibliotecas verificadas en la APK de
pruebas; `package-check.json` registra esa comparación. La reproducción de los
38 parches OBS y las 129 entradas del manifiesto también pasó.
