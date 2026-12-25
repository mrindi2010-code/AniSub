# Fondos originales: valle, nubes, ramas y bosque. Van del carmesi al dorado, como cielo.jpg: la app
# los tiñe con los colores de cada plantilla. Uso: python fondos.py <carpeta arte> [nombre]
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter
OUT = sys.argv[1]; ONLY = sys.argv[2:] ; W, H = 2200, 900
Y, X = np.mgrid[0:H, 0:W]; u, v = X / W, Y / H
hexc = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)]) / 255
def noise(fx, fy, seed):
    g = np.random.default_rng(seed).random((fy + 3, fx + 3)); y = np.linspace(0, fy, H, endpoint=False); x = np.linspace(0, fx, W, endpoint=False)
    yi, xi = y.astype(int), x.astype(int); s = lambda t: t * t * t * (t * (t * 6 - 15) + 10); yf, xf = s(y - yi)[:, None], s(x - xi)[None]
    return (g[yi][:, xi] * (1 - xf) + g[yi][:, xi + 1] * xf) * (1 - yf) + (g[yi + 1][:, xi] * (1 - xf) + g[yi + 1][:, xi + 1] * xf) * yf
def fbm(fx, fy, seed, o=6):
    t, amp = np.zeros((H, W)), .5
    for k in range(o): t += amp * noise(fx * 2 ** k, fy * 2 ** k, seed + k); amp *= .52
    return t / t.max()
def ramp(t, stops):
    t = np.clip(t, 0, 1); out = np.zeros(t.shape + (3,))
    for (a, ca), (b, cb) in zip(stops, stops[1:]):
        m = (t >= a) & (t <= b); k = ((t - a) / (b - a))[..., None]; k = k * k * (3 - 2 * k); out = np.where(m[..., None], hexc(ca) * (1 - k) + hexc(cb) * k, out)
    return out
def over(img, color, mask): return img * (1 - mask[..., None]) + (hexc(color) if isinstance(color, str) else color) * mask[..., None]
def blur(a, r): return np.array(Image.fromarray((np.clip(a, 0, 1) * 255).astype('uint8')).filter(ImageFilter.GaussianBlur(r)), float) / 255
def disc(cx, cy, r): return np.clip((r - np.hypot((u - cx) * W, (v - cy) * H)) / 1.5, 0, 1)
def glow(cx, cy, r): return np.exp(-(np.hypot((u - cx) * W, (v - cy) * H) / r) ** 2)
def stars(seed, n, low):
    r = np.random.default_rng(seed); s = np.zeros((H, W))
    for _ in range(n): s[int(r.random() ** 1.3 * H * low), int(r.random() * W)] = .25 + r.random() ** 3
    return blur(s, .8) * 5
def layer(draw, soft=0):
    l = Image.new('RGBA', (W * 2, H * 2), (0, 0, 0, 0)); draw(ImageDraw.Draw(l)); l = l.resize((W, H), Image.LANCZOS)
    return l.filter(ImageFilter.GaussianBlur(soft)) if soft else l
def ridge(seed, base, amp, rough):
    r = np.random.default_rng(seed); x = np.arange(W); y = np.zeros(W)
    for k in range(1, 8):
        # Frecuencias que no encajan entre si y una altura que varia: ninguna cima se repite.
        f = rough * 1.83 ** k * r.uniform(.8, 1.25); high = .35 + 1.3 * np.interp(x / W * 5, range(7), r.random(7))
        y += (1 - np.abs(((x / W * f + r.random()) % 1) * 2 - 1)) * high * amp / 1.75 ** k
    return base - y
def save(img, name):
    img = (img if isinstance(img, Image.Image) else Image.fromarray((np.clip(img, 0, 1) * 255).astype('uint8'))).convert('RGB'); img.save(f'{OUT}/{name}.jpg', quality=85, optimize=True)

def valle():
    s = ramp(v, [(0, '#0a0608'), (.4, '#1d0c13'), (.75, '#511a26'), (1, '#8a3036')])
    band = np.exp(-(((v - .28) - (u - .5) * .35) / .16) ** 2) * fbm(5, 4, 3); s += band[..., None] * hexc('#b04a4a') * .42
    s += (stars(5, 900, .85) * (.5 + band))[..., None] * hexc('#ffe6c8')
    s += glow(.70, .27, 330)[..., None] * hexc('#ffb070') * .34 + glow(.70, .27, 130)[..., None] * hexc('#ffd9a0') * .30
    s = over(s, hexc('#ffe9c4') * (.90 + .14 * (fbm(26, 11, 8)[..., None] - .5)), disc(.70, .27, 74))
    for seed, base, amp, col, top in ((11, 690, 250, '#5c2230', '#a8504a'), (23, 745, 190, '#3d1520', '#6e2c34'), (37, 800, 130, '#240d15', '#421822')):
        y = ridge(seed, base, amp, 2.2)[None]; m = np.clip((Y - y) / 1.5, 0, 1); lit = np.exp(-(Y - y) / 46) * (Y > y)
        s = over(s, hexc(col) * (1 - lit[..., None] * .75) + hexc(top) * lit[..., None] * .75, m)
        s = over(s, '#7a2c36', np.exp(-((Y - base - 24) / 34) ** 2) * .22)
    y = 832 + 14 * np.sin(X / 260) + 7 * np.sin(X / 90 + 1); s = over(s, '#12070b', np.clip((Y - y) / 2, 0, 1)); im = Image.fromarray((np.clip(s, 0, 1) * 255).astype('uint8')).convert('RGBA')
    r = np.random.default_rng(4)
    def meadow(d):
        for _ in range(1500):
            x = r.random() * W; b = 838 + 14 * np.sin(x / 260) + 7 * np.sin(x / 90 + 1) + r.random() * 64; h = r.uniform(12, 38); d.line([(x * 2, b * 2), ((x + r.normal(0, 7)) * 2, (b - h) * 2)], fill=(24, 9, 14, 255), width=3)
        for _ in range(230):
            x = r.random() * W; b = 826 + 14 * np.sin(x / 260) + r.random() * 60; q = r.uniform(2.2, 5); d.ellipse([(x - q) * 2, (b - q) * 2, (x + q) * 2, (b + q) * 2], fill=(255, int(r.uniform(150, 215)), 120, int(r.uniform(120, 235))))
    l = layer(meadow); im.alpha_composite(l.filter(ImageFilter.GaussianBlur(5))); im.alpha_composite(l); save(im, 'valle')

def nubes():
    s = ramp(v, [(0, '#12080b'), (.35, '#43111d'), (.66, '#a52e30'), (.85, '#ee8748'), (1, '#f5b063')])
    cx, cy = .69, .70; a = np.arctan2((v - cy) * H, (u - cx) * W); d = np.hypot((u - cx) * W, (v - cy) * H)
    rays = (np.clip(np.sin(a * 11 + .6) * .5 + np.sin(a * 23 + 2) * .3 + .25, 0, 1)) * np.exp(-(d / 900) ** 2) * (v < cy + .1); s += rays[..., None] * hexc('#ffa860') * .30
    s += np.exp(-(d / 180) ** 2)[..., None] * hexc('#ffe9b8') * .85 + np.exp(-(d / 520) ** 2)[..., None] * hexc('#ff9c52') * .45
    s += stars(9, 240, .35)[..., None] * hexc('#ffe6c8')
    for k, (seed, base, amp, fx, dark, lit) in enumerate(((3, .60, .10, 5, '#8c2a30', '#ffbe78'), (17, .72, .12, 6, '#6a1c28', '#ff9c5c'), (29, .84, .13, 5, '#43111d', '#dd6242'), (41, .97, .13, 4, '#22090f', '#8c2f30'))):
        n = fbm(fx, 5, seed); edge = base - amp * (np.abs(fbm(fx * 2, 1, seed + 50, 5) - .5) * 2.4 + .1); m = np.clip((v - edge) / .012 + (n - .55) * 5, 0, 1)
        up = np.clip((n - np.roll(n, -14, 0)) * 11 + .30, 0, 1) * np.exp(-np.clip(v - edge, 0, 1) / .11) * (.35 + .65 * np.exp(-(d / 950) ** 2))
        s = over(s, hexc(dark) * (1 - up[..., None]) + hexc(lit) * up[..., None], blur(m, 1.5))
    save(np.clip(s, 0, 1) ** .97, 'nubes')

def ramas():
    s = ramp(v, [(0, '#12080c'), (.45, '#37101d'), (.8, '#7c2835'), (1, '#b4504a')]); s += (fbm(4, 5, 12)[..., None] - .45) * hexc('#8c3038') * .30
    s += glow(.66, .42, 460)[..., None] * hexc('#ff9a6a') * .34; s = over(s, hexc('#ffdcb8') * (.92 + .10 * (fbm(18, 8, 8)[..., None] - .5)), disc(.66, .42, 172) * .92)
    for seed, base, amp, col in ((5, 800, 95, '#5a1c28'), (8, 850, 70, '#2c0e16')): s = over(s, col, np.clip((Y - blur(np.tile(ridge(seed, base, amp, 1.2)[None] / H, (4, 1)), 9)[0][None] * H) / 2, 0, 1))
    im = Image.fromarray((np.clip(s, 0, 1) * 255).astype('uint8')).convert('RGBA'); r = np.random.default_rng(21); wood, tips = [], []
    def grow(x, y, a, l, w, n):
        for _ in range(4):
            x2, y2 = x + np.cos(a) * l / 4, y + np.sin(a) * l / 4; wood.append((x, y, x2, y2, w)); x, y, a, w = x2, y2, a + r.normal(0, .16), w * .93
        if n < 4: tips.append((x, y, n))
        if n == 0: return
        for s_ in (-1, 1): grow(x, y, a + s_ * r.uniform(.25, .62), l * r.uniform(.66, .84), w * .68, n - 1)
    grow(-60, 120, .22, 330, 34, 6); grow(2260, -10, 2.75, 330, 32, 6); grow(-40, 640, -.35, 190, 18, 5)
    def branches(d): [d.line([(a * 2, b * 2), (c * 2, e * 2)], fill=(20, 8, 12, 255), width=max(2, int(w * 2))) or d.ellipse([(c * 2 - w), (e * 2 - w), (c * 2 + w), (e * 2 + w)], fill=(20, 8, 12, 255)) for a, b, c, e, w in wood]
    def flowers(q0, q1, n, light):
        def f(d):
            for x, y, _ in tips:
                for _ in range(n):
                    a, b, q = x + r.normal(0, 24), y + r.normal(0, 18), r.uniform(q0, q1); g = int(r.uniform(*light)); [d.ellipse([(a + np.cos(t) * q - q * .8) * 2, (b + np.sin(t) * q - q * .8) * 2, (a + np.cos(t) * q + q * .8) * 2, (b + np.sin(t) * q + q * .8) * 2], fill=(min(255, g + 78), g, int(g * .92), 245)) for t in np.arange(5) * 1.2566 + r.random() * 6]
        return f
    im.alpha_composite(layer(flowers(5, 9, 3, (70, 100)))); im.alpha_composite(layer(branches)); im.alpha_composite(layer(flowers(3.5, 7.5, 5, (120, 188))))
    def fall(d):
        for _ in range(210):
            x, y, q, t = r.random() * W, r.random() * H, r.uniform(2.5, 7), r.random() * 6; d.polygon([((x + np.cos(t + k) * q * m) * 2, (y + np.sin(t + k) * q * m) * 2) for k, m in ((0, 1.5), (1, .8), (2.4, .7), (3.14, 1.1), (3.9, .7), (5.3, .8))], fill=(255, int(r.uniform(150, 205)), 165, int(r.uniform(110, 235))))
    im.alpha_composite(layer(fall)); save(im, 'ramas')

def bosque():
    s = ramp(v, [(0, '#160a0e'), (.45, '#5c1f28'), (.72, '#b45a3c'), (1, '#4a1822')]); s += glow(.66, .44, 420)[..., None] * hexc('#ffcf86') * .75; s = blur3(s, 3)
    r = np.random.default_rng(6)
    for k, (n, w0, w1, col, mist) in enumerate(((60, 9, 20, '#8a3c34', .50), (34, 18, 36, '#5a2028', .38), (20, 34, 62, '#34101a', .26), (9, 70, 118, '#13070b', 0))):
        m = np.zeros((H, W))
        for i in range(n):
            x0 = (i + r.uniform(.1, .9)) / n * (W + 200) - 100
            if k == 3 and abs(x0 / W - .66) < .13: continue
            w = r.uniform(w0, w1); lean = r.normal(0, 26); xs = x0 + lean * v + 5 * np.sin(Y / 130 + i); half = w / 2 * (1 + .55 * np.clip((v - .86) / .14, 0, 1) ** 2); m = np.maximum(m, np.clip((half - np.abs(X - xs)) / 1.4, 0, 1))
        leaves = np.clip((fbm(9 + 4 * k, 5 + 2 * k, 60 + k) + (.30 - v) * 1.15 - .52) / .06, 0, 1) if k else 0; s = over(s, col, np.maximum(m, leaves))
        ground = 760 + 34 * k + 16 * np.sin(X / (210 - 30 * k) + k); s = over(s, col, np.clip((Y - ground) / 3, 0, 1))
        if mist: s = over(s, '#d8794c', np.exp(-((v - .80) / .12) ** 2) * mist * fbm(4, 3, 80 + k))
    a = np.arctan2((v + .25) * H, (u - .72) * W); ray = np.clip(np.sin(a * 34) * .6 + np.sin(a * 57 + 1) * .4, 0, 1) * np.exp(-((a - 1.72) / .42) ** 2) * np.clip(1.15 - v, 0, 1); s += blur(ray, 5)[..., None] * hexc('#ffc880') * .24
    im = Image.fromarray((np.clip(s, 0, 1) * 255).astype('uint8')).convert('RGBA')
    def flies(d):
        for _ in range(170): x, y, q = r.random() * W, H * (.35 + .62 * r.random()), r.uniform(1.4, 4.2); d.ellipse([(x - q) * 2, (y - q) * 2, (x + q) * 2, (y + q) * 2], fill=(255, 224, 140, int(r.uniform(120, 255))))
    l = layer(flies); im.alpha_composite(l.filter(ImageFilter.GaussianBlur(6))); im.alpha_composite(l); save(im, 'bosque')
def blur3(s, r): return np.dstack([blur(s[..., i], r) for i in range(3)])
for f in (valle, nubes, ramas, bosque):
    if not ONLY or f.__name__ in ONLY: f(); print(f.__name__)
