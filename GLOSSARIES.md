# Glossary guide

**English** · [Español](GLOSARIOS.md)

A glossary tells AniSub what you already know about your anime: who each character is, whether they're a woman or a
man, how they speak and which words must always come out the same. With a good one, names stop changing and gender
comes out right. You make it once per series and it works for all its episodes.

## Make one in five minutes

1. Add the episodes and open **Glossary**.
2. Click **New**. It takes the name of the series you have loaded.
3. In **Characters**, add the five or six main ones: name and ♀ or ♂. That alone makes a difference.
4. In **Fixed words**, add the places and terms that belong to the series.
5. That's it. It saves by itself. Go to **Translate**.

If you see a wrong name later, come back, add it and use **Translate again**.

## Characters

| Column | What to write | Example |
|---|---|---|
| **Name** | How you want to see it written, the same as in the English subtitle | `Rika Furude` |
| **Nicknames** | Other ways of calling them, separated by commas | `Rika, Rika-chan` |
| **Gender** | ♀ or ♂ | ♀ |
| **In Japanese** | Their name in Japanese. Optional | `古手梨花` |
| **How they speak** | A short sentence about their way of speaking. Optional | `little girl; speaks sweetly; sometimes solemn` |

### Name and nicknames

- Write the name **exactly as in the original**. If the subtitle says `Ryuugu`, don't write `Ryugu`.
- Put the first name in nicknames: it's what people use most when speaking.
- Honorifics (`-chan`, `-kun`, `-san`, `-sama`) are kept by themselves. You don't need to repeat each name with all of
  them.

### Gender

It's the most important column. It does two things:

- The model uses "he" and "she", or "cansado" and "cansada", correctly when someone talks **about** that character.
- In **Review**, when you choose them as the speaker, the line is fixed instantly.

Write how they're treated in the series. For a boy everyone takes for a girl, choose what you expect to read in the
subtitle.

If a character doesn't fit either, leave it blank and explain it in "How they speak".

### In Japanese

It only matters with **videos without subtitles**, but there it's decisive: the voice recognizer hears sounds, and
without this hint it writes the names as best it can. You'll find it in the character's entry on Wikipedia or on the
series' website: copy and paste.

The recognizer pays attention to the first names on the list. **Put the main ones at the top.**

### How they speak

Short and specific. Describe the tone, not the story. You can write it in your own language.

| Good | Bad |
|---|---|
| `formal, polite with everyone` | `he's the eldest son of an important family who…` |
| `rough, short sentences` | `I really like her` |
| `refers to herself by her own name` | `appears in episode 4` |
| `elderly, old-fashioned language` | *(a whole paragraph)* |

Avoid telling the plot: the model might use it where it doesn't belong.

## Fixed words

For whatever must **always** be translated the same way.

| In English | In your language | When |
|---|---|---|
| `Hinamizawa` | `Hinamizawa` | A proper name: write the same thing in both |
| `curse` | `maldición` | A word whose translation you want to fix |
| `Soul Society` | `Sociedad de Almas` | A term from the series |

- **The same in both columns** means "don't translate it into any language". It works for all eight.
- **Translating into English?** You only see two columns: how you want the word in English and how it's written in
  Japanese. Without the Japanese it does nothing.
- **A different translation** is only used in that language. If you write `curse → maldición`, it won't slip into
  French: there the model decides, unless you switch to French at the top and write the French one too.
- Don't fix common words like `run` or `light`. They mean many things and would come out forced.
- Between 5 and 20 is usually enough. With hundreds, the model gets distracted and runs slower.

## Tips

- **Start small.** Translate one episode, see what fails and add only that.
- **One glossary per series.** If they share a world, one can work for several seasons.
- **Look at the "A name was changed" lines** in Review: they tell you what's missing from the glossary.
- **Share it.** It's a small file: someone else opens it with **Open file**.

## Inside the file

You don't need to touch it, but it's plain text in JSON format. It's in `%LOCALAPPDATA%\AniSub\glosarios`.

```json
{
  "title": "My anime",
  "characters": [
    {
      "name": "Aiko Mori",
      "aliases": ["Aiko", "Ai-chan"],
      "gender": "woman",
      "note": "direct and playful; casual with everyone",
      "ja": "森愛子"
    },
    { "name": "Captain Dorn", "gender": "man", "note": "military, curt" }
  ],
  "terms": [
    { "en": "Skyreach", "es": "Skyreach", "ja": "スカイリーチ" },
    { "en": "the Hollow", "es": "el Vacío", "fr": "le Néant", "pt-BR": "o Vazio" }
  ]
}
```

| Field | Required | Notes |
|---|---|---|
| `title` | no | The name shown in the list |
| `characters[].name` | yes | |
| `characters[].aliases` | no | List of texts |
| `characters[].gender` | no | `"woman"` or `"man"`. It accepts nuances: `"woman (little girl)"`. The app writes it in Spanish: `"mujer"`, `"hombre"` |
| `characters[].note` | no | How they speak |
| `characters[].ja` | no | Name in Japanese |
| `terms[].en` | yes | The word in English |
| `terms[].es` | no | In Spanish, Latin American or European |
| `terms[].es-ES`, `pt-BR`, `fr`, `ar`, `it`, `de` | no | The word in that language |
| `terms[].ja` | no | In Japanese |

If you edit it by hand, the usual mistakes are an extra comma at the end of a list or a missing closing quote. If it
doesn't appear in the app, paste it into a JSON validator and it will tell you the line.

### Getting it chosen by itself

AniSub suggests a glossary when its **file name** appears in the name of the episodes. If the file is called
`higurashi.json`, it's chosen when you load `Higurashi - 01.mkv`.

## The built-in one

AniSub includes a glossary for *Higurashi no Naku Koro ni* with 22 characters. It's a good example: open it and see how
it's made (its notes are in Spanish). If you change it, the app saves your version separately and leaves the original
alone.
