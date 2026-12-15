# Multichat en la fuente Chat en Vivo

La fuente `android_chat_source` mantiene sus propiedades y su URL individual.
Al activar **Multichat · combinar varios canales**, aparecen un contador de
1–6 canales y grupos independientes con URL y casilla de activación. El primer
canal hereda la URL individual guardada cuando aún no tiene una configuración
propia. Desactivar Multichat vuelve al funcionamiento anterior.

Se conservan los diez diseños, los controles de fondo, tipografía y tamaño.
Los iconos de YouTube, Twitch y Kick, y los nombres de canal, pueden ocultarse.
Las propiedades son OBS nativas y se exponen en Qt, Compose y Flutter.

**Resolución del chat (motor nativo)** ofrece Normal (1×), Alta (2×, por
defecto) y Ultra (3×). El tamaño, el encuadre y los saltos de línea de la fuente
se conservan: solo aumenta la densidad del bitmap que recibe OBS. Un chat de
460 × 720 se dibuja a 920 × 1440 en Alta. El renderizado se limita a 4096
píxeles por lado y 8 294 400 píxeles en total.

Los emotes oficiales de Kick y Twitch se convierten en imágenes en línea.
Los GIF mantienen la animación y la transparencia; Twitch solicita imágenes
3×. Sus posiciones se interpretan por puntos de código Unicode, para que un
emoji anterior no desplace el emote. Las descargas comparten una caché de
20 MiB, notifican a cada chat que espera la imagen y aplican una pausa tras
un fallo. Los emotes visibles animados producen cuadros a unos 30 fps; el
chat estático se actualiza cuando cambia. Los emotes de extensiones como
7TV, BTTV y FFZ requieren una integración adicional.

Cada canal conserva su transporte, generación de conexión y extractor. Las
sesiones existentes se reutilizan al cambiar el diseño o la configuración de
otro canal. Las URLs repetidas se deduplican; las variantes reconocidas de un
mismo canal usan una clave común. Los IDs de mensajes incluyen esa clave para
evitar colisiones entre plataformas. Los mensajes llegan a una cola de
renderizado compartida, limitada a 36 entradas y 400 IDs de deduplicación.
Los eventos pendientes de sesiones cerradas se descartan. Al desactivar un
canal se retiran sus mensajes de la mezcla.

Twitch usa su transporte IRC/WebSocket TLS. Kick negocia su servicio Centrifugo
actual, solicita un token de invitado efímero y confirma la suscripción antes
de indicar que está conectado; no guarda ese token. Carga hasta doce mensajes
recientes y deduplica los siguientes eventos en vivo. Si no puede resolver el
canal, utiliza el extractor web. YouTube utiliza el extractor web con las sesiones
de navegador de la app. Las reconexiones y errores de cada canal son
independientes; los fallos web temporales tienen espera progresiva. El botón
**Interactuar** muestra los canales y permite abrir el que necesita acceso o
verificación. Una página cargada no se considera prueba de recepción: los
contadores de diagnóstico solo aumentan con mensajes reales aceptados.

La implementación no envía mensajes a las plataformas. Las funciones y el
acceso dependen de la conexión y de lo que permita la plataforma; el fallback
web puede necesitar una sesión iniciada o verificación manual.

## Verificación

`scripts/build-apk.ps1 -RegressionApp -WithNdi` genera el paquete aislado.
Copiar su APK a `out/multichat/multichat-test.apk` y ejecutar:

```powershell
& .\scripts\test-multichat-device.ps1 -Serial '<serial>'
```

La prueba crea una fuente Chat real y sirve dos chats DOM locales, incluyendo
IDs de mensaje iguales. Comprueba mezcla, deduplicación de URLs, desactivación
independiente, conservación de conexiones al cambiar el diseño, recuperación
de HTTP 503, los iconos de las tres plataformas en los diez diseños con fondo
transparente, y compatibilidad con el modo individual.

El mismo runner admite `-Live -YoutubeUrl <url> -KickUrl <url>` para leer chats
reales con la sesión de la app instalada. El componente de prueba existe
únicamente en compilaciones debug y requiere el permiso de sistema DUMP para
ser invocado por ADB; está ausente en las compilaciones de distribución.
El runner no cambia permisos ni el estado de componentes. La opción `-SourceName`
configura una fuente Chat existente con ambos canales y guarda el proyecto;
rechaza hacerlo durante una salida activa. Las pruebas aisladas no modifican
los datos de producción. Los reportes quedan en `out/multichat/`.

La regresión comprueba además posiciones Unicode de Twitch, tokens de Kick,
GIF con cuadros diferentes y alfa, emotes en diez diseños a 1×/2×/3×, límites
de asignación y recepción nativa a doble resolución. Una página que envía
un único mensaje con imágenes verifica el redibujado tras su descarga sin
esperar otro mensaje. `-VerifyEmotes` añade comprobaciones con las imágenes
reales de los CDN de Kick y Twitch; en modo `-Live` espera un emote dibujado.

Validación del 11 de diciembre de 2026 en Samsung SM-S931B: las siete
comprobaciones aisladas pasaron. El APK final se instaló por ADB y la fuente
existente `Chat en Vivo (Diseños)` quedó guardada con el YouTube de la app y
Kick `dfdf99`. La prueba real registró un mensaje de YouTube y doce de Kick en
la misma fuente, con 46 cuadros aceptados por el motor nativo. Los doce de
Kick incluyen el historial reciente recuperado tras confirmar la suscripción;
esta prueba no mide por separado una publicación nueva por WebSocket.
El informe está en `out/multichat/multichat-live.json`. Al terminar se restauró
la interfaz Qt normal.

La validación ampliada del mismo día pasó las 17 comprobaciones, incluyendo
descarga y decodificación de emotes reales de ambos CDN. En la fuente del
usuario, con tamaño lógico 762 × 720, el modo Alta entregó bitmaps de
1524 × 1440 y dibujó dos emotes animados de Kick. También se recibieron
mensajes del YouTube guardado; no se probó recepción en vivo de un canal de
Twitch del usuario. Su parser Unicode y la imagen oficial de Kappa sí se
comprobaron en el teléfono.
