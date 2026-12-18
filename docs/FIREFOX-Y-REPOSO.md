# Firefox y reposo en OBS Android

Los paneles de Flutter y Qt, Navegador, HTML Source, el chat web y flotante y el visor de avatares usan GeckoView. Cada página mantiene una sesión y todas comparten un motor Firefox por proceso. Android puede mostrar varios procesos de contenido, GPU, multimedia, utilidades e informes de fallos. El número de procesos de contenido no equivale al número de paneles.

## Paneles compartidos

Flutter y Qt guardan los paneles en `BasicWindow/ExtraBrowserDocks` de `user.ini`. Cuando abrís Qt por primera vez después de agregar un panel en Flutter, Qt lo coloca a la derecha o en una pestaña junto a otro panel web. El campo `qtPlaced` indica que Qt ya lo incorporó a la distribución. Si después lo cerrás, podés volver a abrirlo desde **Paneles**. Los paneles antiguos creados por Flutter con identificadores terminados en `dock` se incorporan una vez al actualizar.

Al escribir en un panel de Flutter, el navegador se desplaza temporalmente por encima del teclado. Al cerrar el teclado recupera su posición. Si necesitás más espacio, usá el botón de pantalla completa del panel.

## Qué permanece cargado

- Los paneles cargan la página la primera vez que están visibles. Se deniega la reproducción automática en los paneles de control para evitar que el teléfono decodifique una segunda copia de la emisión. Tocá el botón de reproducción si querés ver el video. Al ocultar un panel, el estudio desactiva la sesión y solicita a Firefox que suspenda el contenido multimedia. Esta política se aplica solo a los paneles, independientemente de las fuentes del programa.
- Los paneles de YouTube, Facebook, TikTok y Streamlabs conservan la página después de abrirlos, aunque se oculten. Android todavía puede recuperar procesos por presión de memoria.
- Los demás paneles se crean al mostrarlos. Tras dos minutos ocultos se libera la página si no hay salidas activas. Reabrirlos vuelve a cargar la URL configurada y puede perder cambios sin enviar.
- La fuente Navegador aplaza la primera carga si se crea oculta con la opción de pausa. Al ocultar una fuente ya cargada se detiene la captura y se respeta la opción de pausa.
- El chat nativo cierra conexiones ocultas tras 30 segundos, salvo interacción o chat flotante. Cuando vuelve a conectarse puede perder mensajes del intervalo. Los gráficos ocultos liberan sus búferes.
- Al quedar el estudio sin actividades visibles durante 30 segundos se comprueba si hay emisión, grabación u otra salida de vídeo, captura de pantalla, UVC o controles flotantes expandidos. Si todo está inactivo el servicio suspende la cámara y el micrófono, libera el bloqueo de CPU y pausa chats y gráficos. Conserva la configuración y la notificación para poder reanudar la captura. Las salidas sin aviso de inicio se detectan mediante una comprobación periódica que puede tardar hasta tres segundos.
- Los hilos auxiliares arrancan a demanda. Los hilos de captura se retiran después de eliminar la última fuente que los utiliza. El proceso de cambio de interfaz termina cuando ya no quedan actividades de cambio.

## Compatibilidad

La extensión integrada en `android/app/src/main/assets/obs-gecko` usa mensajes asociados a la sesión de cada fuente. Los paneles no reciben la API de OBS. Se conserva el perfil de Firefox. No se copian credenciales ni cookies desde Android WebView, por lo que algunas fuentes pueden requerir iniciar sesión de nuevo.

HTML Source reconstruye alfa comparando el documento sobre fondos negro y blanco. En una fuente Navegador transparente, Firefox dibuja dos copias de los píxeles con un filtro SVG. El documento, sus scripts y su audio se ejecutan una sola vez. La captura interna necesita el doble de altura. Las páginas que dependen de la altura de la ventana o aplican sus propios filtros al cuerpo pueden cambiar de aspecto. Durante la interacción directa se vuelve temporalmente al color reservado `#0102fd` para mantener el área táctil. En ese modo los bordes semitransparentes pueden verse distintos.

Para enviar el sonido de una fuente al mezclador, activar **Capturar audio de esta página (Web Audio)**. El motor permite solicitar reproducción automática y la sesión de la fuente autoriza audio audible al habilitar su captura. El puente utiliza la frecuencia real del contexto de audio. Las restricciones de origen y las políticas de scripts de cada sitio siguen vigentes.

## Prueba local del 15 de diciembre de 2026

Se verificó la compilación aislada `0.6.0+web-20261215-c` en el Samsung SM-S931B. La prueba de 18 segundos mantuvo 30 FPS y generó una grabación MP4 y dos recepciones RTMP locales. Android decodificó los tres archivos sin errores. A los cuatro segundos, una segunda decodificación con FFmpeg dio RGB (254, 0, 0), (187, 0, 186) y (0, 0, 254) en los tres archivos. El tono de referencia de 440 Hz se midió entre 439 y 440 Hz por cruces de cero durante un segundo. Evidencia en `out/performance-checks/smoke-20261215-083038/decoded-check.json`. El ensayo usa contenido sintético local y no prueba emisiones a proveedores externos.

## Pruebas

Las pruebas de multichat y de fuentes visuales usan el paquete aislado `org.obsandroid.port.egmtest` y servidores locales. Los informes se generan en `out/multichat/multichat-test.json` y `out/visual-source-plugins/device-report.json`. No acreditan la entrega de vídeo a redes públicas, el estado de inicio de sesión de cada proveedor ni el consumo sostenido de batería.

## Verificación del 14 de diciembre de 2026

Se instaló la compilación ARM64 de depuración `0.6.0+firefox-20261214-2` sobre el paquete principal mediante actualización. Se conservó el conjunto de bibliotecas nativas, incluida NDI. Los recuentos de entradas de las carpetas de escenas y perfiles permanecieron en 7 y 2 respectivamente. No se verificó cada archivo individualmente.

Durante una primera prueba, relanzar OBS desde el icono provocó el cierre de Qt. Se quitó CLEAR_TASK del lanzador normal para reutilizar el editor singleTask. En la repetición el proceso 26219 conservó los paneles de Facebook y YouTube, se suspendieron ambas entradas tras 30 segundos, Android indicó arranque en caliente y se reanudaron cámara, micrófono y extractor del chat. El informe está en `out/firefox-resume.txt`. No se detectaron servicios Chromium en el paquete. Quedan sin comprobar una emisión pública, una grabación continua durante el reposo, el cambio entre interfaces, las videollamadas web y los modelos VTuber.

APK en `out/artifacts/OBS-Android-Firefox-20261214.apk`. SHA-256 `159F8861922524E530C2B591D1BCF4FF8498B1080C4845C3723B9AA0538AE5F8`.
