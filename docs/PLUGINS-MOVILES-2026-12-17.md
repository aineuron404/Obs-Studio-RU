# Plugins móviles y automatización

La compilación ARM64 con `-WithMobilePlugins` incluye los módulos opcionales de OMT y Advanced Scene Switcher, y el modelo multilingüe de Whisper. En Flutter, pulsa el icono de rompecabezas de la barra de herramientas. El panel **Plugins y automatización** se aplica a la sesión del estudio local. Al volver a abrir la aplicación el director queda apagado. Los filtros que se agregan a una fuente sí se guardan con esa fuente.

## Controles

| Función | Dónde y cómo utilizarla | Límites |
| --- | --- | --- |
| Director automático | En Qt, **Herramientas → Director automático** abre el módulo Advanced Scene Switcher. En Flutter el director móvil alterna A y B con un intervalo de 3 a 3600 segundos. | El editor de macros original pertenece al frontend Qt. El director móvil cambia el programa al aire incluso en modo Estudio. |
| Director por voz | Selecciona dos micrófonos activos y la escena de cada participante. | Usa niveles del mezclador cuatro veces por segundo. Exige tres lecturas consecutivas con una diferencia mínima de 5 dB y espera 2,5 s entre cambios. El ruido y la música pueden activarlo. |
| MIDI | Conecta el controlador antes de abrir el panel. Selecciona un puerto y dos números MIDI distintos para A y B. | Admite Note On, Program Change y Control Change desde 64. Es un controlador nativo Android de dos escenas, sin mapeo completo de acciones de escritorio. |
| Subtítulos | Crea una fuente de texto dedicada y déjala visible. En los filtros del micrófono agrega **LocalVocal · Subtítulos locales** y selecciona el destino e idioma. | Adaptación del filtro de transcripción. Usa texto de OBS, sin traducción, exportación de archivos o identificación de hablantes. Sobrescribe el texto del destino elegido. |
| Shader | En los filtros de video, selecciona **Filtro Shader GPU → Shader personalizado**. Prueba `float4(1.0 - src.rgb, src.a)`. | Admite una expresión de color en la sintaxis de efectos de OBS con `src`, `uv`, `elapsed_time` y `param_scale`. No importa archivos arbitrarios del plugin de escritorio. Si falla la compilación se mantiene el efecto anterior durante esa sesión. |
| Audio Monitor | Añade **Monitor de Audio** como filtro de la fuente y elige la salida y el volumen. | AAudio solicita el dispositivo seleccionado. Android puede limitar rutas simultáneas. Revisa la selección al reconectar auriculares, ya que el ID puede cambiar. |
| OMT | Agrega la fuente OMT con la dirección del emisor. Para enviar, usa **Herramientas → OMT Output Settings** en Qt. | Requiere un equipo compatible en la LAN. |
| SRTLA | En **Herramientas de producción → Salidas**, elige **SRTLA** e introduce el host y el puerto del receptor SRTLA v2. El receptor debe reenviar a un servidor SRT. | Experimental. Solicita Wi-Fi y datos móviles mientras la salida esté activa. Puede generar cargos. Una sola ruta disponible equivale a una sola conexión. Un servidor SRT ordinario no entiende las cabeceras SRTLA. |
| Reconexión rápida | Activa el aviso de disponibilidad de red en el panel de plugins. | Acorta la espera de recuperación de los emisores SRT y RIST. RTMP conserva la reconexión de libobs. Nunca inicia transmisiones detenidas manualmente. |
| Pantalla negra | Bloquea el estudio y pulsa **Pantalla negra**. Toca una vez para recuperar los controles. Después usa el desbloqueo habitual. | Atenúa la ventana, suspende la vista previa local y oculta el reloj. La pantalla permanece encendida. Evita usarla si estás compartiendo la pantalla completa del teléfono. |
| Avisos térmicos | Actívalos desde el panel de plugins. | Android muestra avisos al subir el nivel de riesgo. La política de bitrate sigue siendo opcional. |

## Consumo y calidad

El filtro de voz carga el modelo solo al recibir señal suficiente. Usa dos hilos de inferencia, ventanas de tres segundos y una cola de una ventana pendiente. Si el teléfono se atrasa, conserva la ventana más reciente. El mezclador no espera a la inferencia. El modelo se libera tras 20 segundos sin trabajo. Son posibles errores de transcripción, texto parcial y retraso. Para eliminar el coste de inferencia, desactiva el destino del filtro o quítalo.

La aplicación compila el shader al cambiar la expresión. El coste de cada fotograma depende de la expresión. El monitor libera el flujo AAudio al dejar de recibir audio. El transporte SRTLA usa un único codificador para ambos enlaces y reutiliza los búferes UDP. Activar ambas radios puede aumentar el consumo y la temperatura. Estos cambios no garantizan una temperatura concreta.

## Compilación y pruebas

Prepara las dependencias de [OMT](../README.md) y [Advanced Scene Switcher](VERIFICACION-DIRECTOR-AUTOMATICO.md). El script de voz requiere Git, curl, CMake, Ninja y el NDK del proyecto. Descarga el modelo solo en el PC de compilación y comprueba su SHA-256.

```powershell
./scripts/build-apk.ps1 -WithMobilePlugins -RegressionApp
./scripts/test-mobile-plugins.ps1
python scripts/check-mobile-plugins.py --serial SERIAL
```

La prueba Android requiere la APK de regresión ya instalada y FFmpeg en el PC. Usa una muestra de voz de whisper.cpp. Se ejecuta con el motor libre y escribe el resultado en `out/mobile-plugins/device-report.json`. Las pruebas de escritorio usan dos rutas UDP locales y mensajes MIDI sintéticos.

## Verificación del 17 de diciembre de 2026

Se generaron dos APK de depuración ARM64 con firma verificada y versión `0.7.0+7044acb2022f`. Solo se instaló `org.obsandroid.port.egmtest`. La aplicación principal conservó la versión `0.7.0+64795218c226`.

En el Samsung SM-S931B se registraron la entrada y salida OMT y los filtros de audio y subtítulos. Se compiló una expresión de shader en la GPU. La prueba de LocalVocal convirtió una muestra de voz inglesa de tres segundos en texto de OBS. Esta prueba se realizó antes de la de transmisión. Durante la medición de transmisión el reconocimiento de voz estaba inactivo.

Pasaron las 15 pruebas de Flutter, el análisis de Dart y las pruebas de mensajes MIDI, decisión por niveles y SRTLA con dos sockets locales y retirada de una ruta. Quedan sin comprobar un controlador MIDI físico, distintas salidas de auriculares, conversación entre dos personas, macros avanzadas en Qt en esta versión, un receptor OMT externo, SRTLA por dos redes físicas, reconexión al cambiar de operador y la visibilidad de los avisos y de la pantalla negra en uso real.

### Prueba de ocultar y recuperar una fuente web

Las dos compilaciones de esta tabla ya incluyen los plugins. El ajuste final acorta la espera del monitor tras dejar de recibir audio. La escena sintética cambia el tamaño de la página, la oculta y la muestra otra vez. Se grabó en MP4 y se enviaron dos salidas RTMP a un receptor local por USB.

| Indicador en 45 segundos | Antes del ajuste de AAudio | Final |
| --- | ---: | ---: |
| Compilación | a9040a67e5f6 | 7044acb2022f |
| CPU del proceso principal, 100 % por núcleo | 39,97 % | 39,64 % |
| GPU del teléfono | 20,57 % | 13,01 % |
| Lecturas de GPU | 10 | 8 |
| PSS medio del proceso principal | 445,3 MB | 450,5 MB |
| Batería | 40,6 → 40,8 °C | 40,4 → 40,6 °C |
| Silencio del monitor durante la pausa | 2,12 s | 0,21 s |
| FPS mínimos de OBS | 30 | 30 |
| Cuadros perdidos por los destinos RTMP | 0 | 0 |

El silencio se calculó con la diferencia de `starved_frames` de AAudio entre las muestras 21 y 35 dividida por 48 000. Mide silencio generado por el monitor local durante la pausa de la fuente. En ambas pruebas se verificaron transparencia y reanudación y se decodificaron los tres archivos sin errores. La duración recibida puede ser menor que la ventana del medidor por el arranque de los destinos. La GPU global depende de otras aplicaciones y del momento de muestreo. Estas pruebas no miden la potencia en vatios ni demuestran una mejora térmica sostenida.

## Fuentes técnicas

- [LocalVocal](https://github.com/royshil/obs-localvocal/tree/4905261e1d10f689c7d7cf26a46dab980ef7579d). Se adaptaron el identificador del filtro, las propiedades de destino e idioma y la escritura de subtítulos a una fuente de texto.
- [whisper.cpp 1.7.6](https://github.com/ggml-org/whisper.cpp/tree/a8d002cfd879315632a579e73f0148d06959de36) y [Whisper Tiny multilingüe Q5_1](https://huggingface.co/ggerganov/whisper.cpp/blob/main/ggml-tiny-q5_1.bin). Licencias incluidas en el paquete de voz.
- [Protocolo SRTLA de BELABOX](https://github.com/BELABOX/srtla/tree/37862da3d0c13b46956efd3f88877053293d97d6). Implementación Android propia del registro, mantenimiento y distribución de paquetes entre dos rutas. No incluye el software del receptor.
