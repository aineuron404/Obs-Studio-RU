# Auditoría EGM de los ciclos de OBS en Android

16 de diciembre de 2026 · Proyecto `2f9b492` con cambios locales, incluido el parche 0041 · OBS base `0c790bd0151fb9f574867e025ecf57e6eedc58e2`.

**Decisión recomendada.** Conservar los relojes de video y audio. Ajustar primero la producción de imágenes de cada fuente a la demanda real de los consumidores. En una emisión a 30 FPS con una cámara que está entregando 60, el primer ensayo es pedir 30 al sensor si el resto de consumidores lo permite. Si ya entrega 30, este cambio no aporta ahorro. Para escritorio compartido o juegos interesa además corregir cómo se eligen imágenes de la pantalla.

**Resultado.** Hay dos bloqueos condicionales en el manejo de errores del codificador y varios riesgos de cadencia. No se han reproducido los bloqueos en un teléfono. No hay evidencia suficiente para atribuir una reducción de temperatura a la APK actual. La revisión no modifica el programa.

## Qué reloj hace cada trabajo

Las rutas de libobs y frontend se refieren a `out/src/obs-studio/`. Los archivos Java están bajo `android/app/src/main/java/org/obsandroid/port/` y los archivos JNI bajo `android/app/src/main/cpp/`.

| Trabajo | Qué determina su ritmo | Implicación para el teléfono |
| --- | --- | --- |
| Composición y salida | `obs.c:727` calcula el intervalo con el numerador y denominador de FPS. `obs-video.c:860–916,1202–1281,1338–1389` programa las entregas y contabiliza retrasos. | A 30 FPS hay 33,33 ms entre imágenes, a 60 hay 16,67 ms. El hilo espera hasta el plazo. No hay una frecuencia fija de CPU de PC que sustituir. |
| Fuentes y mezclas | `obs-video.c:40–96,971–987` recorre fuentes y vistas. `obs-source.c:1406–1479` procesa transiciones, medios, activaciones, filtros y callbacks. | Bajar la vista previa no elimina la composición de una emisión activa. Una fuente oculta puede necesitar procesar su desactivación. |
| Captura | Camera2, proyección y pantalla virtual web entregan imágenes según sus propios eventos. `android-sources.cpp:967–987` entra en el contexto gráfico y copia la imagen aceptada a una textura. | El trabajo evitable empieza antes de la composición. Una entrada de 60 puede generar hasta 60 copias por segundo aunque la mezcla consuma 30 imágenes distintas como máximo. |
| Presentación local | `obs-display.c:257–276`, `obs-video.c:1246–1256` y `StudioIdle.java:12–69` limitan las presentaciones. | Qt reduce el monitor a 6–15 FPS tras 12 s sin interacción en directo, con excepciones. El monitor y la emisión pueden tener ritmos distintos. |
| Audio | `media-io/audio-io.h:31` y `audio-io.c:205–235` procesan 1024 muestras por canal por bloque. | A 48 kHz son 21,33 ms por bloque. Mantener este reloj independiente del refresco de pantalla. |
| Sistema y temperatura | `ThermalController.java:22–34,87–130` consulta el pronóstico cada 15 s y espera 20 s de enfriamiento para relajar límites. `obs-android-performance.c:71–102` comunica duración y objetivo del hilo gráfico con ADPF opcional. | ADPF está desactivado por defecto en `GraphicsPerformanceSettings.java:10–17` y se suspende con nivel interno ≥ 2, incluido Eco. Probarlo por separado si hay margen. |

El OBS original ya usa plazos de salida (`git show HEAD:libobs/obs-video.c` en la copia de OBS, líneas 1112–1170). Android añade reposo y límites. Con la aplicación en segundo plano, sin pantalla ni salida, el bucle todavía procesa las fuentes y duerme 100 ms por vuelta. En primer plano sin salida puede esperar al límite de vista previa. Con salida, mantiene el reloj de video. Véase `obs-video.c:1210–1230,1295–1338`.

El [sincronizador de pantalla de Android](https://developer.android.com/reference/android/view/Choreographer) sirve para programar trabajo visible. La [frecuencia solicitada a una superficie](https://developer.android.com/media/optimize/performance/frame-rate) es una preferencia que el sistema puede ignorar. Usar el refresco de la pantalla como reloj maestro introduciría dependencia del panel incluso al transmitir en segundo plano. Mantener el reloj monotónico de salida también permite 29,97 y 59,94 FPS.

## Evidencia reproducible

Ejecutar `node docs/audits/2026-12-16/cadencia.mjs` desde el proyecto. El [modelo](cadencia.mjs) reproduce la aritmética de los filtros con eventos regulares durante 60 s. Se supone Eco apagado, una fuente, sin retrasos, con el primer evento aceptado y el reloj web en milisegundos enteros. La alternativa mantiene plazos anclados al origen con el cociente exacto de FPS. Los valores son imágenes aceptadas por segundo antes de componer. No miden energía, FPS codificados ni la frecuencia real de una pantalla virtual.

| Ruta | Entregas por segundo | Objetivo | Filtro actual | Plazos acumulados |
| --- | ---: | ---: | ---: | ---: |
| Pantalla | 60 | 30 | 30 | 30 |
| Pantalla | 90 | 60 | 45 | 60 |
| Pantalla | 120 | 60 | 60 | 60 |
| Pantalla | 60 | 24 | 20 | 24 |
| Pantalla | 60 | 30000/1001 | 30 | 29,97 |
| Web opaca por HardwareBuffer | 60 | 30 | 20 | 30 |
| Web opaca por HardwareBuffer | 60 | 60 | 40 | 60 |
| Web opaca por HardwareBuffer | 120 | 30 | 26,67 | 30 |

Con 90 entregas por segundo llegan imágenes cada 11,11 ms. El umbral actual para 60 FPS es 15,5 ms. Al reiniciar la cuenta en cada aceptación, pasa una imagen cada 22,22 ms. El modelo alternativo reparte dos aceptaciones cada tres eventos. **Recuperar fluidez puede aumentar la carga.** Para ahorrar conviene eliminar entregas excedentes en origen y medir aparte la corrección de cadencia. El modelo no prueba cambios de frecuencia, pausas, bloqueo de GPU ni imágenes finales de contenido estático.

## Hallazgos y acciones

### Bloqueos condicionales que conviene resolver antes de modificar la cola GPU

1. **Motor-1. El hilo de codificación puede esperarse a sí mismo.** Si falla `eglSwapBuffers`, `android-encoders.cpp:589–592,1219–1221` devuelve error. El hilo restablece su evento de inactividad antes de codificar y lo señala al final en `obs-video-gpu-encode.c:62,171,202,228`. En medio, `obs-encoder.c:1372–1399,418–419` puede entrar en `full_stop` y `stop_gpu_encode`. Si la ruta GPU continúa disponible, `obs.c:3272` espera el evento que el propio hilo debe señalar. Delegar la parada, conservar las referencias hasta devolver la textura y probar una falla inducida al emitir y grabar simultáneamente.
2. **Motor-2. Una inicialización GPU fallida puede dejar un codificador activo sin recursos.** En `obs-video-gpu-encode.c:253–297` puede fallar la primera reserva o la creación del hilo. `obs.c:3231–3255` libera recursos y devuelve falso sin aumentar el contador. `obs-encoder.c:380–409` ignora el resultado y marca activo. Si se retira esa conexión, `obs.c:3263–3272` descuenta un alta inexistente y puede pasar un evento nulo a `util/threading-posix.c:76–81`. Propagar el error y deshacer solo las altas completadas. Verificar que un segundo inicio funciona. El respaldo por duplicación del parche 0041 cubre el crecimiento posterior, no esta inicialización.

La base original contiene ambas secuencias de gestión de conexiones. No hay evidencia de que el último ajuste haya introducido estos fallos ni de que expliquen el calor.

### Hallazgos mayores en la adaptación móvil

| Referencia | Hallazgo y efecto | Ajuste y prueba |
| --- | --- | --- |
| Captura-1 | `ScreenController.java:176–203` reinicia el plazo en la última aceptación y `obs-jni.cpp:59–69` trunca el cociente. `BrowserSourceManager.java:359–398` y `ThermalBudget.java:50–52` redondean y reinician la espera web. Una última imagen temprana puede perderse si no hay más eventos. | Usar plazos acumulados en nanosegundos. Conservar como máximo una actualización pendiente y liberarla al sustituirla o cerrar. Rearmar tras pausa sin ráfagas. Probar animación que termina en una imagen fija. |
| Captura-2 | `CameraController.java:200–207,506–530,597–608,655–705` permite pedir 60 independientemente de la salida. El filtro a 5 FPS solo opera en reposo. `android-sources.cpp:848–919,967–987` permite reemplazar la textura antes de dibujarla. | Comparar 60 y 30 con salida a 30. Configurar una frecuencia compatible por cámara según el consumidor más exigente. Respetar exposición manual, seguimiento, grabación independiente y elecciones explícitas. Contar capturas, copias y cuadros distintos usados. |
| Captura-3 | Si falla la importación de la web opaca, `android-browser.cpp:1228–1233` desactiva la textura y devuelve −2. `GpuImageLease.java:65–67` rechaza la entrega. Se marca el cambio, pero `BrowserSourceManager.java:398,473–475` sigue bloqueando PixelCopy mientras esté activa la ruta de HardwareBuffer. | Tras fallo persistente, cambiar de ruta de forma controlada y evitar recrear inmediatamente la fallida. Probar con una página estática, audio y una falla inducida. |
| Motor-3 | La miniatura de Programa remoto solicita RGBA 480 × 270 a cada cuadro mientras está conectada. Copia cada 160 ms y se desconecta tras 2,5 s sin petición. El escalado ya ocurrió. Véanse `WebRemoteServer.java:461,678–700`, `obs-session.cpp:255–309`, `media-io/video-io.c:148–159`. | Usar `obs_add_raw_video_callback2` con divisor adecuado y revisar el filtro de 160 ms para evitar una segunda reducción. Disminuye escalados de CPU. El acceso GPU a CPU de la mezcla sigue activo. Solo aplica al usar la miniatura. |
| Ritmo-1 | Después de suspender entradas en segundo plano, un inicio remoto puede producir los primeros cuadros antes de recuperar voz o cámara. `CaptureService.java:51–76,97–136,209–220,543–546` y `frontend/utility/android-tools.cpp:1566–1571,1612–1617,6675–6692` reaccionan a la salida iniciada. `OBSBasic_Recording.cpp:142–155,187–197` muestra el orden. | Preparar las entradas solicitadas antes de iniciar, con espera acotada y aviso si no están disponibles. Probar con audio y movimiento continuos después de 10 s en segundo plano. |
| Ritmo-2 | El Programa externo es otro `obs_display` en `obs-session.cpp:1036–1059`. Comparte límite con el teléfono y no cuenta por sí solo como salida en `CaptureService.java:86–90` y `obs.c:3285–3299`. Podría caer a 5 FPS en reposo o a 6–15 durante emisión. | Darle cadencia propia y tenerlo en cuenta al decidir si pueden descansar las entradas y hasta cuándo duerme el compositor. Probar conectar y desconectar con y sin emisión. |
| Ritmo-3 | `obs-android.c:11–16` cambia el límite, pero no interrumpe la espera en `obs-video.c:1295–1326` ni invalida el plazo anterior de `obs-display.c:257–276`. Un toque o inicio puede esperar lo que reste del periodo de 200 ms a 5 FPS. | Despertar el hilo al aumentar la demanda en reposo e invalidar plazos obsoletos. Medir desde la acción hasta la primera imagen nueva. |

**Ritmo-4, alcance y medición.** El temporizador de 12 s se conecta en `QtObsActivity.java:959–979,1062–1073`. Flutter y Compose notifican primer plano sin activar ese mismo temporizador. En reposo `obs-video.c:1326–1333` puede publicar los FPS nominales aun cuando se presenta a 5. Añadir contadores por superficie antes de comparar interfaces. El modo Eco también cambia cámara y pantalla, de modo que alternarlo durante una prueba mezclaría varios efectos.

**Motor-4, RAM.** Por mezcla NV12 a 1080p, las seis ranuras de CPU reservan unos 17,8 MiB nominales (`obs.c:43`, `media-io/video-io.c:224–236,262`, `video-frame.c:223`). Estudiar su reserva al primer uso, midiendo la latencia del primer cuadro. Con codificación RGBA, estudiar si el segundo par Y/UV de 2,97 MiB puede omitirse usando el par normal cuando también hay captura sin codificar (`obs.c:179–211`, `obs-video.c:593–628`). Mantener P010, señalización de capacidades y propiedad de texturas. Los importes son tamaños de datos, no ahorros demostrados en memoria residente.

**Propuesta descartada.** Saltar una mezcla sin codificador local puede romper la salida vertical. `android-multistream.cpp:670–695` consume la textura principal. También hay transiciones, filtros y callbacks que dependen del ciclo de fuentes. Exigir un mapa de consumidores antes de suspender mezclas completas.

## Qué se midió y qué falta

En `out/performance-checks/vertical-20261215-145538/report.json` y `summary.json` hay 90 muestras de la versión anterior `0.6.0+eco-depth10-20261215`. El mínimo reportado fue 30 FPS. La media de las muestras de tiempo de render fue 1,30 ms y el máximo de esas medias fue 3,55 ms. Hubo dos codificadores de superficie y cero cuadros de video codificados por CPU. La batería pasó de 35,4 a 38,4 °C durante la prueba con carga USB. La memoria PSS máxima fue 610 MiB. Las 90 muestras indicaban un límite de vista previa de 30 FPS.

La prueba añadió una captura de comprobación de 320 × 180 (`android/app/src/debug/cpp/performance-probe.cpp:153–200`). El contador final fue 2776 cuadros sin codificar. Eso activa trabajo de descarga incluso con MediaCodec por superficie. El tiempo de render no mide el consumo de toda la GPU ni incluye todos los hilos. Esta ejecución no valida el modo monitor nuevo ni sirve para calcular cuántos grados ahorrará.

**Reproducibilidad.** Se aplicaron los 41 parches en una copia separada del commit fijado. Los 130 archivos del manifiesto coinciden allí. Al comparar con `out/src/obs-studio` normalizando CRLF, 111 coinciden y 19 difieren. El bucle de video, la cola GPU y el criterio de vista previa sí coinciden. Entre las diferencias están el monitor AAudio en `libobs/cmake/os-android.cmake` frente al monitor nulo del conjunto de parches, la detección P010 en `libobs-opengl/gl-subsystem.c` y funciones de Qt. El binario local y el extraído de la APK comparten el identificador `30c305b4f08fd40df2d90e4328747a84c2f93548` y el extraído requiere `libaaudio.so`. Alinear primero las fuentes si se comparan dos compilaciones. El verificador de parches por sí solo no demuestra identidad con el árbol local.

**Ensayo recomendado.** Mantener el mismo teléfono, brillo, escena, resolución, bitrate, conexión, temperatura inicial y estado de carga. Usar un receptor RTMP local, registrar el video y repetir en orden alternado con intervalos de enfriamiento. Separar una prueba de cámara a 30 y 60 con salida a 30, otra de pantalla con movimiento a 90 y objetivo 60, y una tercera con miniatura remota activada y desactivada. Registrar durante al menos 15 minutos por variante el tiempo de CPU por hilo, carga global de GPU identificada como tal, PSS, estado térmico, temperatura de batería y energía si está disponible. Contar imágenes únicas recibidas, copias por fuente, presentaciones, pérdidas, desfase audiovisual y latencia al reactivar. Desactivar la sonda de píxeles para medir consumo habitual. Repetir con la sonda para comprobar contenido. Aceptar cada ajuste solo si mejora la métrica buscada sin degradar la salida.

**Método.** Una ronda EGM adaptada a la auditoría de software existente con el [estándar del proyecto](../2026-11-30/criterios.md) y el [informe de ahorro](../../AHORRO-EN-DIRECTO-2026-12-16.md). Tres revisores sin historial de la conversación completaron las lecturas de implementación, arquitectura de capturas y política térmica. Se contrastaron sus hallazgos con las fuentes. No se declara convergencia. ADB no detectó un teléfono. No se instaló ni modificó la aplicación.
