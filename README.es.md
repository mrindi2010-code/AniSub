<p align="center"><img src="ui/arte/icono.png" height="180" alt="El sombrero de AniSub dentro de su círculo de invocación"></p>

# AniSub

[English](README.md) · **Español**

**Tu anime, en tu idioma.** AniSub saca los subtítulos de tus episodios, los traduce en tu propio
PC y los deja listos para VLC. Si un video no trae subtítulos, escucha el japonés y los escribe.

- Traduce a **ocho idiomas**: español latino, español de España, inglés, portugués, francés, árabe, italiano y
  alemán.
- La app también **habla siete**: inglés, español, portugués, francés, alemán, italiano y árabe. Se cambia cuando
  quieras en el globo de arriba.
- Acierta el **género**: oye si habla una mujer o un hombre y escribe "cansada" o "cansado".
- Conoce tu anime: un **glosario** le dice quién es quién y qué palabras no se tocan.
- **Sin censura**: procura que los insultos y las amenazas lleven la fuerza del original.
- Todo ocurre en tu PC. Gratis, sin cuentas y sin enviar nada a internet.

**[Descargar para Windows](../../releases)** · Beta 0.3: se entiende todo, pero repasa la traducción antes
de compartirla.

![La pantalla de inicio de AniSub](capturas/es/inicio.png)

> **¿Primera vez con los glosarios?** Hay una guía aparte: [GLOSARIOS.md](GLOSARIOS.md).

## Contenido

1. [Lo que necesitas](#lo-que-necesitas)
2. [Instalar y desinstalar](#instalar-y-desinstalar)
3. [Empezar en cinco minutos](#empezar-en-cinco-minutos)
4. [Cambiar el idioma de la app](#cambiar-el-idioma-de-la-app)
5. [De qué idioma parte](#de-qué-idioma-parte)
6. [Las secciones, una por una](#las-secciones-una-por-una)
7. [Videos sin subtítulos](#videos-sin-subtítulos)
8. [El género, bien](#el-género-bien)
9. [Elegir modelo](#elegir-modelo)
10. [Usar tu propio modelo .gguf](#usar-tu-propio-modelo-gguf)
11. [Plantillas](#plantillas)
12. [Atajos](#atajos)
13. [Preguntas y problemas](#preguntas-y-problemas)
14. [Dónde guarda las cosas](#dónde-guarda-las-cosas)
15. [Para programadores](#para-programadores)
16. [Mejorar AniSub](#mejorar-anisub)
17. [Créditos y licencia](#créditos-y-licencia)

## Lo que necesitas

| | Mínimo | Recomendado |
|---|---|---|
| Windows | 10 de 64 bits | 11 |
| Memoria | 8 GB | 16 GB |
| Gráfica | ninguna (irá lento) | NVIDIA de 4 GB o más |
| Disco | 8 GB libres | 12 GB libres |

No tienes que instalar nada a mano: el instalador lo descarga por ti. Si luego falta algo, la app lo
dice y lo instala con un botón:

| Pieza | Para qué sirve | Descarga |
|---|---|---|
| ffmpeg | Leer los videos y dibujar la vista previa | 200 MB |
| Ollama | Hacer funcionar el modelo que traduce | 2,1 GB |
| Un modelo | Traducir | 3,3 GB el recomendado |
| Reconocedor de voz | Solo para videos sin subtítulos | 1,3 GB con NVIDIA, 600 MB sin ella |

WinRAR es opcional: sin él, los paquetes salen en `.zip` en lugar de `.rar`.

## Instalar y desinstalar

Abre **AniSub-Setup-0.3.0.exe** y elige tu idioma. No pide permisos de administrador.

- **Lo que AniSub necesita.** Eliges qué se descarga y con qué modelo traducir. Lo que ya tengas sale
  como "ya lo tienes" y no se vuelve a bajar. También puedes usar **tu propio modelo**: eliges el
  `.gguf` y, si lo tienes, su Modelfile.
- Si paras la descarga o se va internet, AniSub queda instalado igual. Lo que falte se termina en
  **Motor**.
- Si al terminar dice **Falta reiniciar el PC**, Ollama se instaló pero no pudo arrancar. Reinicia,
  abre AniSub y descarga el modelo en **Motor**.
- Las plantillas `.anisub` se abren con doble clic.

El instalador no lleva firma digital, así que Windows puede avisar de que no lo conoce. Si lo has
descargado de [esta página](../../releases), pulsa **Más información** y **Ejecutar de todas formas**.

Para quitarlo: Configuración de Windows, Aplicaciones, AniSub, **Desinstalar**. Antes de borrar nada te
pregunta:

| Opción | Viene |
|---|---|
| ffmpeg y el reconocedor de voz que descargó AniSub | Marcada |
| Tus plantillas, glosarios, ajustes y traducciones guardadas | Sin marcar |
| Ollama con **todos** sus modelos y archivos | Se queda |

**Deja Ollama si lo usas en otros proyectos.** Quitarlo borra también los modelos que no son de AniSub:
te enseña la lista y lo confirma otra vez. Tus videos y los subtítulos exportados no se tocan nunca.

## Empezar en cinco minutos

1. Abre **AniSub**. Si sale el aviso "Falta instalar…", pulsa **Instalar todo** y espera.
2. **Arrastra tus episodios** a la ventana, o una carpeta entera.
3. Pulsa **Continuar**, elige el **idioma** y pulsa **Traducir**.
4. Cuando acabe, en **Revisar**, mira lo que esté en "Por revisar".
5. En **Exportar**, pulsa **Exportar**. Los subtítulos quedan en una carpeta `Subs` junto a tus
   videos: abre el episodio con VLC y ya salen.

## Cambiar el idioma de la app

Pulsa el **globo**, arriba a la derecha, y elige. Cambia todo al momento: pantallas, avisos y errores.

La primera vez, AniSub se abre en el idioma que elegiste en el instalador. Si no elegiste ninguno, usa el de
Windows, o el inglés si no habla ese.

No tiene que ver con el idioma de los subtítulos, que se elige en la lista de al lado. Puedes tener la app en
español y traducir al francés.

## De qué idioma parte

AniSub lo elige solo, y depende del idioma que quieras:

| Al… | Parte de |
|---|---|
| **Inglés** | Los subtítulos en japonés, si los hay. Si no, escucha el japonés |
| **Cualquier otro** | Los subtítulos en inglés, si los hay. Si no, escucha el japonés |

- Si quieres inglés y el video **ya trae subtítulos en inglés**, te lo dice. Las pistas de "Signs & Songs" no
  cuentan.
- Debajo de cada tarjeta puedes elegir otra pista, o **De oído** para ignorar los subtítulos y usar el audio.
- Los subtítulos sueltos pueden estar en inglés, japonés, chino o coreano: los reconoce por el texto.

## Las secciones, una por una

### Episodios

Acepta videos `.mkv` y `.mp4`, y subtítulos sueltos `.srt`, `.vtt` y `.ass`. Si un
subtítulo suelto se llama igual que un video de su carpeta, AniSub usa ese video para las voces y
la vista previa.

- Haz **clic en una tarjeta** para incluirla o dejarla fuera.
- Si el video trae varias pistas, debajo aparece una lista para elegir. La opción **De oído**
  ignora los subtítulos y usa el audio.

### Traducir

Elige el idioma y comprueba el glosario y el modelo. Mientras trabaja ves la frase original, su
traducción y cuánto falta. Puedes detenerlo, cerrar la app y seguir otro día: el avance se guarda.

Cada idioma guarda su propia traducción. Puedes tener el mismo episodio en francés y en español y
pasar de uno a otro con el selector de arriba.

**Traducir de nuevo** rehace los episodios marcados, por ejemplo tras cambiar el glosario, y
respeta lo que corregiste a mano.

### Revisar

![Revisar: el original, la traducción y lo que conviene mirar](capturas/es/revisar.png)

La tabla muestra el tiempo, la voz (♀ o ♂), el original y la traducción. A la derecha está el
fotograma con el subtítulo puesto y el texto, que puedes corregir directamente.

Las líneas con ⚠ son las que conviene mirar:

| Aviso | Qué hacer |
|---|---|
| ¿Habla una mujer o un hombre? | Pulsa **♀ Mujer** o **♂ Hombre**: se corrige al instante |
| Sigue sin traducir | **Volver a traducir**, o escríbela tú |
| Puede faltar una frase | Compárala con el original |
| Dice más que el original | Compárala con el original |
| Cambió un nombre | Corrígelo, y añade el personaje al glosario |
| Tiene letras de otro idioma | **Volver a traducir** |

"Letras/s" indica si da tiempo a leerla. En naranja, conviene acortar la frase.

### Exportar

- **Cambiar letra, tamaño y color** enseña el resultado sobre tu propio video. Un `.srt` no puede
  guardar estilo, así que en ese caso sale en `.ass`.
- El archivo se llama como el video más el idioma, por ejemplo `Episodio 01.es.srt`. VLC lo carga
  solo, y pueden convivir varios idiomas.
- Si el original traía frases que salen a la vez y una sin duración (pasa en muchos `.mp4`), se juntan
  en el mismo subtítulo para que se vean.
- El original nunca se modifica.

### Glosario

Personajes y palabras fijas. Se explica en [GLOSARIOS.md](GLOSARIOS.md). Ojo: el de Higurashi, que viene
de fábrica, cuenta detalles de la trama.

### Plantillas

El aspecto de la app. Se explica en [Plantillas](#plantillas).

### Motor

Lo que hay instalado, el modelo que traduce y tu propio `.gguf`.

## Videos sin subtítulos

La tarjeta muestra unos auriculares y dice "Sin subtítulos: lo escucharé". No hay que hacer nada
especial: marca el episodio y pulsa Traducir. AniSub escucha el audio, escribe lo que se dice con
sus tiempos y lo traduce directamente del japonés, sin pasar por el inglés.

- Corta el audio por las pausas, así que cada intervención sale en su propia línea y a su tiempo.
- En una RTX 3050 portátil, escuchar un episodio de 24 minutos lleva **unos dos minutos**, y
  traducirlo, unos cinco más. Sin gráfica NVIDIA puede tardar más que el propio episodio.
- Lo escuchado se guarda: traducirlo luego a otro idioma no repite ese paso.
- Escribe en el glosario los nombres **en japonés**. Es lo que más mejora el resultado.
- También transcribe canciones, y puede fallar con gritos, susurros o varias voces a la vez. El
  japonés tiene además muchas palabras que suenan igual: "inyección" y "aparcar" son las dos
  *chūsha*, y a veces elige la que no es. Si hay subtítulos de los que partir, suele salir mejor desde ellos.
- El japonés muchas veces no dice de quién habla. En inglés, mira de vez en cuando que un "I" no sea un "you".

## El género, bien

Un subtítulo no dice quién habla, y de eso depende "estoy lista" o "estoy listo". AniSub lo
resuelve en tres pasos:

1. **Escucha la voz** de cada línea y mide su tono y su timbre. Si suena claramente a mujer o a
   hombre, se lo dice al modelo.
2. **Corrige la concordancia** en español, portugués, francés e italiano, por si el modelo no hizo caso.
3. **Pregunta si no está seguro.** Una mujer de voz grave y un hombre alterado suenan parecido. En
   esos casos no adivina: marca la línea y tú eliges ♀ o ♂.

Para corregir varias líneas seguidas del mismo personaje, haz clic en la primera, **Mayús + clic**
en la última y elige la voz o el personaje.

Al traducir al inglés, AniSub se salta todo esto: "I'm ready" es igual para todos.

Lo que no se puede saber por la voz es el género de la persona **a la que se habla** ("¿estás
cansada?"). Ahí ayuda que los personajes estén en el glosario.

## Elegir modelo

En **Motor** hay una lista recomendada, y cada modelo indica si cabe en tu gráfica. Que quepa
entero es lo que más influye en la velocidad.

| Modelo | Tamaño | Para quién |
|---|---|---|
| **TranslateGemma 4B** | 3,3 GB | El recomendado. Hecho para traducir y cabe en 4 GB de gráfica |
| Qwen 2.5 7B | 4,7 GB | Sigue bien el glosario. Mejor con 6 GB o más |
| Aya Expanse 8B | 5,1 GB | Muchos idiomas, árabe incluido. 6 GB o más |
| Gemma 2 9B | 5,4 GB | 8 GB o más |
| TranslateGemma 12B | 8,1 GB | 10 GB o más |

AniSub se ha probado a fondo con TranslateGemma 4B y con Qwen 2.5 7B. Los demás son propuestas por
sus características. También puedes escribir el nombre de cualquier otro de
[ollama.com/library](https://ollama.com/library).

## Usar tu propio modelo .gguf

En **Motor → Tu propio modelo**:

1. **Elegir .gguf** y selecciona tu archivo.
2. **Elegir Modelfile**, si tu modelo viene con uno. Es opcional.
3. Ponle un nombre y pulsa **Usar este modelo**.

El Modelfile es un texto que explica a Ollama cómo hablarle al modelo. Uno sencillo:

```
FROM ./mi-modelo.gguf
PARAMETER temperature 0.2
TEMPLATE """{{ .System }}
{{ .Prompt }}"""
```

La línea `FROM` da igual lo que ponga: AniSub la cambia por el archivo que elegiste. Si tu modelo
responde cosas raras, casi siempre es por la plantilla (`TEMPLATE`): copia la que recomiende la
página de donde lo bajaste. Ollama hace su propia copia, así que el `.gguf` original se puede borrar.

## Plantillas

Una plantilla es el aspecto completo de la app: tu personaje, sus colores, el fondo, el círculo de
invocación y la frase de bienvenida. Puedes hacer todas las que quieras y cambiar con un clic.

![Las plantillas que vienen de fábrica](capturas/es/plantillas.png)

### Poner a tu personaje

**Suelta su imagen en la ventana.** Con eso ya tienes una plantilla tuya. Vale una imagen, varias o una
carpeta entera, en `.png`, `.jpg` o `.webp`.

- Sale en la portada, mientras traduce, al terminar, en el logo y en la barra de tareas.
- Los `.png` con **fondo transparente** son los que mejor quedan: el personaje se pone de pie delante
  del círculo. Una foto vertical aparece dentro del círculo, y una apaisada hace de fondo.
- Con varias imágenes, cada momento usa una distinta. La **principal** es la de la portada: se cambia
  haciendo clic en ella. Y puedes colocarlas tú a mano: lo cuenta [El lienzo](#el-lienzo).

AniSub no trae personajes, porque tienen dueño. Trae ocho plantillas pensadas para que pongas el tuyo:

| Plantilla | Colores | Círculo | Fondo | Va bien con |
|---|---|---|---|---|
| Explosión | carmesí y oro | estrella y runas | anochecer | Megumin |
| Grimorio | azul y plata | flor arcana | valle nocturno | Frieren |
| Aura | naranja y amarillo | rayos de energía | mar de nubes | Goku |
| Torbellino | naranja y celeste | espiral de viento | mar de nubes | Naruto |
| Llamarada | magenta y ámbar | sol de fuego | anochecer | Flare |
| Sakura | rosa | flor de cerezo | cerezos y luna | |
| Medianoche | violeta y oro | luna y estrellas | valle nocturno | |
| Bosque | verde | enredadera | bosque | |

### Hacer la tuya

En **Plantillas**, pulsa **Nueva**, o elige una y pulsa **Editar**. Las de fábrica no se tocan: en cuanto
cambias algo, se guarda como plantilla tuya. Todo se ve al momento y se guarda solo, y **Deshacer** da
marcha atrás paso a paso.

- **Título.** El nombre junto al icono, con su letra y su tamaño. Sirve cualquier letra instalada en Windows.
- **Icono.** Cambia de tamaño aquí, y de contenido en el lienzo. Es también el de la barra de tareas.
  **Poner en el escritorio** crea un acceso directo con él. Los accesos directos a AniSub, estén en el
  escritorio, en el menú Inicio o anclados a la barra de tareas, cambian solos con la plantilla.
- **Frase.** Las dos líneas grandes de la portada, también con su letra y su tamaño.
- **Colores.** Elige tres: el principal, el de los detalles y el del fondo. **Sacarlos de la imagen**
  propone los de tu personaje, y cada clic prueba otros. Elijas lo que elijas, AniSub los ajusta para
  que el texto se lea.
- **Fondo.** Los de la app se tiñen con tus colores. También puedes poner tu propia imagen.
- **Círculo.** Hay ocho, o ninguno. Gira mientras traduce y se llena con el avance.

### El lienzo

Arriba del editor está el lienzo, con cinco escenas: **Portada**, **Episodios**, **Traducir**, **Mientras
traduce** e **Icono**. La app las coloca sola hasta que tocas una; entonces es tuya, y lleva un punto (•).
**Colocar sola** la devuelve a como estaba.

Cada escena es un montón de **capas**. Con **Agregar imagen** pones todas las que quieras a la vez.

| Quiero… | Cómo |
|---|---|
| Mover algo | Arrástralo. Se pega a los bordes y al centro; con Alt, no. Las flechas del teclado afinan |
| Cambiar su tamaño | Tira de una esquina, o usa **Tamaño** |
| Ponerlo delante o detrás | Flechas ▲ ▼ de su capa. La de arriba tapa a las de abajo |
| Quedarme con un trozo | **Recortar**, y mueve los bordes. **Entera** quita el recorte |
| Que llene la escena | **Llenar** |
| Que se funda con el fondo | **Fundir bordes** |
| Quitar un fondo blanco o liso | **Sin fondo** |
| Que salga en redondo o del revés | **Redonda**, **Voltear** |
| Esconderlo sin borrarlo | El ojo de su capa |

La **Penumbra del texto** es la sombra que deja leer lo que hay escrito encima. Súbela o bájala como
cualquier otra capa: lo que quede por encima de ella no se oscurece.

El **Icono** es independiente. Puedes tener un personaje en la portada y otro, por ejemplo su versión
chibi, junto al título y en la barra de tareas.

### Compartirla: archivos `.anisub`

**Compartir** guarda la plantilla en un solo archivo `.anisub`. Quien lo reciba solo tiene que soltarlo
en su ventana, o usar **Abrir .anisub**. Lleva dentro tus imágenes: compártelo solo si puedes
compartirlas.

Las letras no van dentro: quien no tenga la tuya verá la de la app.

Por dentro es un `.zip` con las imágenes y un `plantilla.json`:

```json
{
  "name": "Mi plantilla",
  "title": "Mi traductor",
  "title_font": "Impact",
  "title_size": 22,
  "icon_size": 48,
  "colors": [[217, 43, 58], [233, 196, 106], [20, 17, 19]],
  "sky": "dusk",
  "circle": "star",
  "motto": ["Tu anime,", "en tu idioma"],
  "pictures": ["grande.png", "chibi.png"],
  "clear": ["chibi.png"],
  "scenes": {
    "icon": [{ "what": { "picture": "chibi.png" }, "size": 1.0 }]
  }
}
```

| Campo | Valores |
|---|---|
| `colors` | Principal, detalles y fondo, cada uno en rojo, verde y azul de 0 a 255 |
| `sky` | `dusk`, `valley`, `clouds`, `branches`, `forest`, `plain` o `{"own": "fondo.jpg"}` |
| `circle` | `star`, `flower`, `aura`, `swirl`, `flame`, `petals`, `moon`, `vine` o `none` |
| `title_size`, `icon_size` | De 12 a 60 el título, y de 24 a 120 el icono |
| `motto_size` | La frase, de 0.5 a 1.6 veces lo normal |
| `pictures` | Hasta doce imágenes. La primera es la principal |
| `clear` | Las que van sin su fondo liso |
| `scenes` | `cover`, `header`, `side`, `run` e `icon`. Solo las que hayas tocado, con sus capas de atrás hacia delante |

Las medidas de una capa van en altos de la escena. `side` dice desde qué lado se mide `x`: `left`,
`center` o `right`.

Al abrir una plantilla ajena, AniSub solo saca de ella las imágenes que nombra y comprueba que lo sean.

## Atajos

| Tecla | Qué hace |
|---|---|
| ↑ ↓ | Línea anterior o siguiente |
| Ctrl + Enter | Dar por buena la línea y pasar a la siguiente |
| Alt + ↑ ↓ | Ir a la anterior o siguiente línea dudosa o sin traducir |
| Mayús + clic | Elegir varias líneas seguidas |
| Flechas, en el lienzo | Mover la capa elegida; con Mayús, más deprisa |

## Preguntas y problemas

**Va muy lento.** Mira en Motor si tu modelo "cabe entero en tu gráfica". Cierra juegos y
navegadores con muchas pestañas: usan la misma memoria.

**"Ollama está apagado".** Pulsa **Encender**. Si no arranca, reinicia el PC.

**VLC no muestra los subtítulos.** Comprueba que la carpeta `Subs` está junto al video y que el
video conserva su nombre. También puedes arrastrar el subtítulo a la ventana de VLC.

**Sale el subtítulo original y no el mío.** En VLC, menú Subtítulo → Pista, y elige el tuyo.

**Tradujo mal un nombre.** Agrégalo al glosario y usa **Traducir de nuevo**.

**¿Traduce la letra de las canciones?** En un `.ass`, no, salvo que la marques. En un `.srt`
normal, deja igual la que está en japonés con letras latinas.

**¿Censura?** No. Los insultos y las amenazas llevan la misma fuerza que en el original. El modelo tiende
a suavizarlos, así que AniSub lo detecta y se los vuelve a pedir. En la prueba con 30 frases fuertes pasó
de conservar 5 a conservar 24; alguna todavía puede salir más suave. Donde el original no tiene
groserías, no las añade. Lo comprueba cuando el original está en inglés y, con los insultos más claros, en
japonés.

**¿Es perfecto?** No. Es un modelo pequeño corriendo en tu PC. En una temporada de 24 episodios leída
línea a línea se entendía todo, pero en cada episodio había bastantes frases por retocar: algún
sentido cambiado y muchas que suenan a traducción literal. Pasa por Revisar antes de compartirlo.

**¿Y si el modelo se atasca de madrugada?** Si se queda repitiendo lo mismo, la app parte esas líneas,
las pide de otra manera y sigue con la temporada. Si alguna no sale, queda marcada en Revisar.

**El archivo AniSub.exe no cambia de icono.** Es normal: el suyo va grabado dentro. Cambian la barra de
tareas y los accesos directos; usa uno de esos en el escritorio.

## Dónde guarda las cosas

Todo está en `%LOCALAPPDATA%\AniSub` (pégalo en la barra del Explorador):

| Carpeta | Contenido |
|---|---|
| `glosarios` | Tus glosarios. **Haz copia de esta** |
| `progreso` | Lo traducido, por episodio e idioma |
| `escuchado` | Lo transcrito de videos sin subtítulos |
| `plantillas` | Tus plantillas, con sus imágenes |
| `iconos` | Los iconos de los accesos directos |
| `ffmpeg`, `voz` | Programas instalados por la app |
| `ajustes.json` | Tus preferencias |

Los modelos los guarda Ollama en `%USERPROFILE%\.ollama`.

## Para programadores

Rust, con [egui](https://github.com/emilk/egui) para la ventana.

```powershell
cargo build --release
cargo test --workspace
```

Para crear el instalador, con [Inno Setup 6.7](https://jrsoftware.org/isinfo.php) o posterior:

```powershell
.\instalador\crear.ps1
```

Queda en `dist\instalador`. En silencio: `/VERYSILENT /LANG=es /PIEZAS=ffmpeg,voz,ollama,modelo=translategemma:4b`.
El desinstalador en silencio solo quita el programa.

La app queda en `target\release\anisub-app.exe`. Hay también un comando, para subtítulos sueltos:

```powershell
target\release\anisub.exe --in "Ep01.srt" --lang fr --glossary data\higurashi.json
```

```
anisub/
├─ core/  la lógica, sin ventana
│   ├─ document, srt, ass, vtt, tags   leer y escribir subtítulos conservando todo
│   ├─ i18n, idiomas/                  el idioma de la app: un archivo por idioma
│   ├─ lang, glossary                  idiomas de los subtítulos y glosario
│   ├─ translate, pipeline             hablar con el modelo, lotes y control de calidad
│   ├─ tone                            que las groserías no salgan suavizadas
│   ├─ voice, agree                    reconocer la voz y corregir la concordancia
│   ├─ listen                          transcribir el audio (whisper.cpp)
│   ├─ engine                          Ollama: instalar, modelos y .gguf propio
│   └─ media, export, store            ffmpeg, guardar y empaquetar, avance
├─ ui/    la ventana; una sección por archivo en src/views
├─ cli/   el comando
├─ instalador/  el instalador, el desinstalador y las licencias de terceros
└─ data/  glosarios de fábrica
```

`cargo run --release -p anisub_core --example video` prueba todo el proceso con un video real, sin
abrir la ventana.

## Mejorar AniSub

Toda ayuda vale: código, glosarios, plantillas o avisar de una mala traducción.

- **¿Tradujo algo mal?** Abre un aviso (*issue*) con la frase original, lo que salió, lo que debería decir,
  el idioma y el modelo.
- **¿Una frase de la app suena rara en tu idioma?** Cada uno tiene su archivo en `core/idiomas` (`en.json`,
  `fr.json`…), con el texto en español a la izquierda y la traducción a la derecha. Cámbiala y manda tu propuesta
  (*pull request*): no hace falta saber programar.
- **¿Sabes programar?** Haz una copia (*fork*), cambia lo que quieras, pasa `cargo test --workspace` y
  manda tu propuesta (*pull request*).
- **¿Hiciste una plantilla?** Compártela solo con imágenes tuyas o que tengas permiso para usar.

No subas videos, subtítulos completos ni imágenes de personajes: tienen dueño.

## Créditos y licencia

AniSub fue creado por **[MrIndi](https://github.com/mrindi2010-code)**.

| | |
|---|---|
| Idea, dirección de arte y estilo, pruebas | MrIndi |
| Ayuda con el código | [Claude](https://claude.com), de Anthropic |

Se distribuye con la [Licencia Apache 2.0](LICENSE). Puedes usarlo, cambiarlo y compartirlo, también en
proyectos de pago, con tres condiciones: incluir la licencia, conservar el aviso [NOTICE](NOTICE), que
nombra a su autor original, y decir qué archivos cambiaste.

AniSub se apoya en [ffmpeg](https://ffmpeg.org), [Ollama](https://ollama.com),
[whisper.cpp](https://github.com/ggml-org/whisper.cpp),
[TranslateGemma](https://ollama.com/library/translategemma) y
[egui](https://github.com/emilk/egui). Los programas y los modelos se descargan de su sitio oficial y cada
uno tiene su licencia. Lo que va dentro de AniSub está en
[LICENCIAS_DE_TERCEROS.txt](LICENCIAS_DE_TERCEROS.txt).

El sombrero, los fondos y los círculos son originales de este proyecto (`ui/arte`, que se genera con los
guiones de `ui/arte/fuentes`, y `ui/src/circle.rs`). Los personajes y series que se nombran son de sus
dueños: este es un proyecto de fans, sin relación con ellos. Usa AniSub con videos e imágenes que tengas
derecho a usar.
