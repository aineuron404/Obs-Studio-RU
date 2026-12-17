# Rendimiento móvil en OBS Android

Compilación de depuración ARM64 `0.7.0+2195b172b626`. En el estudio Flutter, pulsa el velocímetro de la barra superior **Rendimiento y modo de una mano**. Desplaza la barra horizontalmente si hace falta.

## Elegir un perfil

La [actualización de captura web](OPTIMIZACION-WEB-2026-12-16.md) incorpora una excepción en nivel térmico 2 para una fuente por hardware a 30 Hz y reduce el ritmo de la vista previa local en ese nivel.

Para reducir la carga durante un directo, empieza con **Eco** y comprueba la fluidez de los elementos web que se ven en el programa. Estos son los topes de cada perfil. La inactividad, la carga y el estado térmico pueden reducirlos.

| Perfil | Vista previa | Captura de fuentes web |
| --- | ---: | ---: |
| Eco | 15 FPS | 15 FPS |
| Equilibrado | 24 FPS | 30 FPS |
| Pro | 30 FPS | 60 FPS |

**Automático** selecciona Eco si Android indica poca RAM, hay hasta 4096 MiB de memoria o hasta cuatro núcleos. Selecciona Pro a partir de 7600 MiB, ocho núcleos y clase multimedia 33. En los demás casos usa Equilibrado. Se respeta la preferencia Eco de instalaciones anteriores.

La vista previa con cámara USB mantiene su propia política. Los perfiles conservan la resolución, los FPS y el bitrate configurados de salida. Una animación web puede verse menos fluida en la transmisión al reducir su frecuencia de captura. La reducción térmica de bitrate sigue siendo opcional.

Cuando Android aporta un pronóstico térmico a diez segundos, dos subidas consecutivas cerca del umbral pueden activar la protección anticipada. Limita la vista previa sin USB a 12 FPS y el navegador a 24 FPS como máximo. Cuando falta el pronóstico, siguen aplicándose los límites por estado térmico.

## Diagnóstico y controles

- Pulsa **Medir durante 20 segundos** en una escena representativa. El panel ordena fuentes y filtros por tiempo de actualización y dibujo medido en CPU por libobs. Los tiempos pueden solaparse. No equivalen a porcentajes de GPU ni a energía consumida.
- Activa **Modo de una mano** para tener accesos inferiores en pantallas verticales con altura suficiente. La preferencia se guarda en el dispositivo.
- El motor reutiliza gráficos sin cambios y reduce sincronizaciones de texturas. Sigue componiendo vídeo, transiciones y fuentes animadas al ritmo de salida.
- La recuperación incorpora reintentos espaciados de micrófono, cámara y captura web. SRT y RIST descartan los cuadros pendientes tras una desconexión y esperan un cuadro clave al reconectar. Conviene comprobar estas rutas con los periféricos y receptores reales.

## Prueba aislada en Windows

Se necesitan un teléfono ARM64 desbloqueado con ADB autorizado, espacio para grabar, Android SDK, Python, Node.js con las dependencias de `scripts/rtmp-receiver`, FFmpeg y FFprobe. Desde la raíz del proyecto, sustituye `SERIAL` por el identificador de `adb devices -l`.

```powershell
adb -s SERIAL install -r out/artifacts/OBS-Android-Perfiles-Pruebas-20261216.apk
python scripts/test-performance-device.py --serial SERIAL --minutes 15
```

Elige 15, 30 o 60 minutos por ejecución. Con `--minutes` el script siempre usa `org.obsandroid.port.egmtest`, separado de `org.obsandroid.port`. La prueba predeterminada usa una escena sintética, grabación MP4 y dos destinos RTMP locales a través de ADB. Los puertos 1935 y 18081 deben estar libres. El tiempo total incluye arranque, muestreo y decodificación.

Cada ejecución crea una carpeta en `out/performance-checks`. En `telemetry.ndjson` quedan las muestras guardadas en el PC aproximadamente cada tres segundos. Ante una interrupción conserva ese archivo. Consulta `telemetry-summary.json` para conocer los segundos cubiertos y `summary-host.json` para confirmar la validación audiovisual. Comprueba `media_validated` antes de considerar completa una prueba.

La CPU corresponde al proceso principal y 100 % equivale a un núcleo. La GPU es global del dispositivo y solo se registra con un contador compatible. Un valor nulo significa que no hay lectura. PSS estima la RAM del proceso. La temperatura es la de la batería. Los promedios omiten el arranque hasta el segundo 15. Compara la misma escena, brillo, alimentación, red y temperatura inicial.

## Qué se verificó

Se comprobaron la firma de ambas APK, las políticas de carga en Windows, 13 pruebas Flutter y tres pruebas de telemetría simulada. El método de escritura del informe procesó 3600 muestras sintéticas con un límite de 24 MiB de heap Java en el PC. Falta medir esta compilación en el teléfono.

La comparación previa de 68 segundos corresponde exclusivamente a `0.6.0+uvc-fluidity-r2-20261215` y `0.7.0+mobile-cadence-20261216`. Entre los segundos 16 y 68 el PSS medio pasó de 552 a 471 MB, la CPU de 61,7 a 62,5 % y la GPU global de 37,6 a 34,7 %. Ambas rondas mantuvieron 30 FPS. La batería terminó en 40,0 y 40,2 °C respectivamente. Estos datos no demuestran una reducción de temperatura sostenida.
