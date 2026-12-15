# Reposo y carga del Samsung SM-S931B

Pruebas locales del 15 de diciembre de 2026 con `0.6.0+ram-20261215-eco`. La compilación usó `-PobsRustMedia=true -PwithNdi=true`. Se verificó el SHA-256 de la APK instalada con ADB. El paquete de pruebas separado se compiló con `-PegmRegressionApp=true`. Las bibliotecas JNI y libobs de la comparación vertical fueron idénticas a las instaladas en el paquete principal.

## Cambios

- Tras 12 segundos sin interacción ni salidas activas en Qt, la vista previa pasa a 5 FPS. La cámara compatible conserva el rango de 15 FPS. Se drena el lector y se evita importar o convertir imágenes de cámara que la vista previa descartaría. El límite se omite con salida activa, exposición manual, detección de caras, seguimiento frontal o panel flotante expandido.
- Se descartan los búferes de cámara libres durante el reposo. La cámara y los micrófonos se suspenden tras seis segundos en segundo plano sin salidas ni capturas que exijan mantenerlos. Se pide al asignador nativo que devuelva páginas libres tras el cierre. Al regresar al estudio la cámara volvió a 30 FPS.
- Las fuentes de navegador con pausa al ocultarse liberan su pantalla virtual tras diez segundos ocultas, una vez finalizado PixelCopy. Se mantiene la sesión web y se recrea la pantalla al mostrar la fuente. El código nativo devuelve la capacidad de los vectores RGBA al retirar las fuentes.
- Se conservan los ajustes de salida y la planificación de CPU de Android. No se modifica la frecuencia del procesador ni la de la GPU.

## Medición en la app principal

Se abrió la misma sesión Qt previamente iniciada. Se tomaron muestras por ADB durante 27 segundos y luego 16 segundos en segundo plano. Los porcentajes representan tiempo de CPU del proceso principal relativo a un núcleo en los diez segundos finales de cada ventana. Los procesos secundarios quedan fuera. Hubo una ejecución de cada versión, con carga USB y estados térmicos diferentes.

| Medida | Versión anterior | Versión eco |
| --- | ---: | ---: |
| CPU en reposo visible | 31,82 % | 30,19 % |
| CPU en la transición a segundo plano | 11,88 % | 6,22 % |
| Tiempo desde salir hasta suspensión de entradas | 30,9 s | 6,9 s |
| PSS al final del reposo visible | 494,7 MiB | 493,3 MiB |
| PSS tras 16 s en segundo plano | 464,6 MiB | 484,6 MiB |
| Swap PSS en segundo plano | 80,7 MiB | 19,8 MiB |

La diferencia durante los primeros segundos en segundo plano incluye la suspensión anticipada. No mide el ahorro una vez suspendidas ambas versiones. El uso de memoria varió entre mediciones y no se demostró una reducción general. La batería estaba cargando por USB. Android indicó nivel térmico 1 antes y 2 después, con actividad adicional del teléfono entre pruebas. No permite concluir que la batería dure más o que baje la temperatura.

## Salidas y distribución del trabajo

Se ejecutó `scripts/test-performance-device.py` en modo vertical durante 30 segundos por prueba. Cada ejecución produjo dos flujos RTMP de 1280 × 720, dos de 720 × 1280 y una grabación horizontal. Los diez archivos de la versión eco se decodificaron con audio, sin errores ni descartes RTMP. El motor mantuvo 30 FPS, con dos codificadores de superficie y cero cuadros de video codificados por CPU.

| Perfil | Pico PSS | Mediana PSS en la segunda mitad | Mediana de renderizado | Carpeta en out/performance-checks |
| --- | ---: | ---: | ---: | --- |
| Anterior nuevo | 483 MiB | 420 MiB | 1,38 ms | vertical-20261215-133522 |
| Anterior reutilizado | 399 MiB | 395 MiB | 1,26 ms | vertical-20261215-133832 |
| Eco nuevo | 504 MiB | 445 MiB | 1,25 ms | vertical-20261215-135027 |
| Eco reutilizado | 401 MiB | 400 MiB | 1,26 ms | vertical-20261215-135225 |

En la primera prueba eco se muestrearon 20 segundos de transmisión. Se observó ejecución en los procesadores lógicos 0 a 7 en distintos instantes. Se comparó el tiempo de cada hilo en /proc/PID/task/TID/stat y se registró su último procesador al aumentar el tiempo. La Adreno 830 indicó un 40,76 % de actividad global media en gpubusy. Este contador incluye otras aplicaciones y la interfaz del sistema. No detalla núcleos de GPU ni permite atribuir toda esa carga a OBS.

Para repetir el muestreo con la aplicación en ejecución, usar `python scripts/sample-android-load.py --serial SERIAL --seconds 20`. Añadir `--isolated` para el paquete de pruebas. Evidencia local en `out/rust-ab`, archivos before-load.txt, after-load.txt, vertical-cores.json y eco-vertical-load.txt.

## Verificación final y comparación del lector de cámara

La versión local instalada en el paquete principal es `0.6.0+eco-final-20261215`, compilada para ARM64 con RustMedia y NDI. Se actualizó sobre la instalación existente con `adb install -r`, sin borrar datos. La prueba sostenida se ejecutó con el paquete aislado de regresión y no usó credenciales de emisión públicas.

En una prueba vertical de 90 segundos, los cuatro destinos RTMP mantuvieron al menos 30 FPS y no reportaron cuadros perdidos. Se generaron cinco archivos decodificables, sin errores de decodificación. El renderizado tuvo un máximo de 3,55 ms. Se usaron dos codificadores de superficie y no se codificaron cuadros de video por CPU. La PSS llegó a 610 MiB y la mediana de la segunda mitad fue 532 MiB. La memoria nativa acabó en 104 MiB, frente a 62 MiB al inicio. La batería marcó 35,4 °C al inicio y 38,4 °C al final mientras el teléfono estaba conectado a USB. La prueba no demuestra una reducción de temperatura durante una sesión sostenida. El reporte registró estado térmico máximo 0; al terminar, `dumpsys thermalservice` también informó 0.

Se compararon tres sesiones de cámara de 30 segundos con `GPU_READER_MAX_IMAGES` en 6 y 10. La profundidad 6 registró picos PSS de 309 y 305 MiB, y medianas de segunda mitad de 296 y 287 MiB. La profundidad 10 dio 305 MiB de pico y 293 MiB de mediana. La variación entre sesiones impide atribuir un ahorro fiable a seis imágenes, así que se mantuvo el valor original de diez para conservar margen de cola. Las tres sesiones pasaron con al menos 30 FPS.

El muestreo de carga volvió a observar actividad del proceso en los ocho procesadores lógicos disponibles, del 0 al 7. El uso medio del proceso fue 54,16 % de un núcleo durante la ventana muestreada. El contador global `gpubusy` promedió 41,52 %, pero incluye el sistema y otras aplicaciones. Android no expone en esta sesión un contador por núcleo de GPU que permita atribuir el uso a OBS. La selección de núcleos y la distribución de GPU siguen bajo control del planificador y del controlador.

La subida y posterior bajada de PSS durante la prueba larga no identifica por sí sola qué asignación la causó. No se hallaron registros de GC útiles para atribuirla a una recolección concreta. Se requiere una captura de heap/memoria con trazas durante una sesión más larga para localizar la fuente antes de aplicar otro cambio de memoria.
