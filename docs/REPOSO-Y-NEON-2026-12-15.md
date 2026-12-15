# OBS abierto en el Samsung SM-S931B

El 15 de diciembre se observó la versión local NEON con Qt, modo Eco, USB conectado, batería al 13 %, sin proyección de pantalla y con ambos contadores de salida en cero. Se dejó OBS en segundo plano sin cambiar la escena.

## Interfaz y cámara

En cada muestra se descartó la primera lectura de top. Las siguientes cubren tres intervalos de tres segundos. Los porcentajes corresponden a un núcleo por hilo. Los registros están en out/neon/idle-top.txt y out/neon/background-top.txt.

| Hilo | OBS visible | Segundo plano antes de suspender cámara |
|---|---:|---:|
| qtMainLoopThread | 40,3–45,6 % | 1,3–5,0 % |
| OBS-Camera2 | 2,3–2,6 % | 3,0–3,3 % |

El perfil térmico limitaba la previsualización a 15 FPS. SurfaceFlinger registró 47,9 y 47,3 presentaciones por segundo en dos ventanas de 127 marcas de la superficie Qt. Esa superficie incluye la interfaz. La frecuencia no equivale a los FPS del vídeo. Los medidores visibles solicitan repintados cada 50 ms. No se pudo atribuir el coste a una función concreta mediante simpleperf.

Camera2 abrió la frontal en 1280 × 720, rango fijo 30–30, GPU sin copia y sin lectura por CPU. La actividad se pausó a las 08:03:36. A las 08:04:06 CaptureService suspendió las entradas y Android confirmó la desconexión de la cámara. La batería marcaba 42,0 °C al pasar al fondo y 41,6 °C a las 08:04:42. El nivel térmico seguía en 2. No se midió energía ni se aisló el efecto del brillo, la carga USB o el hardware de cámara.

## Prueba ARM64 de audio

El ejecutable local experiments/neon-audio/bench.cpp compara bucles equivalentes a android-sources.cpp y android-audio-monitor.cpp. Se compiló con NDK 29 y Clang -O3, fijado al núcleo 2. Se alternó el orden durante 40 rondas por caso tras cuatro de calentamiento. Se verificaron silencios, extremos de PCM16, tamaños irregulares y el cruce del límite del búfer circular estéreo. Medianas de la segunda ejecución en nanosegundos por bloque, disponibles en out/neon/audio.csv.

| Operación | C++ optimizado | NEON |
|---|---:|---:|
| Pico de 960 muestras | 112 | 84 |
| Pico y energía de 960 muestras para RMS | 1025 | 233 |
| Monitor estéreo de 192 fotogramas | 564 | 134 |
| Monitor estéreo de 1024 fotogramas | 2989 | 665 |

El monitor combina recorrido por tramos contiguos y NEON. No se atribuye toda la diferencia a las instrucciones vectoriales. La energía para RMS solo se necesita cuando está activo el seguimiento de voz del avatar. La conversión YUV a RGBA por CPU es otro candidato para dispositivos sin la ruta GPU y no se midió aquí.

## Prioridades para una próxima prueba

1. Medir y coordinar las actualizaciones de la interfaz, los medidores y las vistas horizontal y vertical. Comparar la misma escena con y sin medidores visibles antes de atribuirles el consumo.
2. En modo Eco y sin salidas, comprobar los rangos Camera2 y bajar la cadencia tras inactividad si el dispositivo lo admite. Restaurar antes de grabar, emitir o usar la repetición. Evitar cambiar exposición y tasa durante una salida.
3. Evaluar después las mejoras de audio con el monitor o avatar activos. Los microsegundos ahorrados por bloque no explican por sí solos el calor observado.
