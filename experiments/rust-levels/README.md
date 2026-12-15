# Rust y NEON en audio y cámara ARM64

La opción local `-PobsRustMedia=true` activa Rust para el pico y la energía PCM16, la lectura y la escritura del monitor, el pico de mezcla y la conversión de cámara por CPU. La entrada mono VST se mantiene en C++ en ambas variantes. Para aislar el medidor PCM16 se puede usar `-PobsRustLevels=true` en su lugar. Las funciones operan sobre memoria prestada, sin asignaciones ni hilos adicionales. OBS conserva el control de los índices atómicos del monitor, la vida útil de los búferes, la GPU, los codificadores y la transmisión.

La compilación predeterminada usa C++ con NEON. Para la variante experimental, instalar el destino Rust `aarch64-linux-android` y disponer de `rustc` en PATH o en `out/rust-ab/tool/bin`. Los comandos se ejecutan desde la raíz del proyecto con las dependencias Android preparadas.

```powershell
. ./scripts/common.ps1
$env:JAVA_HOME = Resolve-JavaHome
New-Item -ItemType Directory -Force out/rust-ab | Out-Null
foreach ($variant in @('rust','cpp')) {
    $flags = @('-PwithNdi=true', "-PobsBuildRevision=media-20261215-$variant")
    if ($variant -eq 'rust') { $flags += '-PobsRustMedia=true' }
    ./android/gradlew.bat -p android :app:assembleDebug @flags
    if ($LASTEXITCODE) { throw "No se pudo compilar $variant" }
    Copy-Item android/app/build/outputs/apk/debug/app-debug.apk "out/rust-ab/$variant.apk" -Force
}
python -m pip install --target out/rust-ab/emu unicorn==2.1.4 pyelftools==0.33
python -B experiments/rust-levels/check.py
python -B experiments/rust-levels/media.py
```

## Verificación inicial del 15 de diciembre de 2026

Los resultados de esta sección son anteriores al cambio de VST. La prueba actual comprueba que no se exporta el símbolo de mezcla mono de Rust.

Las dos APK de depuración con NDI pasaron la verificación de firma. Unicorn ejecuta las bibliotecas JNI extraídas de las APK y comprueba que las llamadas de la variante Rust llegan al código Rust. Los búferes terminan junto a páginas sin asignar.

- 760 casos de pico PCM16 y energía para RMS frente a una referencia matemática.
- 1.177 comprobaciones de monitor, mezcla mono y pico flotante, incluidos bloques parciales, canales compartidos, ganancia, saturación, cruce del final del anillo y desbordamiento de la posición de 32 bits.
- 336 filas de cámara comparadas byte a byte con C++, con anchos de 2 a 4096 píxeles, cuatro combinaciones de pasos de crominancia, BT.601 y BT.709, rango completo y limitado.

Se contaron instrucciones ARM64 en emulación, incluidos los saltos a Rust. Se usaron 1024 muestras PCM16, 1024 cuadros de audio para el resto y una fila de 1920 píxeles BT.709 de rango limitado con paso de crominancia 2. Los informes quedan en `out/rust-ab/levels.json` y `out/rust-ab/media.json`.

| Operación | C++ | Rust |
| --- | ---: | ---: |
| Pico PCM16 | 783 | 535 |
| Pico y energía PCM16 | 1299 | 1053 |
| Escritura del monitor | 9220 | 1561 |
| Lectura del monitor | 7190 | 4123 |
| Pico de la mezcla | 12292 | 4108 |
| Entrada mono VST | 1557 | 1107 |
| Conversión YUV420 a RGBA por CPU | 80692 | 27904 |

Una instrucción vectorial puede costar varios ciclos. Para comparar tiempo, temperatura y consumo hay que ejecutar las dos APK en el mismo teléfono con escenas y condiciones equivalentes. La conversión de cámara solo interviene al recibir planos YUV por CPU. La ruta directa de GPU omite este trabajo. El cálculo RMS depende del avatar y el monitor y VST requieren activar sus filtros. Queda pendiente verificar también la emisión y grabación local con audio y video en Android.

## Pruebas iniciales por ADB en Samsung SM-S931B, 15 de diciembre de 2026

En la primera comparación se instaló la APK principal 0.6.0+media-20261215-rust. En reposo Qt configuró la vista previa a 6 FPS y la cámara a 15 FPS. Se midió el tiempo de CPU del proceso principal con /proc/PID/stat a 100 ticks/s. En 12 segundos consumió el equivalente al 31 % de un núcleo. Al pasar a segundo plano la cámara volvió a 30 FPS antes de liberarse unos 30 segundos después. Durante la transición el proceso usó un 21 % de un núcleo. Una muestra de 6 segundos una vez liberada dio 4 % con la prueba aislada en paralelo. Se excluyen los procesos secundarios.

La prueba aislada usó -PegmRegressionApp=true y -PwithNdi=true para ambas compilaciones y -PobsRustMedia=true solo para Rust. La biblioteca libobs-android-jni.so de cada una coincidió por SHA-256 con su APK principal. Se ejecutó scripts/test-performance-device.py con --mode vertical --seconds 24 --package org.obsandroid.port.egmtest. Las dos variantes entregaron 30 FPS, cero descartes RTMP y cero errores de decodificación de cinco archivos cada una. Hubo dos salidas horizontales, dos verticales y una grabación horizontal con audio. No hubo codificación de video por CPU. Se retiró el paquete aislado al finalizar.

| Variante | Mediana de renderizado desde la tercera muestra | PSS máximo | Temperatura de batería en la prueba | Estado térmico máximo |
| --- | ---: | ---: | ---: | ---: |
| Rust | 1,208 ms | 479 MB | 36,3 a 37,8 °C | 0 |
| C++ | 1,272 ms | 441 MB | 37,8 a 37,8 °C | 0 |

Informes locales en out/performance-checks/vertical-20261215-132436 y vertical-20261215-132603. Una ejecución corta por variante, en ese orden, con carga USB y distinta temperatura inicial. No permite atribuir diferencias térmicas, de memoria ni de autonomía a Rust.

El microbenchmark independiente device.cpp usa el mismo código fuente nativo con optimización O3. Para reproducir, ejecutar experiments/rust-levels/build-device.ps1 desde la raíz, copiar out/rust-ab/device a /data/local/tmp mediante adb push, habilitar su ejecución y pasar como argumento el índice de CPU 3 o 7. Cada operación usa dos rondas de calentamiento y 16 pares alternando el orden. Se mide tiempo de CPU del hilo en datos sintéticos con búferes reutilizados. Los resultados son medianas de la reducción relativa por par. CSV locales en out/rust-ab/core3.csv y core7.csv.

| Operación | CPU 3 | CPU 7 |
| --- | ---: | ---: |
| Pico PCM16 | 30,9 % | 45,5 % |
| Pico y energía | 41,9 % | 44,8 % |
| Escritura del monitor | 62,4 % | 65,2 % |
| Lectura del monitor | 27,9 % | 21,5 % |
| Pico de mezcla | 85,6 % | 88,4 % |
| Mono VST | −3,0 % | 0,3 % |
| Fila YUV420 a RGBA por CPU | 59,9 % | 57,3 % |

La entrada mono VST carece de ventaja consistente. El nuevo benchmark mide dos compilaciones de C++ como control en esa fila. La fila de cámara solo representa la ruta por CPU. Las mediciones de funciones individuales no predicen el ahorro global.
## Revisión de RAM y mezcla mono, 15 de diciembre de 2026

La versión `0.6.0+ram-20261215-rust-b` conserva Rust con NEON en las operaciones que mejoraron en ambos núcleos. La mezcla mono VST vuelve a C++. Las 2.273 comprobaciones se repitieron en las bibliotecas ARM64 con el resultado esperado. El código mono ejecutó 1.557 instrucciones en ambas. Las dos pruebas de audio del navegador pasaron, incluida la reutilización del búfer al cambiar el tamaño del bloque.

La diferencia inicial de 38 MiB entre máximos comparaba el primer arranque de un perfil de Firefox con otro ya inicializado. Para contrastarlo, se instaló desde cero únicamente el paquete aislado para las pruebas con perfil nuevo. En las repeticiones se cerró el proceso y se conservaron los datos. Las pruebas usaron 30 segundos de grabación horizontal y cuatro destinos RTMP locales con una página de prueba, dos horizontales y dos verticales. Las cifras de memoria se refieren al PSS del proceso principal que reporta la aplicación, redondeado a MiB enteros, con caché de unos tres segundos. No incluyen el total de los procesos secundarios. La mediana corresponde a la segunda mitad de cada prueba.

| Variante y perfil | Pico | Mediana | Carpeta en out/performance-checks |
| --- | ---: | ---: | --- |
| Rust anterior, nuevo | 485 | 423 | vertical-20261215-132841 |
| Rust anterior, reutilizado | 405 | 399 | vertical-20261215-132949 |
| C++ anterior, nuevo | 480 | 417 | vertical-20261215-133057 |
| Ajuste descartado, nuevo | 478 | 474 | vertical-20261215-133323 |
| Rust actualizado, nuevo | 483 | 420 | vertical-20261215-133522 |
| Rust actualizado, reutilizado | 399 | 395 | vertical-20261215-133832 |

El muestreo independiente de /proc/PID/smaps en el paquete de prueba mostró que la memoria privada modificada de [anon:js-gc-heap] con perfil nuevo alcanzó 101,8 MiB en C++ y 65,8 MiB en la compilación final. En esta última volvió a 10,1 MiB en la siguiente muestra y se mantuvo entre 9 y 10 MiB con el perfil reutilizado. No se midió ese desglose en el primer arranque de Rust anterior. Las frecuencias de muestreo y los momentos de cada máximo difieren. Los 38 MiB iniciales no se reprodujeron al comparar perfiles equivalentes. El pico de memoria total en el primer arranque persiste. Una ejecución por condición no demuestra una mejora sostenida ni excluye fugas lentas.

Se adelantó el umbral de recolección de JavaScript y se acortó a 1,5 segundos la espera del trabajador de Remote Settings de Gecko una vez completadas las operaciones. El ajuste descartado alteraba el crecimiento del heap sin acortar esa espera. Se reutilizan los búferes de PCM y Base64, se libera el bitmap de captura al ocultar la fuente una vez terminado PixelCopy y se devuelve el almacenamiento auxiliar de CPU al recuperarse el búfer de hardware. No se fuerza el recolector ni se limita el tamaño máximo de las páginas.

Las dos pruebas finales mantuvieron 30 FPS y no registraron descartes RTMP. El teléfono cargaba por USB y registró estado térmico 1. La APK principal conservó los datos, arrancó en Qt y se dejó en segundo plano con la cámara liberada. Las transmisiones fueron locales en el paquete auxiliar con la misma biblioteca JNI, que se retiró después de verificar las salidas.
