# Autorización de pantalla por sesión

En las propiedades de Pantalla (Android), pulsa **Autorizar captura de pantalla**. Qt, Compose y Flutter lanzan el selector de MediaProjection desde su propio editor sin abrir una actividad vertical de OBS. Android decide las opciones disponibles. La app no elige por el usuario y no guarda ni reutiliza la respuesta de autorización.

**Mantener autorización de captura durante la sesión** está activado de forma predeterminada. Al cambiar de escena se reutiliza la misma proyección. Cuando OBS deja de marcar las fuentes de pantalla como visibles, se desacopla la superficie de vídeo después de 350 ms, conservando la proyección y el indicador de Android. El audio interno solicitado por una fuente independiente puede continuar. Con varias fuentes habilitadas, basta con que una pida conservar la sesión. Si se quita la última fuente y tampoco hay una petición de audio interno, se termina la proyección.

Para terminar la captura usa **Detener pantalla** en la notificación de OBS o el indicador de Android. El permiso vuelve a ser necesario al finalizar la sesión, incluido el bloqueo del teléfono en Android reciente. Consulta la [documentación de MediaProjection](https://developer.android.com/media/grow/media-projection).

## Prueba en el teléfono

La compilación instalada fue 0.6.0+screen-session-20261214-2. El registro de Android confirmó la apertura de MediaProjectionPermissionActivity de System UI al pulsar Autorizar desde las propiedades de Qt. Se recibió vídeo de 1280 × 590 y se inició la captura de audio interno. La misma sesión se mantuvo al ocultar y mostrar la fuente y al pasar de Juego a Bienvenido y volver. Se restauró la vista vertical.

La colección comparte la fuente entre Juego y una escena vertical. No se observó el mensaje de desacople de la superficie en esta prueba. La continuidad del permiso se verificó, pero el ahorro de procesamiento al ocultar todas las referencias queda pendiente. No se comprobó visualmente la lista de opciones del sistema ni se repitió el flujo en Compose y Flutter.
