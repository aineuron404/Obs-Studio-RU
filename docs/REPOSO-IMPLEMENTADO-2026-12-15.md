# Ahorro en el estudio Qt del Samsung SM-S931B

Versión local instalada `0.6.0+idle-20261215-main`. APK en `out/artifacts/OBS-Android-Reposo-20261215.apk`. Las bibliotecas Qt y JNI de la prueba aislada y de la instalación principal tienen las mismas huellas SHA-256.

## Comportamiento

Tras 15 segundos sin interacción en Qt y sin salidas, la aplicación limita las vistas previas horizontal y vertical y la captura de fuentes web a 6 FPS. Los medidores se actualizan a 5 Hz. Se solicita a Camera2 el rango de 15 FPS cuando se ofrece y no hay seguimiento facial ni exposición manual. Los paneles web ocultos ordinarios se descargan tras otros 15 segundos si continúan inactivos. Los paneles para emitir se conservan. El audio PCM16 y el monitor estéreo usan NEON en ARM64.

El toque, el teclado y el aviso de emisión restauran los límites habituales. La comprobación de salidas consulta todas las mezclas de libobs. Si un complemento inicia una salida sin mandar el aviso, la comprobación de reposo puede tardar hasta 500 ms más la latencia del dispositivo. No se alteran la configuración de vídeo ni los codificadores. La proyección de pantalla activa, UVC o el panel flotante expandido impiden el reposo de esta interfaz.

## Verificación en el teléfono

- En la escena del usuario y con modo Eco, Qt pasó de 40,3–45,6 % de un núcleo a 20,0–23,0 % en dos muestras de tres intervalos de tres segundos. La superficie de la interfaz pasó de 47–48 a 19–20 presentaciones por segundo. El indicador general de OBS marcó 4,8 % de CPU y 5 % de GPU en la segunda muestra. Los porcentajes del hilo y de la aplicación tienen denominadores distintos.
- Camera2 confirmó 30 → 15 → 30 → 15 FPS. El toque a las 08:15:53,725 restauró el rango normal de cámara a las 08:15:53,727 y el segundo reposo se activó a las 08:16:08,729. Son tiempos de solicitud, no de llegada de la primera imagen del sensor.
- Con USB conectado la batería marcó 41,1 °C al iniciar la primera medición y 40,6 °C en la segunda. No se controló el estado térmico inicial ni se midió autonomía. No se puede extrapolar el cambio de CPU a batería o temperatura sostenida.
- La prueba local de 24 segundos con dos destinos RTMP horizontales, dos verticales y una grabación mantuvo 30 FPS mínimos y 4,27 ms máximos de renderizado por muestra. Se decodificaron los cinco archivos sin errores. Evidencia en `out/performance-checks/vertical-20261215-081339`.
- La fuente web sintética entregó audio silencioso y el píxel semitransparente quedó en RGB (123, 1, 119). Los mismos resultados aparecen en la prueba previa y actual, en `smoke-20261215-081432` y `smoke-20261215-081239`. El control de color falló en ambas versiones. La decodificación no valida audio audible. No se probó una emisión pública ni el audio de un micrófono real en la red.
- La verificación de los 40 parches y 129 entradas del manifiesto pasó. Las pruebas de pico, energía y monitor de audio en ARM64 coincidieron con la referencia escalar. Evidencia en `out/idle`.
