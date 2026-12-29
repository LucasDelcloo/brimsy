[← Brimsy](../../README.es.md) · [English](../questions.md)

# Preguntas

## Instalarlo

### ¿Por qué avisa Windows?

Porque Brimsy no está firmado. Si confía en la descarga, elija **Más información** y luego **Ejecutar de todas formas**.

### ¿Cómo compruebo la descarga?

Cada versión trae un `SHA256SUMS.txt`. Compárelo con:

```powershell
Get-FileHash .\brimsy-* -Algorithm SHA256
```

### ¿Puedo usarlo sin el instalador?

Sí. Descomprima el `.zip` donde lo vaya a dejar y abra `brimsy.exe`.

### ¿Cómo lo actualizo?

Pulse **Actualizar** en Configuración → Acerca de, cuando haya una versión nueva. Lo que cambia está allí, en *Novedades*, y completo en el [registro de cambios](../../CHANGELOG.md) (en inglés).

### Vengo de Notchi. ¿Pierdo algo?

No. La primera vez, Brimsy copia sus ajustes, tareas y portapapeles guardado; Notchi conserva los suyos. Cierre Notchi antes, porque los dos se ponen en el mismo sitio, y vuelva a conectar sus ayudantes de IA.

### ¿Cómo lo quito?

Desinstálelo en la configuración de Windows. Si lo sacó de un zip, lance `brimsy.exe --uninstall` y borre su carpeta. Las dos formas quitan también el arranque con Windows y los hooks de los ayudantes de IA. Borre también `%APPDATA%\Brimsy` si no quiere sus ajustes.

## Usarlo

### ¿Dónde están los ajustes?

Pulse el engranaje del notch abierto, o haga clic derecho en su icono de la bandeja. Puede repetir la visita desde Configuración → Acerca de.

### ¿Funciona con mi reproductor de música?

Si sale en los controles multimedia de Windows (los que hay sobre el volumen en la Configuración rápida), sí.

### Tapa algo que tengo que pulsar.

Mantenga **Mayús** cerca para apartarlo, pulse encima el botón atrás del ratón para que siga apartado, déjelo en una raya con un clic derecho, hágalo más pequeño o llévelo a otra pantalla. Solo el notch coge el ratón.

### ¿Qué estilo es el más ligero?

Clásico, Ahumado y Claro. El Esmerilado y el Líquido copian lo que hay detrás del notch y mantienen despierta la tarjeta gráfica: cuente con más memoria y algo de CPU. Una mascota que trabaja también gasta un poco; puede quitarla.

¿Otra cosa? [Abra una issue](https://github.com/LucasDelcloo/brimsy/issues).
