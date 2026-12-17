# Ciclos de captura y salida en OBS para Android

El ajuste conserva la frecuencia configurada de Programa y el reloj de audio. Se apoya en el [análisis de cadencia](audits/2026-12-16/goldfish_review_report.md) y en los [cambios de vista previa y texturas](AHORRO-EN-DIRECTO-2026-12-16.md).

## Cambios

- Pantalla y web acelerada usan plazos acumulados en nanosegundos. Cada lector conserva como máximo una actualización pendiente y libera la anterior cuando llega otra. La última imagen también se entrega si la fuente queda inmóvil. La web opaca pasa a PixelCopy al rechazar la GPU una entrega. La ruta VTuber con alfa empaquetado queda fuera de esa conmutación.
- Camera2 puede pedir un rango de hasta 30 FPS cuando hay una salida activa de 30 FPS o menos. Requiere un rango compatible, exposición automática y ausencia de seguimiento facial. La petición original se recupera al cambiar las condiciones. No cambia el ajuste guardado. Una cámara configurada a 60 FPS puede funcionar temporalmente a 30 durante una transmisión de 30.
- Las imágenes pendientes reservan capacidad de la GPU al enviarse. La caché de video sin codificar reserva cada cuadro al primer uso. MediaCodec en RGBA evita el par NV12 adicional en los dispositivos donde se creaba. Una salida que consume video sin codificar puede terminar usando toda la caché.
- La miniatura remota reduce la frecuencia antes de escalar a 480 × 270. Con una mezcla a 30 FPS el divisor es cinco. Esto conserva la lectura de la mezcla desde la GPU mientras la miniatura está activa.
- Programa externo mantiene la cadencia de la mezcla. La vista previa del teléfono puede dormir y despertar al aumentar su límite o iniciar una salida. El temporizador de inactividad de la interfaz corresponde a Qt.
- Los comandos Java de transmisión y grabación remotas reactivan las entradas suspendidas. Fuera del hilo principal esperan hasta 1,2 s por la primera entrega de cada tipo solicitado. El límite permite continuar con aviso si una entrada falla. No garantiza la disponibilidad de cada cámara o micrófono en una instalación con varios dispositivos.
- Si falla el arranque GPU, OBS revierte las conexiones añadidas. Si falla la codificación en marcha, la parada se procesa en otra cola para evitar que el hilo GPU espere por sí mismo.

## Comprobaciones del 16 de diciembre de 2026

Se construyó la APK de depuración ARM64 con Rust Media y NDI. La firma v2 es válida. Se cotejaron los identificadores de compilación del núcleo, Qt, la API del frontend y las salidas empaquetadas. El SHA-256 de `out/artifacts/OBS-Android-Ciclos-20261216.apk` es `4e97bb78e6e5b5204da9cc3d5d30f15d197ca99811aeb13a8c5f75afb508fbf3`.

- `scripts/test-thermal-policy.ps1` pasó las 24 simulaciones de captura, las pruebas del temporizador, cola de texturas, límites térmicos, bitrate y fallos del codificador. El ensayo de fallos usa funciones de producción con conexiones simuladas. No reproduce el planificador de hilos de Android.
- `scripts/test-source-performance.ps1` pasó las pruebas del presupuesto de fuentes, audio y precarga.
- `python scripts/verify-patch-manifest.py --local-source out/src/obs-studio` aplicó 42 parches y verificó 136 entradas en una copia limpia. El árbol de compilación local conserva 19 diferencias anteriores en otros archivos. Esas diferencias no se incluyeron en el parche 0042. La verificación de los parches y la compilación local son comprobaciones distintas.

## Samsung SM-S931B

Se instaló temporalmente la variante aislada `org.obsandroid.port.egmtest` de la revisión `0.7.0+mobile-cadence-20261216`. Se ejecutó `scripts/test-performance-device.py` con `--mode smoke --seconds 30 --host-decode`. Al terminar se retiró la variante de prueba. La aplicación habitual y sus datos se conservaron.

| Indicador | Resultado |
| --- | --- |
| Escena sintética, grabación y RTMP local | 1280 × 720 a 30 FPS |
| Segmentos RTMP A y B | 8,10 s y 30,97 s. El ensayo detiene A de forma programada |
| Cuadros perdidos informados por A y B | 0 y 0 |
| Decodificación completa con FFmpeg | MP4 y dos FLV sin errores |
| Codificación de video | Un codificador de superficie compartido, cero cuadros codificados por CPU |
| Renderizado del motor | Mediana de 1,10 ms y máximo de 2,34 ms en las muestras |
| Memoria proporcional del proceso (PSS) | Mediana de 387 MB, máximo de 428 MB y 405 MB al cierre |
| Temperatura de la batería, cargando | 36,9 °C al inicio y 38,2 °C al final |
| Estado térmico de Android | De 0 a 1 |

Los resultados están en `out/performance-checks/smoke-20261216-084539/`. Las cifras de renderizado no indican el porcentaje de uso de la GPU. La codificación por hardware tampoco mide el uso total de CPU.

## Alcance de la medición

Esta sesión valida continuidad y decodificación local. Para cuantificar el ahorro hace falta comparar dos versiones durante sesiones de igual duración con la misma escena, temperatura inicial, carga, brillo y red. Hay que medir CPU, GPU, memoria, temperatura y cuadros perdidos. Recuperar imágenes que antes descartaba el filtro puede aumentar el trabajo de algunas fuentes. Quedan por comprobar en hardware Camera2, MediaProjection, la pantalla externa, la recuperación remota desde reposo y los fallos inducidos de GPU. No se emitió a plataformas públicas.
