"""Dibuja lateral.png, la imagen del asistente, a partir del icono de la app."""
import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

AQUI = Path(__file__).parent
W, H, K = 498, 953, 3
FUEGO, ORO = (0xE0, 0x6A, 0x3C), (0xE9, 0xC4, 0x6A)

im = Image.new("RGB", (W, H))
d = ImageDraw.Draw(im)
for y in range(H):
    t = (y / H) ** 1.6
    d.line([(0, y), (W, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip((0x14, 0x11, 0x13), (0x46, 0x12, 0x1D))))

g = Image.new("RGBA", (W * K, H * K), (0, 0, 0, 0))
gd = ImageDraw.Draw(g)
cx, cy = W * K // 2, int(H * K * 0.60)
en = lambda r, a: (cx + r * K * math.sin(a), cy - r * K * math.cos(a))
for r, w, a in [(300, 4, 150), (276, 2, 110), (190, 3, 120), (178, 1.5, 80)]:
    gd.ellipse([cx - r * K, cy - r * K, cx + r * K, cy + r * K], outline=(*FUEGO, a), width=int(w * K))
for i in range(7):
    gd.line([en(190, math.tau * i / 7), en(190, math.tau * (i + 3) / 7)], fill=(*FUEGO, 70), width=5)
for i in range(48):
    gd.line([en(276, math.tau * i / 48), en(290 if i % 4 else 300, math.tau * i / 48)], fill=(*ORO, 110), width=5)
g = g.resize((W, H), Image.LANCZOS)
im = im.convert("RGBA")
im.alpha_composite(g.filter(ImageFilter.GaussianBlur(9)))
im.alpha_composite(g)

# Del icono, solo el sombrero y la estrella: las manchas grandes de rojo y dorado.
ic = Image.open(AQUI / "../../ui/arte/icono.png").convert("RGBA")
px = ic.load()
suyo = lambda p: p[3] and ((p[0] > 130 and p[1] < 75 and p[2] < 95 and p[0] - p[1] > 90) or (p[0] > 215 and p[1] > 140))
libre = {(x, y) for x in range(ic.width) for y in range(ic.height) if suyo(px[x, y])}
mask = Image.new("L", ic.size, 0)
while libre:
    pila, mancha = [libre.pop()], []
    while pila:
        x, y = pila.pop()
        mancha.append((x, y))
        for v in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
            if v in libre:
                libre.remove(v)
                pila.append(v)
    if len(mancha) > 900:
        for p in mancha:
            mask.putpixel(p, 255)
mask = mask.filter(ImageFilter.MaxFilter(3)).filter(ImageFilter.GaussianBlur(0.7))
ic.putalpha(mask)
hat = ic.crop(mask.getbbox())
w = 330
hat = hat.resize((w, hat.height * w // hat.width), Image.LANCZOS)
im.alpha_composite(hat, ((W - w) // 2, int(H * 0.60) - hat.height // 2 - 8))
im.convert("RGB").save(AQUI / "lateral.png")
