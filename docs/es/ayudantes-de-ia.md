[← Brimsy](../../README.es.md) · [English](../ai-helpers.md)

# Ayudantes de IA

Conecte una herramienta de programación y una mascota enseña qué hace: pensar, leer, escribir, ejecutar pruebas o buscar. Si varias trabajan a la vez se ponen en fila, cada una con su color.

## Conectar uno

Enciéndalo en Configuración → Ayudantes de IA. Brimsy añade hooks a los ajustes de la herramienta, y al apagarlo los quita.

| Herramienta | Conviene saber |
| :-- | :-- |
| Claude Code | Enseña también su contexto, sus límites y sus tokens |
| Codex | Enseña también su contexto, sus límites y sus tokens. Pide aprobar los hooks una vez, con `/hooks` |
| Hermes Agent | Pide aprobarlos la próxima vez que lo abra en un terminal |
| Cursor, JetBrains Junie | No dicen cuándo le necesitan |
| GitHub Copilot, Antigravity, Qwen Code, Factory Droid | No hay que hacer nada más |

## De qué se le avisa

- Cuando uno **acaba**, **le necesita** o **se para por un error**, con el nombre de su carpeta.
- Cuando uno está **casi lleno**: una conversación por encima del 85 %, o un límite de su plan por encima del 90 %. En Claude Code y Codex; para los límites de Claude Code, encienda *Leer sus límites*.

Un clic en una mascota que trabaja lleva a su ventana. En las apps de Claude y de Codex va directo a su propia conversación.

## La página Agentes

Enciéndala con el interruptor de Agentes en Configuración → Páginas. Enseña cada ayudante con su mascota, lo que hace y lo llena que está su conversación. Pulse uno para ver su contexto, los límites de su plan y los tokens de hoy.

Las cifras son de Claude Code y Codex; de los demás se ve lo que hacen. Los límites de Claude Code cuentan toda su cuenta, también la app de escritorio. Leerlos tiene su propio interruptor, *Leer sus límites*, y no gasta tokens.

Qué lee Brimsy para esto, y qué deja en paz, está en [Privacidad](privacidad.md#ayudantes-de-ia).

## Sus propios scripts

Apúntelos en **Sus herramientas**, en Configuración → Ayudantes de IA, copie la orden y láncela al acabar:

```
brimsy.exe --helper mi-tarea --event done
```

| Opción | Para qué |
| :-- | :-- |
| `--event` | `working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed` o `stopped` |
| `--session`, `--folder` | Distinguir varios trabajos |
| `--progress 45` | Por dónde va, con `working` |
| `--detail "Copiando fotos"` | En qué está, con `working`, o qué ha salido al final |
