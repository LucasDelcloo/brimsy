[← Brimsy](../../README.es.md) · [English](../privacy.md)

# Privacidad

Sin cuenta y sin telemetría. Sus ajustes y datos se quedan en `%APPDATA%\Brimsy`.

## Qué sale a Internet

- **Las letras** vienen de [LRCLIB](https://lrclib.net). Recibe el título, el artista, el álbum y la duración, y solo cuando abre las letras.
- **Versiones nuevas.** *Avisarme de versiones nuevas* pregunta a GitHub por el número de la última versión al arrancar y cada seis horas, y no envía nada suyo. Puede apagarlo, y como complemento de Rusty Files no pregunta nunca. No se descarga nada hasta que pulse **Actualizar**; entonces Brimsy baja el instalador de GitHub, lo comprueba con `SHA256SUMS.txt`, lo instala y se reinicia.
- **Sus calendarios**, solo si añade uno. Vea [más abajo](#sus-calendarios).

## Qué mira en su PC, y por qué

### Portapapeles

Los textos se quedan en memoria; las imágenes esperan en `%LOCALAPPDATA%\Brimsy\clips`. Unos y otras desaparecen al cerrar Brimsy, salvo que encienda *Guardar el historial del portapapeles*.

### Teclado

Nunca guarda lo que escribe. Para enseñar Bloq Mayús, Bloq Num y el idioma del teclado, y para las teclas que apartan el notch, abren su Inicio o paran la visita (Mayús, la de Windows, Escape), mira cada tecla y la deja pasar. Con todo eso apagado, no mira el teclado.

### Los archivos que arrastra

Para enseñarle dónde soltar un archivo, Brimsy se entera de que empieza un arrastre en un gestor de archivos, no de qué arrastra. Solo sabe qué archivos son cuando los lleva hasta el notch. *Enseñar dónde soltar* lo apaga.

### Micrófono y cámara

El punto solo sabe qué programa los usa, por la lista del propio Windows. Brimsy nunca escucha ni mira. Pulsar el punto, o su tecla, silencia el micrófono en Windows.

### Sus calendarios

Solo si añade uno: cada media hora Brimsy pide el calendario a la dirección que pegó, por una conexión segura. La dirección y la copia se guardan cifradas para su cuenta de Windows, y al quitar el calendario se borran las dos.

### Paneles de la barra de tareas

Enseñan sus redes, las notificaciones de Windows y los eventos de los calendarios que Rusty Files guarda en este PC y de los que usted añada. Se leen mientras un panel está abierto y no se envían a ningún sitio. Con la fila encendida, o con los avisos de los programas en el notch, Brimsy también lleva la cuenta de las notificaciones de Windows con el notch cerrado. Al pulsar una, lee en la lista del propio Windows qué hay que abrir, y no guarda nada de ello. La contraseña de una Wi-Fi que escriba va a Windows y a nadie más.

### Ayudantes de IA

Conectar uno añade hooks a sus propios ajustes, y apagarlo los quita. De lo que entrega un hook solo se usan la clase de paso y el nombre de la carpeta. Brimsy apunta también en qué ventana trabaja el ayudante, para llevarle allí con un clic. Nada se envía a ningún sitio.

Con *Avisar si está casi lleno* encendido, Brimsy lee también las cuentas de tokens del final de una conversación cada vez que Claude Code o Codex acaba una respuesta, y solo recuerda que ya ha avisado.

La página Agentes está apagada hasta que la encienda. Mientras está abierta, Brimsy lee las cuentas de tokens, el modelo, la hora y el nombre de la carpeta en las conversaciones que Claude Code y Codex guardan en su PC; lo que se escribió no se usa, y nada se envía.

Si varias sesiones comparten carpeta, Brimsy mira también cómo se llaman ahí, para distinguirlas en la página y en los avisos (*Nombres de las sesiones*); esos nombres no los guarda nunca.

*Leer sus límites* es otro interruptor, también apagado: con la página abierta, Brimsy lanza cada cinco minutos la orden `/usage` del propio Claude Code. Es él quien pregunta a Anthropic, con su propia sesión, y Brimsy solo lee los porcentajes y cuándo vuelven a cero.

### Permisos de administrador

Nunca hacen falta, salvo para cambiar el límite de carga del 80 % de algunos portátiles Acer. Windows se lo pregunta cada vez.

### Arrancar con Windows

Lo pregunta una vez, en el notch. No se pone nada hasta que diga que sí.
