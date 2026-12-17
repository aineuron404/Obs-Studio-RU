# Menor carga durante la transmisión en Android

APK de depuración ARM64 `0.7.0+live-eco-20261216` en `out/artifacts/OBS-Android-Live-Eco-20261216.apk`. Compilada con RustMedia y NDI. Los ajustes de resolución, FPS y bitrate de salida se conservan. Las políticas térmicas y de red previas del codificador siguen vigentes.

## Vista previa

En el estudio Qt visible, tras 12 segundos sin interacción y con una salida o captura de pantalla activa, solo se limita la vista previa. El toque y el teclado recuperan el límite interactivo. Cuando hay una cámara USB activa o el panel flotante está expandido se conserva el comportamiento interactivo. El reposo a 5 FPS sigue reservado para cuando no hay actividad que exija mantener las entradas despiertas.

| Nivel térmico efectivo | Monitor sin interacción | Monitor con Eco |
| --- | ---: | ---: |
| 0 | 15 FPS | 10 FPS |
| 1 | 12 FPS | 10 FPS |
| 2 | 10 FPS | 10 FPS |
| 3 o superior | 6 FPS | 6 FPS |

El nivel efectivo incluye la previsión de Android y el ahorro de batería. El nuevo modo de monitor no reduce el ritmo de las cámaras ni de las fuentes web. Qt dibuja los medidores a 10 Hz con la vista previa entre 7 y 15 FPS y a 5 Hz por debajo de ese intervalo. El procesamiento de audio continúa. El motor evita activar el contexto gráfico de las vistas previas si ninguna necesita dibujarse. Un cambio de tamaño, la primera imagen o un cambio de espacio de color tienen prioridad.

## Texturas de libobs

El parche `0041-android-live-efficiency.patch` reserva inicialmente cuatro texturas por mezcla de codificación RGBA. Ante una cola llena puede crecer hasta diez. Si falla la ampliación se conserva la duplicación de cuadros de OBS y se suspende el crecimiento hasta reiniciar el codificador. La ruta P010 mantiene su reserva anterior.

Cuando el lienzo y la salida tienen el mismo tamaño se evita una textura adicional de escalado. A 1920 × 1080 con cuatro bytes por píxel, las seis texturas iniciales evitadas equivalen a 47,46 MiB y el destino de escalado a 7,91 MiB. Estas cifras son tamaños teóricos de píxeles. La asignación física, la compresión del controlador y el crecimiento de la cola pueden cambiar el consumo observado.

Cuando se reescala una salida RGBA, el codificador puede recibir directamente la textura de escalado a cambio de una libre. Se mantienen las barreras de sincronización y la copia de respaldo para la escena original, las capturas sin codificar simultáneas y los cuadros con varias repeticiones.

## Comprobaciones

- Compilación ARM64 de libobs, Qt y APK completada. Firma APK v2 válida. Los identificadores de compilación de libobs y Qt empaquetados coinciden con los binarios generados.
- `python scripts/verify-patch-manifest.py --local-source out/src/obs-studio` verificó 41 parches y 130 entradas.
- `scripts/test-thermal-policy.ps1` y `scripts/test-source-performance.ps1` pasaron en Windows. La prueba de la cola usa texturas simuladas. La simulación local del temporizador de Qt comprobó el toque, USB, inicio remoto, reposo y vuelta al primer plano. Registro en `out/live-budget/transitions.log`.
- ADB no detectó un teléfono. Quedan pendientes la instalación y la comparación sostenida en el dispositivo. Conviene repetir la misma escena con y sin escalado, salida horizontal y vertical, y captura simultánea. Comparar temperaturas inicial y final, estado térmico, CPU, GPU, PSS, cuadros perdidos y decodificación con las mismas condiciones de brillo, carga, red y duración.
