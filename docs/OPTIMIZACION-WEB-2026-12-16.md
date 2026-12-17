# Captura web y consumo en Samsung

16 de diciembre de 2026 · Galaxy S25 SM-S931B · Android 17 · Flutter · APK de depuración ARM64.

La versión de prueba `0.7.0+6e8c288fdc8e` se instaló en `org.obsandroid.port.egmtest`. La aplicación habitual conserva la versión `0.7.0+64795218c226`. Las dos APK generadas están en `out/artifacts`, con nombres `OBS-Android-Web-Eficiente-Pruebas-20261216.apk` y `OBS-Android-Web-Eficiente-20261216.apk`.

## Cambios

- Firefox evita iniciar por adelantado un proceso de contenido vacío. Las sesiones de los paneles ocultos se mantienen disponibles.
- En Android 14 o posterior, la captura por HardwareBuffer pide 30 Hz para fuentes web con FPS que dividen 30 exactamente. Se excluyen los avatares y las solicitudes de 24 o 60 FPS. Si la primera imagen no llega, se reintenta con el refresco del sistema y después con PixelCopy, sin recargar la URL.
- La captura usa avisos de imagen disponible y reutiliza objetos de PixelCopy. La app actualiza el número de fuentes visibles cuando cambia su estado. Al ocultar una fuente con pausa habilitada, libera la pantalla virtual y las importaciones EGL del lector retirado.
- El motor conserva la sincronización GPU y evita consultas repetidas de extensiones y un bloqueo de renderizado innecesario. Flutter suspende consultas y capturas de interfaz cuando deja de estar visible.
- La salida conserva resolución, FPS, bitrate y audio configurados. En nivel térmico 2, fuera de Eco y sin cámara USB, la vista previa local se limita a 12 FPS al interactuar y 8 FPS en modo monitor. En esas condiciones, una única fuente web por hardware configurada a 30 FPS con pantalla virtual de 30 Hz puede conservar los 30 FPS mientras no se active la alerta predictiva. Se conservan los límites de reposo, de calor intenso y de las demás fuentes. El intervalo efectivo de cada fuente se registra en `browser_work`.

## Método

Cada ronda de 95 segundos usa el estudio abierto, una página local con animación, transparencia y tono, grabación MP4 y dos destinos RTMP locales por USB. La prueba detiene el primer destino antes que el segundo. FFmpeg decodifica los tres archivos. El análisis de movimiento sigue la posición vertical del marcador verde en los primeros 90 segundos del segundo destino, a 1280 × 720 y 30 FPS. Exige que aparezca en cada cuadro y que avance en al menos el 99 % de los intervalos esperados.

Se suma el PSS de los procesos del paquete cada diez segundos del 10 al 90. Se calcula el uso de CPU a partir de los incrementos de tiempo de esos mismos procesos en ocho intervalos. El 100 % equivale a un núcleo. La GPU corresponde a todo el teléfono, con lecturas entre los segundos 11 y 90. Las temperaturas son de batería en las muestras 1 y 90 de la app. El nivel térmico lo aporta Android. La carga por USB y otras aplicaciones pueden afectar los valores.

## Mediciones

| Indicador | Perfiles | Optimización inicial |
| --- | ---: | ---: |
| Versión 0.7.0 | `2195b172b626` | `15688231c3a9` |
| Procesos | 7 | 6 |
| PSS conjunto | 876,8 MiB | 840,7 MiB |
| CPU conjunta | 97,87 % | 97,67 % |
| GPU del teléfono | 37,76 % | 35,44 % |
| Renderizado medio | 0,892 ms | 0,873 ms |
| Batería | 40,6 → 40,6 °C | 40,6 → 40,6 °C |
| Nivel térmico máximo | 1 | 1 |
| Cambios de posición | 2699 de 2699 | 2699 de 2699 |
| Cuadros perdidos por RTMP | 0 | 0 |

La primera comparación indica 36,1 MiB menos de PSS conjunto y 2,32 puntos menos de GPU global. La CPU apenas varió. El PSS del proceso principal por sí solo subió de 422,5 a 432,4 MiB. La diferencia del conjunto se concentra en procesos web. El termómetro de Android antes de abrir la escena marcaba 40,6 y 39,9 °C, respectivamente. Estas rondas cortas no demuestran ahorro térmico sostenido.

Una repetición con la compilación inicial detectó un arranque sin imagen web. La compilación intermedia `e0ce3ca5c335` incorporó la recuperación descrita arriba. En dos rondas con nivel térmico 2 se recibieron audio y video a 30 FPS sin pérdidas RTMP, pero el límite de 24 FPS produjo 2159 y 2125 cambios de posición en 2699 intervalos. En la primera solo se midió el conjunto de procesos del segundo 70 al 90. En la segunda faltó el marcador en 34 fotogramas del arranque. El ajuste de vista previa de la compilación final responde a estos resultados.

## Ajuste final con nivel térmico 2

| Indicador | Antes del ajuste | APK instalada |
| --- | ---: | ---: |
| Versión 0.7.0 | `e0ce3ca5c335` | `6e8c288fdc8e` |
| Ronda del archivo ZIP | repeticion | fluida |
| PSS conjunto | 845,8 MiB | 801,8 MiB |
| CPU conjunta | 100,88 % | 91,45 % |
| GPU del teléfono | 39,26 % | 31,75 % |
| Renderizado medio | 0,855 ms | 0,842 ms |
| Batería, muestras 1 y 90 de la app | 41,1 → 41,1 °C | 41,1 → 42,2 °C |
| Batería, primera y última lectura externa | 41,7 → 41,7 °C | 42,0 → 42,3 °C |
| Movimiento del segundo 5 al 90 | 2039 de 2549 | 2543 de 2549 |
| Cuadros perdidos por RTMP | 0 | 0 |

Al iniciar la escena y la transmisión juntas, en la APK instalada faltó el marcador en 51 de los 2700 cuadros iniciales analizados. El control estricto de movimiento falló. Desde el segundo 5 estuvo presente en los 2550 cuadros, con seis intervalos sin cambio y una pausa máxima de 67 ms. Para directos conviene abrir la escena y verificar que la página ya esté visible antes de emitir.

La batería alcanzó 42,5 °C según el muestreo externo. Las lecturas de la app pueden tener retraso por la caché. No se debe interpretar la reducción de CPU, GPU o PSS de una sola ronda como una garantía de menor temperatura. El ajuste se probó con el teléfono más caliente que en la comparación inicial, con actividad de otras aplicaciones y sin desactivar la protección térmica del sistema.

## Comprobaciones adicionales de la APK instalada

En la prueba de 45 segundos del 16 de diciembre, la captura se detuvo mientras la fuente estuvo oculta. Al mostrarla, el primer intento no entregó imagen. La recuperación automática recreó la pantalla con la frecuencia del sistema a 60 Hz y volvió a entregar imágenes por hardware. La prueba confirmó el escalado, los píxeles transparentes y semitransparentes, el audio, y la ausencia de errores de exportación o esperas agotadas. Con el refresco de respaldo y nivel térmico 2 vuelve a aplicar el límite web de 24 FPS.

El 17 de diciembre se repitió la prueba de 95 segundos con la misma APK desde arranque en frío. En los primeros 90 segundos del segundo destino RTMP, los 2700 cuadros mostraron el marcador y los 2699 intervalos mostraron movimiento. La grabación y los dos destinos superaron la decodificación completa. Los dos destinos informaron cero pérdidas.

| Indicador | Perfiles, 16 dic. | Instalada, 17 dic. |
| --- | ---: | ---: |
| Carpeta del ZIP | perfiles | fria |
| Procesos | 7 | 6 |
| CPU conjunta | 97,87 % | 91,73 % |
| GPU global | 37,76 % | 32,91 % |
| PSS conjunto | 876,8 MiB | 820,4 MiB |
| Renderizado medio | 0,892 ms | 0,834 ms |
| Batería de la app, muestras 1 y 90 | 40,6 → 40,6 °C | 35,9 → 37,2 °C |
| Nivel térmico máximo | 1 | 0 |
| Movimiento | 2699 de 2699 | 2699 de 2699 |

La nueva ronda empezó con la batería 4,7 °C más fría y un brillo de 206 frente a 202 en la escala del dispositivo. El registro externo de la ronda nueva pasó de 35,9 a 37,4 °C y llegó a 37,9 °C. Estas diferencias impiden atribuir el cambio de temperatura al código. La comparación es descriptiva y no sustituye una prueba de 30 minutos por versión con inicio térmico equivalente.

La primera prueba con el estudio ya abierto quedó interrumpida el 16 de diciembre y se excluyó. Se repitió el 17 durante 35 segundos (`abierta2`). El segundo destino RTMP recibió 34,03 segundos a 30,03 FPS, sin pérdidas notificadas ni errores de decodificación. La ventana de 35 segundos quedó incompleta. En los 34 segundos enteros disponibles aparecieron 1020 de 1020 marcadores, con 1011 cambios en 1019 intervalos. El MP4 local duró 35,83 segundos.

En el ZIP, las carpetas `optimizada` y `final` corresponden a compilaciones intermedias, `recuperacion` contiene la prueba de ocultar y mostrar, y `fluida`, `fria` y `abierta2` son rondas de la versión instalada. El SHA-256 de la APK de pruebas es `f1170e4a09fb74b26885f0c3850630e323370a4a63d53bf519659eb1b079ea9b`.

## Reproducción

Con el estudio de pruebas abierto y los [requisitos de medición](PERFILES-MOVILES-2026-12-16.md) instalados, sustituye SERIAL por el dispositivo y RUTA por el directorio que imprime la primera prueba.

```powershell
python scripts/test-performance-device.py --serial SERIAL --package org.obsandroid.port.egmtest --mode smoke --seconds 95 --keep-studio --host-decode --telemetry
python scripts/check-browser-motion.py RUTA
python scripts/test-performance-device.py --serial SERIAL --package org.obsandroid.port.egmtest --mode adaptive --seconds 45 --keep-studio --host-decode --telemetry
```

El script de dispositivo registra el proceso principal. El archivo de mediciones incluye aparte los CSV del conjunto de procesos y del movimiento. Los resultados corresponden a esta escena sintética. Una cámara, un juego o un servidor público pueden cambiar el consumo.
