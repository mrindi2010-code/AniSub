<p align="center"><img src="ui/arte/icono.png" height="180" alt="AniSub's hat inside its summoning circle"></p>

# AniSub

**English** · [Español](README.es.md)

**Your anime, in your language.** AniSub takes the subtitles out of your episodes, translates them on your
own PC and leaves them ready for VLC. If a video has no subtitles, it listens to the Japanese and writes them.

- Translates **into eight languages**: English, Latin American Spanish, European Spanish, Brazilian Portuguese,
  French, Arabic, Italian and German.
- The app itself **speaks seven languages** too: English, Spanish, Portuguese, French, German, Italian and
  Arabic. Switch any time from the globe at the top.
- Gets **gender** right: it hears whether a woman or a man is speaking and writes "cansada" or "cansado".
- Knows your anime: a **glossary** tells it who is who and which words to leave alone.
- **Uncensored**: it tries to keep insults and threats as strong as the original.
- Everything happens on your PC. Free, no accounts, and nothing is sent to the internet.

**[Download for Windows](../../releases)** · Beta 0.3: everything is understandable, but check the translation
before you share it.

![AniSub's start screen](capturas/en/inicio.png)

> **First time with glossaries?** There's a separate guide: [GLOSSARIES.md](GLOSSARIES.md).

## Contents

1. [What you need](#what-you-need)
2. [Install and uninstall](#install-and-uninstall)
3. [Get started in five minutes](#get-started-in-five-minutes)
4. [Change the language of the app](#change-the-language-of-the-app)
5. [What it translates from](#what-it-translates-from)
6. [The sections, one by one](#the-sections-one-by-one)
7. [Videos without subtitles](#videos-without-subtitles)
8. [Getting gender right](#getting-gender-right)
9. [Choosing a model](#choosing-a-model)
10. [Using your own .gguf model](#using-your-own-gguf-model)
11. [Themes](#themes)
12. [Shortcuts](#shortcuts)
13. [Questions and problems](#questions-and-problems)
14. [Where it keeps things](#where-it-keeps-things)
15. [For developers](#for-developers)
16. [Improve AniSub](#improve-anisub)
17. [Credits and license](#credits-and-license)

## What you need

| | Minimum | Recommended |
|---|---|---|
| Windows | 10, 64-bit | 11 |
| Memory | 8 GB | 16 GB |
| Graphics card | none (it will be slow) | NVIDIA with 4 GB or more |
| Disk | 8 GB free | 12 GB free |

You don't have to install anything by hand: the installer downloads it for you. If something is missing later,
the app tells you and installs it with one button:

| Piece | What it's for | Download |
|---|---|---|
| ffmpeg | Reading the videos and drawing the preview | 200 MB |
| Ollama | Running the model that translates | 2.1 GB |
| A model | Translating | 3.3 GB for the recommended one |
| Voice recognizer | Only for videos without subtitles | 1.3 GB with NVIDIA, 600 MB without |

WinRAR is optional: without it, packages come out as `.zip` instead of `.rar`.

## Install and uninstall

Open **AniSub-Setup-0.3.0.exe** and choose your language. It doesn't ask for administrator rights.

- **What AniSub needs.** You choose what gets downloaded and which model to translate with. Anything you
  already have shows as "you already have it" and isn't downloaded again. You can also use **your own model**:
  choose the `.gguf` and, if you have it, its Modelfile.
- If you stop the download or lose your connection, AniSub is installed anyway. Finish whatever is missing in
  **Engine**.
- If it ends with **Your PC needs a restart**, Ollama was installed but couldn't start. Restart, open AniSub and
  download the model in **Engine**.
- `.anisub` themes open with a double click.

The installer isn't digitally signed, so Windows may warn that it doesn't recognize it. If you downloaded it
from [this page](../../releases), click **More info** and then **Run anyway**.

To remove it: Windows Settings, Apps, AniSub, **Uninstall**. Before deleting anything it asks you:

| Option | Default |
|---|---|
| ffmpeg and the voice recognizer that AniSub downloaded | Selected |
| Your themes, glossaries, settings and saved translations | Not selected |
| Ollama with **all** its models and files | Stays |

**Keep Ollama if you use it in other projects.** Removing it also deletes models that aren't AniSub's: it shows
you the list and asks again. Your videos and exported subtitles are never touched.

## Get started in five minutes

1. Open **AniSub**. If you see "Still to install…", click **Install everything** and wait.
2. **Drag your episodes** onto the window, or a whole folder.
3. Click **Continue**, choose the **language** and click **Translate**.
4. When it finishes, go to **Review** and look at what's under "To review".
5. In **Export**, click **Export**. The subtitles go into a `Subs` folder next to your videos: open the episode
   with VLC and they're already there.

## Change the language of the app

Click the **globe** at the top right and choose. Everything changes at once: screens, warnings and errors.

The first time, AniSub opens in the language you chose in the installer. If you didn't choose one, it uses the
Windows language, or English if it doesn't speak that one.

This is separate from the language of the subtitles, which you choose in the list next to the globe. You can
have the app in English and translate into French.

## What it translates from

AniSub chooses by itself, and it depends on the language you want:

| Into… | It starts from |
|---|---|
| **English** | The Japanese subtitles, if there are any. Otherwise, it listens to the Japanese |
| **Any other** | The English subtitles, if there are any. Otherwise, it listens to the Japanese |

- If you want English and the video **already has English subtitles**, it tells you. "Signs & Songs" tracks don't
  count.
- Under each card you can choose another track, or **By ear** to ignore the subtitles and use the audio.
- Loose subtitles can be in English, Japanese, Chinese or Korean: it recognizes them by their text.

## The sections, one by one

### Episodes

It accepts `.mkv` and `.mp4` videos, and loose `.srt`, `.vtt` and `.ass` subtitles. If a loose
subtitle has the same name as a video in its folder, AniSub uses that video for the voices and the preview.

- **Click a card** to include it or leave it out.
- If the video has several tracks, a list appears below it. The option **By ear** ignores the subtitles and uses
  the audio.

### Translate

Choose the language and check the glossary and the model. While it works you see the original line, its
translation and how long is left. You can stop, close the app and continue another day: progress is saved.

Each language keeps its own translation. You can have the same episode in French and in Spanish, and switch
between them with the list at the top.

**Translate again** redoes the selected episodes, for example after changing the glossary, and respects whatever
you corrected by hand.

### Review

![Review: the original, the translation and what's worth checking](capturas/en/revisar.png)

The table shows the time, the voice (♀ or ♂), the original and the translation. On the right is the video frame
with the subtitle on it, and the text, which you can edit directly.

Lines marked ⚠ are the ones worth checking:

| Warning | What to do |
|---|---|
| Is a woman or a man speaking? | Click **♀ Woman** or **♂ Man**: it's fixed instantly |
| Still not translated | **Translate again**, or write it yourself |
| A sentence may be missing | Compare it with the original |
| Says more than the original | Compare it with the original |
| A name was changed | Fix it, and add the character to the glossary |
| Has letters from another language | **Translate again** |

"Letters/s" tells you whether there's time to read it. In orange, the line is worth shortening.

### Export

- **Change font, size and color** shows the result over your own video. An `.srt` can't store style, so in that
  case it's saved as `.ass`.
- The file is named after the video plus the language, for example `Episode 01.es.srt`. VLC loads it by itself,
  and several languages can live side by side.
- If the original had lines that appear at the same time and one has no duration (common in many `.mp4`), they're
  joined into the same subtitle so they can be seen.
- The original is never modified.

### Glossary

Characters and fixed words. It's explained in [GLOSSARIES.md](GLOSSARIES.md). Careful: the built-in Higurashi one
has plot spoilers.

### Themes

How the app looks. It's explained in [Themes](#themes).

### Engine

What's installed, the model that translates and your own `.gguf`.

## Videos without subtitles

The card shows headphones and says "No subtitles: I'll listen to it". You don't need to do anything special:
select the episode and click Translate. AniSub listens to the audio, writes down what is said with its timing and
translates it straight from Japanese, without going through English.

- It cuts the audio at the pauses, so each line comes out on its own and on time.
- On a laptop RTX 3050, listening to a 24-minute episode takes **about two minutes**, and translating it about
  five more. Without an NVIDIA card it can take longer than the episode itself.
- What it hears is saved: translating it into another language later doesn't repeat that step.
- Write the names in the glossary **in Japanese**. Nothing improves the result more.
- It also transcribes songs, and it can get shouts, whispers or overlapping voices wrong. Japanese also has many
  words that sound the same: "injection" and "parking" are both *chūsha*, and sometimes it picks the wrong one. If
  there are subtitles to start from, they usually give better results.
- Japanese often doesn't say who it's talking about. In English, check now and then that an "I" isn't a "you".

## Getting gender right

A subtitle doesn't say who is speaking, and in many languages that decides the word: "I'm ready" is "estoy
lista" for a woman and "estoy listo" for a man. AniSub solves it in three steps:

1. **It listens to the voice** in each line and measures its pitch and timbre. If it clearly sounds like a woman
   or a man, it tells the model.
2. **It fixes the agreement** in Spanish, Portuguese, French and Italian, in case the model didn't listen.
3. **It asks when it isn't sure.** A woman with a deep voice and an agitated man sound alike. In those cases it
   doesn't guess: it marks the line and you choose ♀ or ♂.

To fix several lines in a row from the same character, click the first one, **Shift + click** the last one and
choose the voice or the character.

None of this applies to English, where "I'm ready" is the same for everyone: there it saves the time.

What the voice can't tell is the gender of the person **being spoken to**. Having the characters in the glossary
helps there.

## Choosing a model

**Engine** has a recommended list, and each model says whether it fits on your graphics card. Fitting entirely is
what matters most for speed.

| Model | Size | Who it's for |
|---|---|---|
| **TranslateGemma 4B** | 3.3 GB | The recommended one. Made for translating, and fits on a 4 GB card |
| Qwen 2.5 7B | 4.7 GB | Follows the glossary well. Better with 6 GB or more |
| Aya Expanse 8B | 5.1 GB | Many languages, Arabic included. 6 GB or more |
| Gemma 2 9B | 5.4 GB | 8 GB or more |
| TranslateGemma 12B | 8.1 GB | 10 GB or more |

AniSub has been tested thoroughly with TranslateGemma 4B and Qwen 2.5 7B. The others are suggestions based on
their specifications. You can also type the name of any other from [ollama.com/library](https://ollama.com/library).

## Using your own .gguf model

In **Engine → Your own model**:

1. **Choose .gguf** and pick your file.
2. **Choose Modelfile**, if your model comes with one. It's optional.
3. Give it a name and click **Use this model**.

The Modelfile is a text that tells Ollama how to talk to the model. A simple one:

```
FROM ./my-model.gguf
PARAMETER temperature 0.2
TEMPLATE """{{ .System }}
{{ .Prompt }}"""
```

It doesn't matter what the `FROM` line says: AniSub replaces it with the file you chose. If your model answers
strangely, it's almost always because of the template (`TEMPLATE`): copy the one recommended on the page you got it
from. Ollama makes its own copy, so you can delete the original `.gguf`.

## Themes

A theme is the complete look of the app: your character, their colors, the background, the summoning circle and the
welcome motto. Make as many as you like and switch with one click.

![The built-in themes](capturas/en/plantillas.png)

### Add your character

**Drop their image on the window.** That's all it takes to have a theme of your own. One image, several or a whole
folder, as `.png`, `.jpg` or `.webp`.

- They appear on the cover, while translating, when it finishes, in the logo and on the taskbar.
- `.png` files with a **transparent background** look best: the character stands in front of the circle. A vertical
  photo appears inside the circle, and a horizontal one becomes the background.
- With several images, each moment uses a different one. The **main** one is on the cover: click another to change
  it. You can also place them yourself: see [The canvas](#the-canvas).

AniSub doesn't include characters, because they belong to their owners. It comes with eight themes ready for yours:

| Theme | Colors | Circle | Background | Goes well with |
|---|---|---|---|---|
| Explosion | crimson and gold | star and runes | dusk | Megumin |
| Grimoire | blue and silver | arcane flower | night valley | Frieren |
| Aura | orange and yellow | energy rays | sea of clouds | Goku |
| Whirlwind | orange and light blue | wind spiral | sea of clouds | Naruto |
| Blaze | magenta and amber | sun of fire | dusk | Flare |
| Sakura | pink | cherry blossom | cherry trees and moon | |
| Midnight | violet and gold | moon and stars | night valley | |
| Forest | green | vine | forest | |

### Make your own

In **Themes**, click **New**, or choose one and click **Edit**. The built-in ones stay as they are: as soon as you
change something, it's saved as a theme of yours. You see everything instantly, it saves by itself, and **Undo**
goes back step by step.

- **Title.** The name next to the icon, with its font and size. Any font installed in Windows works.
- **Icon.** Change its size here and its content on the canvas. It's also the one on the taskbar. **Put it on the
  desktop** creates a shortcut with it. Shortcuts to AniSub on the desktop, in the Start menu or pinned to the
  taskbar change by themselves with the theme.
- **Motto.** The two large lines on the cover, also with their font and size.
- **Colors.** Choose three: the main one, the one for details and the background. **Take them from the image**
  suggests your character's, and each click tries others. Whatever you choose, AniSub adjusts it so the text can be
  read.
- **Background.** The app's own are tinted with your colors. You can also use your own image.
- **Circle.** There are eight, or none. It spins while translating and fills up as it progresses.

### The canvas

At the top of the editor is the canvas, with five scenes: **Cover**, **Episodes**, **Translate**, **While
translating** and **Icon**. The app arranges them until you touch one; then it's yours, and it shows a dot (•).
**Arrange for me** puts it back as it was.

Each scene is a stack of **layers**. With **Add image** you can place as many as you like at once.

| I want to… | How |
|---|---|
| Move something | Drag it. It snaps to the edges and the center; hold Alt to avoid it. The arrow keys fine-tune |
| Resize it | Pull a corner, or use **Size** |
| Put it in front or behind | The ▲ ▼ arrows on its layer. The ones on top cover the ones below |
| Keep just a part | **Crop**, and move the edges. **Uncrop** removes it |
| Fill the scene | **Fill** |
| Blend it with the background | **Soft edges** |
| Remove a white or plain background | **No background** |
| Make it round or mirrored | **Round**, **Flip** |
| Hide it without deleting it | The eye on its layer |

The **Shade behind the text** is the shadow that keeps the text on top readable. Move it up or down like any other
layer: whatever is above it isn't darkened.

The **Icon** is independent. You can have one character on the cover and another, for example their chibi version,
next to the title and on the taskbar.

### Share it: `.anisub` files

**Share** saves the theme in a single `.anisub` file. Whoever receives it only has to drop it on their window, or
use **Open .anisub**. Your images are inside: share it only if you're allowed to share them.

Fonts aren't included: anyone without yours will see the app's own.

Inside, it's a `.zip` with the images and a `plantilla.json`:

```json
{
  "name": "My theme",
  "title": "My translator",
  "title_font": "Impact",
  "title_size": 22,
  "icon_size": 48,
  "colors": [[217, 43, 58], [233, 196, 106], [20, 17, 19]],
  "sky": "dusk",
  "circle": "star",
  "motto": ["Your anime,", "in your language"],
  "pictures": ["large.png", "chibi.png"],
  "clear": ["chibi.png"],
  "scenes": {
    "icon": [{ "what": { "picture": "chibi.png" }, "size": 1.0 }]
  }
}
```

| Field | Values |
|---|---|
| `colors` | Main, details and background, each as red, green and blue from 0 to 255 |
| `sky` | `dusk`, `valley`, `clouds`, `branches`, `forest`, `plain` or `{"own": "background.jpg"}` |
| `circle` | `star`, `flower`, `aura`, `swirl`, `flame`, `petals`, `moon`, `vine` or `none` |
| `title_size`, `icon_size` | The title from 12 to 60, and the icon from 24 to 120 |
| `motto_size` | The motto, from 0.5 to 1.6 times the normal size |
| `pictures` | Up to twelve images. The first one is the main one |
| `clear` | The ones shown without their plain background |
| `scenes` | `cover`, `header`, `side`, `run` and `icon`. Only the ones you've touched, with their layers from back to front |

Layer measurements are in scene heights. `side` says which side `x` is measured from: `left`, `center` or `right`.

When opening someone else's theme, AniSub only extracts the images it names and checks that they really are images.

## Shortcuts

| Key | What it does |
|---|---|
| ↑ ↓ | Previous or next line |
| Ctrl + Enter | Accept the line and move to the next one |
| Alt + ↑ ↓ | Go to the previous or next line that's doubtful or not translated |
| Shift + click | Select several lines in a row |
| Arrows, on the canvas | Move the selected layer; with Shift, faster |

## Questions and problems

**It's very slow.** Check in Engine whether your model "fits entirely on your graphics card". Close games and
browsers with many tabs: they use the same memory.

**"Ollama is off".** Click **Turn on**. If it doesn't start, restart your PC.

**VLC doesn't show the subtitles.** Check that the `Subs` folder is next to the video and that the video keeps its
name. You can also drag the subtitle onto the VLC window.

**The original subtitle appears instead of mine.** In VLC, menu Subtitle → Sub Track, and choose yours.

**It got a name wrong.** Add it to the glossary and use **Translate again**.

**Does it translate song lyrics?** In an `.ass`, no, unless you select them. In a normal `.srt`, it leaves alone
the ones in Japanese written with Latin letters.

**Does it censor?** No. Insults and threats should be as strong as in the original. The model tends to soften them,
so AniSub detects it and asks again. In a test with 30 strong lines it went from keeping 5 to keeping 24; one may
still come out softer. Where the original has no swearing, it doesn't add any. It checks this when the original is
in English and, for the clearest insults, in Japanese.

**Is it perfect?** No. It's a small model running on your PC. In a 24-episode season read line by line, everything
was understandable, but each episode had quite a few lines to touch up: the odd wrong meaning and many that sound
too literal. Go through Review before sharing it.

**What if the model gets stuck in the middle of the night?** If it keeps repeating itself, the app splits those lines,
asks for them another way and carries on with the season. If one doesn't come out, it's marked in Review.

**The icon of AniSub.exe doesn't change.** That's normal: its own is built in. The taskbar and the shortcuts change;
use one of those on your desktop.

## Where it keeps things

Everything is in `%LOCALAPPDATA%\AniSub` (paste it in the Explorer bar). The folder names are in Spanish:

| Folder | Contents |
|---|---|
| `glosarios` | Your glossaries. **Back this one up** |
| `progreso` | What's been translated, by episode and language |
| `escuchado` | What was transcribed from videos without subtitles |
| `plantillas` | Your themes, with their images |
| `iconos` | The icons for the shortcuts |
| `ffmpeg`, `voz` | Programs installed by the app |
| `ajustes.json` | Your settings |

Ollama keeps the models in `%USERPROFILE%\.ollama`.

## For developers

Rust, with [egui](https://github.com/emilk/egui) for the window. The code and its comments are in Spanish.

```powershell
cargo build --release
cargo test --workspace
```

To create the installer, with [Inno Setup 6.7](https://jrsoftware.org/isinfo.php) or later:

```powershell
.\instalador\crear.ps1
```

It goes to `dist\instalador`. Silent mode: `/VERYSILENT /LANG=en /PIEZAS=ffmpeg,voz,ollama,modelo=translategemma:4b`.
The silent uninstaller only removes the program.

The app ends up in `target\release\anisub-app.exe`. There's also a command, for loose subtitles:

```powershell
target\release\anisub.exe --in "Ep01.srt" --lang fr --glossary data\higurashi.json
```

```
anisub/
├─ core/  the logic, without a window
│   ├─ document, srt, ass, vtt, tags   read and write subtitles without losing anything
│   ├─ i18n, idiomas/                  the language of the app: one file per language
│   ├─ lang, glossary                  subtitle languages and glossary
│   ├─ translate, pipeline             talk to the model, batches and quality checks
│   ├─ tone                            keep swearing from being softened
│   ├─ voice, agree                    recognize the voice and fix the agreement
│   ├─ listen                          transcribe the audio (whisper.cpp)
│   ├─ engine                          Ollama: install, models and your own .gguf
│   └─ media, export, store            ffmpeg, saving and packing, progress
├─ ui/    the window; one section per file in src/views
├─ cli/   the command
├─ instalador/  the installer, the uninstaller and third-party licenses
└─ data/  built-in glossaries
```

`cargo run --release -p anisub_core --example video` tries the whole process with a real video, without opening the
window.

## Improve AniSub

All help is welcome: code, glossaries, themes, or reporting a bad translation. You can write in English or Spanish.

- **Did it translate something wrong?** Open an issue with the original line, what came out, what it should say, the
  language and the model.
- **Does a sentence in the app sound odd in your language?** Each one has its file in `core/idiomas`
  (`en.json`, `fr.json`…), with the Spanish text on the left and the translation on the right. Edit it and send a
  pull request: you don't need to know how to program.
- **Can you code?** Fork it, change whatever you like, run `cargo test --workspace` and send a pull request.
- **Did you make a theme?** Share it only with images that are yours or that you're allowed to use.

Please don't upload videos, complete subtitles or images of characters: they belong to their owners.

## Credits and license

AniSub was created by **[MrIndi](https://github.com/mrindi2010-code)**.

| | |
|---|---|
| Idea, art and style direction, testing | MrIndi |
| Help with the code | [Claude](https://claude.com), by Anthropic |

It's distributed under the [Apache License 2.0](LICENSE). You can use it, change it and share it, also in paid
projects, with three conditions: include the license, keep the [NOTICE](NOTICE), which names its original author, and
say which files you changed.

AniSub builds on [ffmpeg](https://ffmpeg.org), [Ollama](https://ollama.com),
[whisper.cpp](https://github.com/ggml-org/whisper.cpp),
[TranslateGemma](https://ollama.com/library/translategemma) and [egui](https://github.com/emilk/egui). The programs
and models are downloaded from their official sites and each has its own license. What's inside AniSub is listed in
[LICENCIAS_DE_TERCEROS.txt](LICENCIAS_DE_TERCEROS.txt).

The hat, the backgrounds and the circles are original to this project (`ui/arte`, generated by the scripts in
`ui/arte/fuentes`, and `ui/src/circle.rs`). The characters and series mentioned belong to their owners: this is a fan
project with no connection to them. Use AniSub with videos and images you have the right to use.
