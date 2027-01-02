# Temporal: frases inventadas para medir la traducción al inglés con el modelo de verdad.
import json, pathlib
JA = """今の音、聞こえた？ドアの向こうで何か動いたよ。
私のそばを離れないで、愛子。誰にもお前を傷つけさせない。
もう子供じゃないんだからね、蓮！
だったら、俺の後ろに隠れるのはやめろ。
この塔は百年に一度しか開かないんだ。
今になってそれを言うの！？
もう走るのは疲れた…
じゃあ、逃げるのはやめて戦おう。
愛子はどこへ行った？
さっき図書館で見ましたよ。一人で本を読んでいました。
あいつ、また約束を忘れたのか。
ふざけんな、てめえ！ぶっ殺すぞ！
くそっ、間に合わなかったか。
黙れ、このクソ野郎！
すみません、遅くなりました。
気にしないで。私も今来たところだから。
いただきます。
ただいま。
おかえりなさい、お兄ちゃん。
うん。
え？
ううん、なんでもない。
桐生先生、愛子さんの具合はどうですか？
熱は下がりました。明日には学校に行けるでしょう。
よかった…本当によかった。
十年前、この村で三人の子供が消えた。
警察は事故だと言ったけど、誰も信じなかった。
母さんが言ってた。水晶の塔に近づいてはいけないって。
鍵は彼女が持っている。
彼女って、誰のこと？
桜井だよ。あの人だけが真実を知っている。
仕方ないな。付き合ってやるよ。
べ、別にあんたのために作ったんじゃないんだから！
お前、本当に馬鹿だな。
うるさいなあ、もう少し寝かせてよ。
頑張って、蓮くん！
よろしくお願いします。
お疲れ様でした。
まさか、お前が犯人だったとはな。
信じてくれ。俺はやってない。
約束する。必ず帰ってくる。
…死なないでよ、絶対に。
お腹すいた。何か食べたい。
どうして泣いてるの？
泣いてない。目にゴミが入っただけ。
昨日、母さんと喧嘩した。
謝ったほうがいいよ。
わかってる。でも、怖いんだ。
愛子さんは来ないんですか？
風邪を引いたらしいです。
じゃあ、お見舞いに行こう。
好きです。ずっと前から。
そんなこと言われても困る。
このクズが！よくもそんなことができたな！
どけ、クソガキ！
ふざけんな！俺を誰だと思ってる！
離して！痛い！
ごめん、強く握りすぎた。
一人で行くつもり？
ああ。これは俺の問題だ。
バカ。一緒に行くに決まってるでしょ。
ありがとう。"""
ES = """¿Escuchaste eso? Algo se movió detrás de la puerta.
Quédate cerca de mí, Aiko. No dejaré que nadie te haga daño.
¡Ya no soy una niña, Ren!
La torre solo se abre una vez cada cien años.
Estoy harta de correr.
Cierra la puta boca, imbécil.
¿Dónde está Aiko? La vi hace un rato en la biblioteca.
Mi madre decía que nunca nos acercáramos a la torre.
Ella tiene la llave.
No fue un accidente, y tú lo sabes.
Gracias por todo.
Nos vemos mañana."""
def srt(t): return "".join(f"{k+1}\n00:{k//15:02}:{k%15*4:02},000 --> 00:{k//15:02}:{k%15*4+3:02},000\n{l}\n\n" for k, l in enumerate(t.split("\n")))
pathlib.Path("ja.srt").write_text(srt(JA), encoding="utf-8")
pathlib.Path("es.srt").write_text(srt(ES), encoding="utf-8")
pathlib.Path("g.json").write_text(json.dumps({"title": "The Crystal Tower", "characters": [
    {"name": "Aiko Mori", "aliases": ["Aiko"], "gender": "mujer", "ja": "愛子"}, {"name": "Ren", "aliases": ["Ren-kun"], "gender": "hombre", "ja": "蓮"},
    {"name": "Dr. Kiryuu", "aliases": ["Kiryuu"], "gender": "hombre", "ja": "桐生"}, {"name": "Sakurai", "aliases": [], "gender": "mujer", "ja": "桜井"}],
    "terms": [{"en": "Crystal Tower", "es": "Torre de Cristal", "ja": "水晶の塔"}]}), encoding="utf-8")

# En dos partes, para que corran a la vez.
L = JA.split("\n")
pathlib.Path("parte1.srt").write_text(srt("\n".join(L[:31])), encoding="utf-8")
pathlib.Path("parte2.srt").write_text(srt("\n".join(L[31:])), encoding="utf-8")
