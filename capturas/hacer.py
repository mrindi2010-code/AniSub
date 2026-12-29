"""Saca las imágenes de los README: abre AniSub en cada idioma y recorre sus secciones.

    python capturas/hacer.py dist/AniSub.exe <carpeta> [en,es]     (solo en Windows; hace falta pillow)

Usa una carpeta de datos propia, episodios inventados y un Ollama de mentira que solo dice qué
modelos tiene. También sirve de prueba: falla si la app no abre en algún idioma.
"""
import ctypes
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from ctypes import wintypes
from pathlib import Path

from PIL import ImageGrab

# Idioma de la app y el de los subtítulos con el que se enseña.
IDIOMAS = {"en": "es-419", "es": "es-419", "pt": "pt-BR", "fr": "fr", "de": "de", "it": "it", "ar": "ar"}
SECCIONES = ["episodios", "traducir", "revisar", "exportar", "glosario", "plantillas", "motor"]
SERIE = {"es": "La torre de cristal"}
FRASES = [
    ("Did you hear that? Something moved behind the door.", "¿Escuchaste eso? Algo se movió detrás de la puerta.", "هل سمعت ذلك؟ شيء ما تحرك خلف الباب.", None, "Female"),
    ("Stay close to me, Aiko. I won't let anyone hurt you.", "Quédate cerca de mí, Aiko. No dejaré que nadie te haga daño.", "ابقي قريبة مني يا Aiko. لن أدع أحداً يؤذيك.", None, "Male"),
    ("I'm not a little girl anymore, Ren!", "¡Ya no soy una niña, Ren!", "لم أعد طفلة صغيرة يا Ren!", None, "Female"),
    ("Then stop hiding behind my back.", "Entonces deja de esconderte detrás de mí.", "إذن توقفي عن الاختباء خلفي.", None, "Male"),
    ("The tower opens only once every hundred years.", "La torre solo se abre una vez cada cien años.", "لا يفتح البرج إلا مرة كل مئة عام.", None, None),
    ("And you wait until now to tell me?!", "¿¡Y esperas hasta ahora para decírmelo!?", "وتنتظر حتى الآن لتخبرني؟!", None, "Female"),
    ("I'm so tired of running...", "Estoy tan cansada de correr...", "أنا متعبة جداً من الهرب...", "Gender", None),
    ("Then let's stop running and fight.", "Entonces dejemos de correr y luchemos.", "إذن لنتوقف عن الهرب ونقاتل.", None, "Male"),
]

user32, dwm = ctypes.windll.user32, ctypes.windll.dwmapi
user32.SetProcessDPIAware()


class Ollama(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        modelo = {"name": "translategemma:4b", "size": 3_300_000_000, "details": {"family": "gemma3", "parameter_size": "4.3B"}}
        cuerpo = json.dumps({"models": [modelo]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(cuerpo)))
        self.end_headers()
        self.wfile.write(cuerpo)

    def log_message(self, *_):
        pass


def huella(datos):
    """El nombre con que la app guarda el avance de un episodio (core/src/store.rs)."""
    h = 0xCBF29CE484222325
    for b in datos:
        h = (h ^ b) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def preparar(casa, idioma, destino):
    datos = casa / "AniSub"
    for d in ("progreso", "glosarios"):
        shutil.rmtree(datos / d, ignore_errors=True)
        (datos / d).mkdir(parents=True)
    serie = SERIE.get(idioma, "The Crystal Tower")
    glosario = datos / "glosarios" / "torre.json"
    quien = [{"name": "Aiko", "aliases": ["Ai-chan"], "gender": "mujer", "ja": "愛子"}, {"name": "Ren", "aliases": [], "gender": "hombre", "ja": "蓮"}]
    glosario.write_text(json.dumps({"title": serie, "characters": quien, "terms": [{"en": "Crystal Tower", "es": "Torre de Cristal"}]}), encoding="utf-8")
    ajustes = {"speech": idioma, "lang": destino, "model": "translategemma:4b", "glossary": str(glosario)}
    (datos / "ajustes.json").write_text(json.dumps(ajustes), encoding="utf-8")
    carpeta = casa / serie
    carpeta.mkdir(exist_ok=True)
    hora = lambda s: f"00:00:{s:02},000"
    archivos = []
    for n in range(1, 4):
        nombre = f"{serie} - 0{n}"
        texto = "".join(f"{k + 1}\n{hora(k * 5 + 5)} --> {hora(k * 5 + 8)}\n{f[0]}\n\n" for k, f in enumerate(FRASES))
        archivos.append(carpeta / f"{nombre}.srt")
        archivos[-1].write_text(texto, encoding="utf-8")
        avance = [{"line": k, "source": f[0], "target": f[2 if destino == "ar" else 1], "issue": f[3] if n == 1 else None, "edited": False, "speaker": None, "voice": f[4]} for k, f in enumerate(FRASES)]
        cola = "" if destino == "es-419" else f"-{destino}"
        clave = huella(nombre.encode() + b"".join(f[0].encode() + b"\0" for f in FRASES))
        (datos / "progreso" / f"{clave}{cola}.json").write_text(json.dumps(avance), encoding="utf-8")
    return archivos


def ventana(proceso):
    """La ventana de ese proceso, cuando ya se ve."""
    hallada = []

    def mirar(h, _):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(h, ctypes.byref(pid))
        # La app tiene además una ventana invisible, sin tamaño, para recibir avisos.
        izquierda, _, derecha, _ = marco(h)
        if pid.value == proceso.pid and user32.IsWindowVisible(h) and derecha - izquierda > 600:
            hallada.append(h)
        return True

    tipo = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    for _ in range(100):
        if proceso.poll() is not None:
            sys.exit(f"AniSub se cerró solo, con código {proceso.returncode}")
        user32.EnumWindows(tipo(mirar), 0)
        if hallada:
            user32.SetForegroundWindow(hallada[0])
            time.sleep(3)
            return hallada[0]
        time.sleep(0.2)
    sys.exit("AniSub no abrió su ventana")


def marco(h):
    """Lo que ocupa la ventana, sin su sombra."""
    r = wintypes.RECT()
    dwm.DwmGetWindowAttribute(h, 9, ctypes.byref(r), ctypes.sizeof(r))
    return r.left, r.top, r.right, r.bottom


def dentro(h):
    """La esquina de lo que dibuja la app, sin la barra de título."""
    p = wintypes.POINT(0, 0)
    user32.ClientToScreen(h, ctypes.byref(p))
    return p.x, p.y


def quieta(caja):
    """Espera a que deje de cambiar lo que se ve ahí. Sin gráfica, la app tarda en dibujar."""
    antes = None
    for _ in range(30):
        time.sleep(0.4)
        ahora = ImageGrab.grab(caja)
        if antes is not None and ahora.tobytes() == antes.tobytes():
            return ahora
        antes = ahora
    return antes


def encendida(barra):
    """Dónde empieza la pestaña abierta: es la única roja."""
    ancho, alto = barra.size
    for x in range(ancho):
        r, g, _ = barra.getpixel((x, alto // 2))
        if r > 140 and g < 80:
            return x // 6
    return None


def pulsar(x, y):
    user32.SetCursorPos(x, y)
    time.sleep(0.12)
    # Apretar y soltar. Hay que darle tiempo a verlo antes de llevarse el ratón a otro sitio.
    for boton, espera in ((2, 0.15), (4, 0.6)):
        user32.mouse_event(boton, 0, 0, 0, 0)
        time.sleep(espera)


def main():
    exe, salida = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    servidor = http.server.HTTPServer(("127.0.0.1", 11434), Ollama)
    threading.Thread(target=servidor.serve_forever, daemon=True).start()
    casa = Path(tempfile.mkdtemp(prefix="anisub_capturas_"))
    entorno = dict(os.environ, LOCALAPPDATA=str(casa))
    subprocess.run([exe, "--instalar", "ffmpeg", "--idioma", "en"], env=entorno, check=True)
    pedidos = sys.argv[3].split(",") if len(sys.argv) > 3 else list(IDIOMAS)
    for idioma in pedidos:
        destino = IDIOMAS[idioma]
        archivos = preparar(casa, idioma, destino)
        (salida / idioma).mkdir(parents=True, exist_ok=True)
        foto = lambda h, nombre: quieta(marco(h)).save(salida / idioma / f"{nombre}.png", optimize=True)

        app = subprocess.Popen([exe], env=entorno)
        foto(ventana(app), "inicio")
        app.kill()
        app.wait()

        app = subprocess.Popen([exe, *archivos], env=entorno)
        h = ventana(app)
        x, y = dentro(h)
        # La navegación mide distinto en cada idioma: se va pulsando y se guarda cada sección nueva.
        vistas = []
        for a in range(165, 960, 24):
            pulsar(x + a, y + 36)
            user32.SetCursorPos(x + 600, y + 700)
            clave = encendida(quieta((x + 150, y + 22, x + 960, y + 50)).convert("RGB"))
            if clave is not None and clave not in vistas and len(vistas) < len(SECCIONES):
                vistas.append(clave)
                # El fotograma de la vista previa llega un poco después.
                time.sleep(2)
                foto(h, SECCIONES[len(vistas) - 1])
        app.kill()
        app.wait()
        print(idioma, len(vistas), "secciones", flush=True)
        if len(vistas) != len(SECCIONES):
            sys.exit(f"En {idioma} no salieron todas las secciones")
    servidor.shutdown()
    shutil.rmtree(casa, ignore_errors=True)


main()
