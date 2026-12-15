# Prueba local de transparencia y búferes en el Samsung SM-S931B

La versión instalada es 0.6.0+neon-20261215-main. La biblioteca libobs-android-jni.so coincide con la de la APK aislada NEON. Su SHA-256 es `47cca06697a5dd8b47d942ce4056a5b28ea52474003265f0711b7bd752f0c615`.

## Entrega de mapas de bits al motor

VisualSourcePluginTestActivity inicia el motor y mide submitBitmap con mapas sintéticos de 720 × 1280 por plano. Incluye bloqueo, transparencia, copia y desbloqueo. Excluye generación de la página, dibujo final y codificación. Cada ronda descarta 8 entregas iniciales y mide 48 por modo. Se alternaron las variantes con el mismo nivel de optimización. La referencia es el cálculo escalar recompilado con -O3. Los tiempos son medianas en milisegundos.

| Ronda | Página simple | HTML doble | Temperatura inicial de batería |
|---|---:|---:|---:|
| Escalar | 1,593 | 1,111 | 40,6 °C |
| NEON | 0,240 | 0,373 | 40,1 °C |
| Escalar | 2,145 | 1,318 | 41,4 °C |
| NEON | 0,230 | 0,350 | 41,5 °C |

Las cuatro rondas válidas pasaron las verificaciones de píxeles HTML, dimensiones automáticas, recarga local y HTTP, controles de fuente y respuesta de Waveform. Una instalación fallida durante la copia del APK se descartó y se repitió. Informes en out/neon/{scalar,simd-2,scalar-2,simd}.json. Para reproducir, compilar :app:assembleDebug con -PegmRegressionApp=true y -PobsAlphaScalar=true o false. Guardar cada APK por separado y ejecutar scripts/test-visual-source-plugins-device.ps1 con -Serial y -ApkPath.

La prueba independiente experiments/rust-alpha/run.py --neon compara la implementación integrada con el código del commit 763145e. Coincidieron los bytes, incluidas filas con relleno y anchos que requieren procesar píxeles sobrantes.

## Rust experimental

experiments/rust-buffers/run.py ejecuta en el núcleo 2 del teléfono bucles equivalentes a los del monitor AAudio y la copia de filas RGBA, con 60 pares de mediciones por caso. Las salidas coincidieron byte a byte. Medianas en microsegundos por operación.

| Caso | C++ | Rust |
|---|---:|---:|
| Monitor estéreo de 192 fotogramas | 0,475 | 0,415 |
| Monitor estéreo de 1024 fotogramas | 2,533 | 2,353 |
| Copia RGBA 720 × 1280 | 157,34 | 157,68 |
| Copia con inversión vertical | 161,93 | 162,47 |

No se añadió Rust al APK. Las diferencias de audio son inferiores a 0,2 microsegundos por bloque. Los resultados no permiten estimar autonomía, temperatura sostenida ni FPS durante una emisión. La batería se mantuvo al 12 % con USB conectado y el estado térmico varió durante la prueba.
