<p align="center"><img src="app/res/brimsy.svg" width="96" alt=""></p>

<h1 align="center">Brimsy</h1>

<p align="center"><b>Un notch vivo para Windows.</b><br>
Música, tiempos, tareas, archivos y baterías en lo alto de la pantalla. Cerrado es un reloj pequeño.</p>

<p align="center"><a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><b>Descargar</b></a> (x64 y ARM64) · <a href="README.md">English</a> · <b>Español</b></p>

<p align="center"><img src=".github/readme/notchi-es.webp" width="780" alt="El notch se abre desde el reloj, pasa por la música, el Pomodoro, el agua, el estante y las tareas, se cierra y avisa de que se conectaron los auriculares"></p>

<p align="center">
<a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><img src="https://img.shields.io/github/v/release/LucasDelcloo/brimsy?label=versi%C3%B3n&color=ff8a3d" alt="versi%C3%B3n"></a>
<a href="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml"><img src="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-7b5cff" alt="Windows 10 y 11">
<img src="https://img.shields.io/badge/x64%20%7C%20arm64-2fbeb4" alt="x64, arm64">
<a href="LICENSE"><img src="https://img.shields.io/badge/licencia-MIT-lightgrey" alt="MIT"></a>
</p>

- **Ligero.** Un solo programa de menos de 4 MB, escrito en Rust y sin motor web dentro. Cerrado y sin que pase nada gasta menos del 1 % de un núcleo del procesador y unos 50 MB de memoria. Una mascota ocupada gasta más, alrededor del 5 % de un núcleo en nuestro portátil.
- **Privado.** Nada sale de su PC salvo la búsqueda de letras, cuando las abre, la de versiones nuevas si la enciende y la descarga cuando pulsa Actualizar.
- **No estorba.** Nunca coge el teclado por su cuenta, y se esconde con juegos, vídeos y presentaciones a pantalla completa.

## Instalar

Descargue `brimsy-<versión>-x64-setup.exe` de la [última versión](https://github.com/LucasDelcloo/brimsy/releases/latest), o `arm64` para Windows en ARM, y ábralo. Se instala solo para usted y no pide permisos de administrador. ¿Aún no hay ninguna? [Compílelo](CONTRIBUTING.md#build).

¿Sin instalador? Descomprima el `.zip` donde lo vaya a dejar y abra `brimsy.exe`.

No está firmado, así que Windows puede avisar antes de abrirlo. Cada versión trae un `SHA256SUMS.txt` para comprobar la descarga. Pregunta una vez, en el notch, si arranca con Windows; no se pone nada hasta que diga que sí. Para actualizar, pulse **Actualizar** en Configuración → Acerca de cuando haya una versión nueva, o instálela o descomprímala encima.

Para abrir Configuración, pulse el engranaje del notch abierto o haga clic derecho en su icono de la bandeja. **Ctrl+F** busca en ella.

**¿Viene de Notchi?** La primera vez copia sus ajustes, tareas y portapapeles guardado; Notchi conserva los suyos. Cierre Notchi antes, porque los dos se ponen en el mismo sitio, y vuelva a conectar sus ayudantes de IA.

## Qué hace

Lleve el puntero encima y se abre; con la rueda, o dos dedos a los lados, cambia de página.

<table>
<tr>
<td width="50%"><img src=".github/readme/music-es.webp" alt="Página Música: carátula, título, barra de progreso y botones"><br><b>Música y vídeo</b><br>Carátula, barra de progreso que se puede pulsar, controles y volumen, con cualquier reproductor de los controles multimedia de Windows.</td>
<td width="50%"><img src=".github/readme/lyrics-es.webp" alt="La letra junto al reproductor, con la línea actual resaltada"><br><b>Letras</b><br>Al ritmo de la canción. Un clic en una línea salta allí.</td>
</tr>
<tr>
<td><img src=".github/readme/shelf-es.webp" alt="Página Estante con una imagen, dos documentos y una carpeta"><br><b>Estante</b><br>Suelte archivos en el notch y sáquelos arrastrando a donde quiera. Quitar uno nunca borra el archivo.</td>
<td><img src=".github/readme/clipboard-es.webp" alt="Página Portapapeles con los últimos textos copiados, uno de ellos fijado"><br><b>Portapapeles</b><br>Los últimos textos copiados, y puede fijarlos. Lo que un gestor de contraseñas marca como privado nunca se guarda.</td>
</tr>
<tr>
<td><img src=".github/readme/pomodoro-es.webp" alt="Página Pomodoro: anillo, cuenta atrás, Descanso y Concentración"><br><b>Pomodoro y agua</b><br>Concentración y descansos con las duraciones que quiera, y un objetivo diario de agua con recordatorios si los quiere.</td>
<td><img src=".github/readme/devices-es.webp" alt="Página Dispositivos con la batería de un mando, un ratón, unos auriculares y un teclado"><br><b>Dispositivos</b><br>Las baterías de auriculares y ratones Bluetooth, mandos de Xbox y algunos ratones y teclados inalámbricos. Apagada hasta que la encienda.</td>
</tr>
</table>

**Tareas, con planificador.** Escriba una y pulse Enter. El planificador enseña el mes: arrastre tareas entre días y póngales hora, nota, lista de color o repetición.

<p align="center"><img src=".github/readme/planner-es.webp" width="780" alt="El planificador: el calendario de diciembre a la izquierda; a la derecha, las tareas del día y las que no tienen fecha"></p>

**Avisa y se va.** Auriculares, cargador, batería baja, una tarea a su hora, el agua, Internet perdido y recuperado, y el volumen, el brillo, Bloq Mayús y el idioma del teclado. Apague los que no quiera.

<p align="center"><img src=".github/readme/notices-es.webp" width="830" alt="Seis avisos: auriculares conectados, cargando, batería baja del ratón, una tarea a su hora, hora de beber agua y el volumen"></p>

**Su barra de tareas, si quiere.** Un experimento, apagado hasta que lo encienda en Configuración → Barra de tareas: la fila de arriba del notch abierto lleva Inicio, la búsqueda, los iconos del sistema, un reloj y las notificaciones. Inicio, red, sonido, batería y brillo, calendario, notificaciones y los iconos ocultos se abren en el propio notch, con botones rápidos para el modo oscuro, la luz nocturna, el modo avión y más. Deslice dos dedos para pasar de uno a otro. La misma fila puede ser una barra a lo ancho de la pantalla, siempre a la vista o como una raya fina que baja.

**En lugar de los de Windows.** El notch puede enseñar los avisos de sus programas y quitar la barra de volumen y brillo de Windows, para no verlo todo dos veces. Ambas cosas están apagadas hasta que las encienda en Configuración → Avisos y HUD.

### Ayudantes de IA

Con **Claude Code**, **Codex**, **Cursor**, **GitHub Copilot**, **Antigravity**, **Qwen Code**, **JetBrains Junie** o **Factory Droid** conectados (Configuración → Ayudantes de IA), una mascota enseña qué hace cada uno, una al lado de otra, y se le avisa cuando acaban o le necesitan (Cursor y Junie no dicen cuándo le necesitan). Codex pide aprobar los hooks una vez, con `/hooks`.

Sus propios scripts también pueden avisar: apúntelos en **Sus herramientas**, copie la orden y láncela al acabar.

```
brimsy.exe --helper mi-tarea --event done
```

Los eventos son `working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed` y `stopped`. Con `--session` y `--folder` se distinguen varios trabajos.

**Bolitas**, **Michi** la gata, **Pixel** el robot y **Buh** el fantasma, en ocho colores y con el nombre que les ponga, ocupan el sitio del reloj mientras no está. Cada ayudante de IA puede tener la suya.

<p align="center"><img src=".github/readme/closed-es.webp" width="830" alt="El notch cerrado con la hora, con Bolitas despierta y con Bolitas dormida"></p>

## A su gusto

Cinco estilos, del negro liso al cristal líquido, y uno que sigue a Rusty Files: también sus colores, su letra y el tamaño del texto, al momento. Como complemento de Rusty Files empieza con ese y, con HyperGlass, su ventana de Configuración es del mismo cristal. Elija la pantalla, el tamaño (del 80 % al 160 %), las páginas y su orden, o deje el notch cerrado en una raya. Todo se aplica al momento; los ajustes se pueden buscar y cada sección se puede restablecer.

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset=".github/readme/settings-dark-es.webp">
<img src=".github/readme/settings-light-es.webp" width="700" alt="Configuración, Apariencia: los cinco estilos y los ajustes del cristal líquido">
</picture>
</p>

## Su privacidad

- De serie, la única conexión que hace Brimsy es a [LRCLIB](https://lrclib.net), para pedir la letra de una canción (título, artista, álbum y duración), y solo cuando abre las letras.
- **Avisarme de versiones nuevas** está apagado hasta que lo encienda. Entonces pregunta a GitHub una vez al día por el número de la última versión. No envía nada suyo, y no se descarga nada hasta que pulse **Actualizar**. Entonces Brimsy baja el instalador de GitHub, lo comprueba con `SHA256SUMS.txt`, lo instala y se reinicia.
- La interfaz está en español, inglés, neerlandés, alemán y francés, y sigue a Windows hasta que elija una.
- Funciona sin permisos de administrador. Solo cambiar el límite de carga del 80 % de algunos portátiles Acer los necesita, y Windows se lo pregunta cada vez.
- Los paneles de la fila de la barra de tareas enseñan sus redes, las notificaciones de Windows y los eventos de los calendarios que Rusty Files guarda en este PC. Se leen mientras un panel está abierto y no se envían a ningún sitio. Con la fila encendida, o con los avisos de los programas en el notch, Brimsy también lleva la cuenta de las notificaciones de Windows con el notch cerrado. La contraseña de una Wi-Fi que escriba va a Windows y a nadie más.
- El punto del micrófono y la cámara solo sabe qué programa los usa, por la lista del propio Windows. Brimsy nunca escucha ni mira.
- Nunca guarda lo que escribe. Para enseñar Bloq Mayús y el idioma del teclado mira cada tecla y la deja pasar; con esos dos avisos apagados, no mira el teclado.
- Conectar un ayudante de IA añade hooks a sus propios ajustes, y apagarlo los quita. De lo que entrega un hook solo se usan la clase de paso y el nombre de la carpeta, y nada se guarda ni se envía a ningún sitio.
- Sus ajustes y datos se quedan en `%APPDATA%\Brimsy`.

## Preguntas

<details>
<summary><b>¿Funciona con mi reproductor de música?</b></summary>

Si sale en los controles multimedia de Windows (los que hay sobre el volumen en la Configuración rápida), sí.
</details>

<details>
<summary><b>¿Gastan más los estilos de cristal?</b></summary>

Sí. El Esmerilado y el Líquido copian lo que hay detrás del notch y mantienen despierta la tarjeta gráfica: cuente con más memoria y algo de CPU. Los ligeros son Clásico, Ahumado y Claro.
</details>

<details>
<summary><b>¿Puede apartarse un momento?</b></summary>

Sí. Lleve el puntero hasta él y mantenga **Mayús**, o pulse encima el botón "adelante" del ratón: se queda en una raya y los clics pasan. En Configuración → General hay otras teclas.
</details>

<details>
<summary><b>Tapa algo que tengo que pulsar.</b></summary>

Un clic derecho en el notch lo deja en una raya. También puede hacerlo más pequeño en los ajustes de pantalla o llevarlo a otra pantalla. Solo el notch coge el ratón.
</details>

<details>
<summary><b>¿Cómo lo quito?</b></summary>

Desinstálelo en la configuración de Windows. Si lo sacó de un zip, lance `brimsy.exe --uninstall` y borre su carpeta. Las dos formas quitan también el arranque con Windows y los hooks de los ayudantes de IA. Borre también `%APPDATA%\Brimsy` si no quiere sus ajustes.
</details>

¿Otra cosa, o algo no funciona? [Abra una issue](https://github.com/LucasDelcloo/brimsy/issues). ¿Un problema de seguridad? Vea [SECURITY.md](SECURITY.md). ¿Quiere ayudar? [CONTRIBUTING.md](CONTRIBUTING.md) (en inglés).

## De dónde viene

Brimsy parte de [**Notchi**](https://github.com/NiAlCa/notchi), de NiAlCa, y es un proyecto aparte: los fallos de Brimsy se cuentan aquí, no allí.

## Licencia

[MIT](LICENSE). Conserve el aviso de licencia, que nombra a **NiAlCa** y a **Notchi**. Las licencias de las bibliotecas que lleva dentro están en [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). Las imágenes las pintó la propia app con datos inventados.
