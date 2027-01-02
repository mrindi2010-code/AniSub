# Guía de glosarios

[English](GLOSSARIES.md) · **Español**

Un glosario le cuenta a AniSub lo que tú ya sabes de tu anime: quién es cada personaje, si es mujer u
hombre, cómo habla y qué palabras tienen que salir siempre igual. Con uno bueno, los nombres dejan
de bailar y el género sale bien. Se hace una vez por serie y sirve para todos sus episodios.

## Hacer uno en cinco minutos

1. Agrega los episodios y abre **Glosario**.
2. Pulsa **Nuevo**. Toma el nombre de la serie que tengas cargada.
3. En **Personajes**, agrega a los cinco o seis principales: nombre y ♀ o ♂. Con eso ya se nota.
4. En **Palabras fijas**, agrega los lugares y términos propios de la serie.
5. Ya está. Se guarda solo. Ve a **Traducir**.

Si más adelante ves un nombre mal, vuelve, añádelo y usa **Traducir de nuevo**.

## Los personajes

| Columna | Qué poner | Ejemplo |
|---|---|---|
| **Nombre** | Como quieres verlo escrito, igual que en el subtítulo en inglés | `Rika Furude` |
| **Apodos** | Otras formas de llamarle, separadas por comas | `Rika, Rika-chan` |
| **Género** | ♀ o ♂ | ♀ |
| **En japonés** | Su nombre en japonés. Opcional | `古手梨花` |
| **Cómo habla** | Una frase corta sobre su forma de hablar. Opcional | `niña; habla dulce; a veces solemne` |

### Nombre y apodos

- Escribe el nombre **igual que en el original**. Si el subtítulo dice `Ryuugu`, no pongas `Ryugu`.
- Mete en apodos el nombre de pila: es lo que más se usa al hablar.
- Los honoríficos (`-chan`, `-kun`, `-san`, `-sama`) se conservan solos. No hace falta repetir cada
  nombre con todos ellos.

### Género

Es la columna más importante. Sirve para dos cosas:

- Que el modelo use bien "él" y "ella", "cansado" y "cansada" cuando se habla **de** ese personaje.
- Que en **Revisar**, al elegirlo como quien habla, la línea se corrija al momento.

Pon cómo se le trata en la serie. Para un chico al que todos toman por chica, elige lo que esperas
leer en el subtítulo.

Si un personaje no encaja en ninguna de las dos, déjalo sin marcar y explícalo en "Cómo habla".

### En japonés

Solo importa con **videos sin subtítulos**, pero ahí es decisivo: el reconocedor de voz oye sonidos, y
sin esta pista escribe los nombres como puede. Está en la ficha del personaje en Wikipedia o en la
web de la serie: copia y pega.

El reconocedor presta atención a los primeros nombres de la lista. **Pon arriba a los principales.**

### Cómo habla

Corto y concreto. Describe el tono, no la historia.

| Bien | Mal |
|---|---|
| `formal, trata de usted a todos` | `es el hijo mayor de una familia importante que…` |
| `bruto, frases cortas` | `me cae muy bien` |
| `se llama a sí misma por su nombre` | `sale en el episodio 4` |
| `anciano, lenguaje antiguo` | *(un párrafo entero)* |

Evita contar la trama: el modelo podría usarla donde no toca.

## Las palabras fijas

Para lo que debe traducirse **siempre** igual.

| En inglés | En tu idioma | Cuándo |
|---|---|---|
| `Hinamizawa` | `Hinamizawa` | Un nombre propio: escribe lo mismo en las dos |
| `curse` | `maldición` | Una palabra con una traducción que quieres fijar |
| `Soul Society` | `Sociedad de Almas` | Un término de la serie |

- **Lo mismo en las dos columnas** significa "no la traduzcas a ningún idioma". Vale para los ocho.
- **¿Traduces al inglés?** Solo ves dos columnas: cómo quieres la palabra en inglés y cómo se escribe en japonés.
  Sin el japonés no hace nada.
- **Una traducción distinta** solo se usa en ese idioma. Si pones `curse → maldición`, en francés no se
  cuela: allí decide el modelo, salvo que cambies a francés arriba y escribas también la francesa.
- No fijes palabras corrientes como `run` o `light`. Significan muchas cosas y saldrían forzadas.
- Entre 5 y 20 suelen bastar. Con cientos, el modelo se despista y va más lento.

## Trucos

- **Empieza pequeño.** Traduce un episodio, mira qué falla y añade solo eso.
- **Un glosario por serie.** Si comparten mundo, uno puede servir para varias temporadas.
- **Mira las líneas "Cambió un nombre"** en Revisar: te dicen qué falta en el glosario.
- **Compártelo.** Es un archivo pequeño: otra persona lo abre con **Abrir archivo**.

## El archivo por dentro

No hace falta tocarlo, pero es texto normal en formato JSON. Está en
`%LOCALAPPDATA%\AniSub\glosarios`.

```json
{
  "title": "Mi anime",
  "characters": [
    {
      "name": "Aiko Mori",
      "aliases": ["Aiko", "Ai-chan"],
      "gender": "mujer",
      "note": "directa y bromista; tutea a todos",
      "ja": "森愛子"
    },
    { "name": "Capitán Dorn", "gender": "hombre", "note": "militar, seco" }
  ],
  "terms": [
    { "en": "Skyreach", "es": "Skyreach", "ja": "スカイリーチ" },
    { "en": "the Hollow", "es": "el Vacío", "fr": "le Néant", "pt-BR": "o Vazio" }
  ]
}
```

| Campo | Obligatorio | Notas |
|---|---|---|
| `title` | no | El nombre que sale en la lista |
| `characters[].name` | sí | |
| `characters[].aliases` | no | Lista de textos |
| `characters[].gender` | no | `"mujer"` u `"hombre"`. Admite matices: `"mujer (niña)"` |
| `characters[].note` | no | Cómo habla |
| `characters[].ja` | no | Nombre en japonés |
| `terms[].en` | sí | La palabra en inglés |
| `terms[].es` | no | En español, latino o de España |
| `terms[].es-ES`, `pt-BR`, `fr`, `ar`, `it`, `de` | no | La palabra en ese idioma |
| `terms[].ja` | no | En japonés |

Si lo editas a mano, los fallos típicos son una coma de más al final de una lista o unas comillas sin
cerrar. Si no aparece en la app, pégalo en un validador de JSON y te dirá la línea.

### Que se elija solo

AniSub propone un glosario cuando su **nombre de archivo** aparece en el nombre de los episodios. Si el
archivo se llama `higurashi.json`, se elige al cargar `Higurashi - 01.mkv`.

## El que viene de fábrica

AniSub incluye un glosario de *Higurashi no Naku Koro ni* con 22 personajes. Es un buen ejemplo:
ábrelo y mira cómo está hecho. Si lo cambias, la app guarda tu versión aparte y no toca el original.
