# El sombrero y el icono de AniSub. Uso: python sombrero.py <carpeta arte>
import math, sys
from PIL import Image, ImageDraw, ImageFilter
OUT, N = sys.argv[1], 2048
HAT, SHADE, GOLD, EMBER = (0xD8, 0x2A, 0x42), (0x9C, 0x18, 0x2D), (0xF4, 0xBE, 0x4A), (0xF0, 0x6A, 0x3A)
turn = lambda k, n: (math.cos(k / n * math.tau), math.sin(k / n * math.tau))
oval = lambda cx, cy, rx, ry: [(cx + rx * x, cy + ry * y) for x, y in (turn(k, 64) for k in range(64))]
def spark(cx, cy, r, tall):
    x, y = (r * .3, r) if tall else (r, r * .3)
    return [(cx, cy - y), (cx + x, cy), (cx, cy + y), (cx - x, cy)]
PARTS = [
    ([(-.14, -.38), (.12, -.80), (.74, -.62), (.30, -.42), (.27, -.25)], SHADE), (oval(0, .46, .98, .28), SHADE), (oval(0, .41, .98, .25), HAT),
    ([(-.52, .36), (-.17, -.42), (.10, -.62), (.29, -.32), (.52, .36)], HAT), (oval(0, .35, .52, .13), GOLD),
    ([(-.52, .35), (-.44, .17), (.455, .17), (.52, .35)], GOLD), (oval(0, .17, .448, .10), HAT),
    (spark(.76, -.6, .2, True), GOLD), (spark(.76, -.6, .2, False), GOLD)]
def hat(img, s, ox, oy):
    d = ImageDraw.Draw(img)
    for pts, c in PARTS: d.polygon([(ox + x * s, oy + y * s) for x, y in pts], fill=c + (255,))
h = Image.new('RGBA', (N, N)); hat(h, N * .49, N * .5, N * .53); h = h.crop(h.getbbox())
h.resize((640, round(640 * h.height / h.width)), Image.LANCZOS).save(f'{OUT}/sombrero.png')
bg = Image.new('RGBA', (N, N)); g = ImageDraw.Draw(bg)
for y in range(N): g.line((0, y, N, y), fill=(int(30 + 66 * y / N), int(12 + 4 * y / N), int(18 + 14 * y / N), 255))
c, ring = N / 2, Image.new('RGBA', (N, N)); r = ImageDraw.Draw(ring)
for k, w in ((.43, 26), (.385, 10), (.30, 14)): r.ellipse((c - N * k, c - N * k, c + N * k, c + N * k), outline=EMBER + (190,), width=w)
star = [(c + N * .3 * math.cos((k * 3 / 7 - .25) * math.tau), c + N * .3 * math.sin((k * 3 / 7 - .25) * math.tau)) for k in range(8)]
r.line(star, fill=EMBER + (110,), width=10)
bg.alpha_composite(ring.filter(ImageFilter.GaussianBlur(22))); bg.alpha_composite(ring); hat(bg, N * .345, N * .485, N * .535)
m = Image.new('L', (N, N)); ImageDraw.Draw(m).rounded_rectangle((40, 40, N - 40, N - 40), 460, fill=255)
i = Image.new('RGBA', (N, N)); i.paste(bg, (0, 0), m); i = i.resize((512, 512), Image.LANCZOS)
i.save(f'{OUT}/icono.png'); i.save(f'{OUT}/anisub.ico', sizes=[(k, k) for k in (16, 24, 32, 48, 64, 128, 256)])
