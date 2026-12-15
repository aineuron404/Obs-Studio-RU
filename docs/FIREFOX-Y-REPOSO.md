# Firefox y reposo en OBS Android

Los paneles Qt, Navegador, HTML Source, el chat web y flotante y el visor de avatares usan GeckoView. Cada página mantiene una sesión y todas comparten un motor Firefox por proceso. Android puede mostrar varios procesos de contenido, GPU, multimedia, utilidades e informes de fallos. El número de procesos de contenido no equivale al número de paneles.

## Qué permanece cargado

- Los paneles de YouTube, Facebook, TikTok y Streamlabs conservan la página aunque se oculte. Al pasar a segundo plano Firefox recibe el cambio de visibilidad. Android todavía puede recuperar procesos por presión de memoria.
- Los demás paneles se crean al mostrarlos. Tras dos minutos ocultos se libera la página si no hay salidas activas. Reabrirlos vuelve a cargar la URL configurada y puede perder cambios sin enviar.
- La fuente Navegador aplaza la primera carga si se crea oculta con la opción de pausa. Al ocultar una fuente ya cargada se detiene la captura y se respeta la opción de pausa.
- El chat nativo cierra conexiones ocultas tras 30 segundos, salvo interacción o chat flotante. Cuando vuelve a conectarse puede perder mensajes del intervalo. Los gráficos ocultos liberan sus búferes.
- Al quedar el estudio sin actividades visibles durante 30 segundos se comprueba si hay emisión, grabación u otra salida de vídeo, captura de pantalla, UVC o controles flotantes expandidos. Si todo está inactivo el servicio suspende la cámara y el micrófono, libera el bloqueo de CPU y pausa chats y gráficos. Conserva la configuración y la notificación para poder reanudar la captura. Las salidas sin aviso de inicio se detectan mediante una comprobación periódica que puede tardar hasta tres segundos.
- Los hilos auxiliares arrancan a demanda. Los hilos de captura se retiran después de eliminar la última fuente que los utiliza. El proceso de cambio de interfaz termina cuando ya no quedan actividades de cambio.

## Compatibilidad

La extensión integrada en `android/app/src/main/assets/obs-gecko` usa mensajes asociados a la sesión de cada fuente. Los paneles no reciben la API de OBS. Se conserva el perfil de Firefox. No se copian credenciales ni cookies desde Android WebView, por lo que algunas fuentes pueden requerir iniciar sesión de nuevo.

HTML Source reconstruye alfa comparando el documento sobre fondos negro y blanco. Las páginas interactivas se ejecutan una sola vez y, con transparencia activada, reservan el color exacto `#0102fd` para el fondo. Ese color puede desaparecer de la imagen y puede haber bordes en elementos semitransparentes. Las políticas de cada sitio pueden limitar los scripts de audio y la API de la página.

## Pruebas

Las pruebas de multichat y de fuentes visuales usan el paquete aislado `org.obsandroid.port.egmtest` y servidores locales. Los informes se generan en `out/multichat/multichat-test.json` y `out/visual-source-plugins/device-report.json`. No acreditan la entrega de vídeo a redes públicas, el estado de inicio de sesión de cada proveedor ni el consumo sostenido de batería.

## Verificación del 14 de diciembre de 2026

Se instaló la compilación ARM64 de depuración `0.6.0+firefox-20261214-2` sobre el paquete principal mediante actualización. Se conservó el conjunto de bibliotecas nativas, incluida NDI. Los recuentos de entradas de las carpetas de escenas y perfiles permanecieron en 7 y 2 respectivamente. No se verificó cada archivo individualmente.

Durante una primera prueba, relanzar OBS desde el icono provocó el cierre de Qt. Se quitó CLEAR_TASK del lanzador normal para reutilizar el editor singleTask. En la repetición el proceso 26219 conservó los paneles de Facebook y YouTube, se suspendieron ambas entradas tras 30 segundos, Android indicó arranque en caliente y se reanudaron cámara, micrófono y extractor del chat. El informe está en `out/firefox-resume.txt`. No se detectaron servicios Chromium en el paquete. Quedan sin comprobar una emisión pública, una grabación continua durante el reposo, el cambio entre interfaces, las videollamadas web y los modelos VTuber.

APK en `out/artifacts/OBS-Android-Firefox-20261214.apk`. SHA-256 `159F8861922524E530C2B591D1BCF4FF8498B1080C4845C3723B9AA0538AE5F8`.
