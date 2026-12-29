import ctypes, subprocess, time, pathlib
from ctypes import wintypes
from PIL import ImageGrab
u, d = ctypes.windll.user32, ctypes.windll.dwmapi
u.SetProcessDPIAware()
exe = str(next(pathlib.Path('hecho').glob('*.exe')).resolve())
def ventanas():
    out = []
    def f(h, _):
        r = wintypes.RECT(); d.DwmGetWindowAttribute(h, 9, ctypes.byref(r), 16)
        c = ctypes.create_unicode_buffer(80); u.GetClassNameW(h, c, 80)
        if u.IsWindowVisible(h) and r.right - r.left > 250 and c.value in ('TWizardForm','TSelectLanguageForm','TSetupForm','TUninstallProgressForm','#32770','TForm'):
            out.append((h, c.value, (r.left, r.top, r.right, r.bottom)))
        return True
    u.EnumWindows(ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)(f), 0)
    return out
def espera(n=60):
    for _ in range(n):
        v = ventanas()
        if v: time.sleep(1); return ventanas()
        time.sleep(.5)
    return []
def tecla(k):
    u.keybd_event(k, 0, 0, 0); time.sleep(.05); u.keybd_event(k, 0, 2, 0); time.sleep(1.3)
def foto(nombre):
    v = espera(20)
    if not v: print('sin ventana en', nombre); return
    h, c, r = v[0]; u.SetForegroundWindow(h); time.sleep(.4)
    p = pathlib.Path('fotos')/nombre; p.parent.mkdir(parents=True, exist_ok=True)
    ImageGrab.grab(r).save(p.with_suffix('.png')); print(nombre, c, r)
subprocess.Popen([exe]); foto('asistente/idiomas'); subprocess.run(['taskkill','/f','/im','AniSub-Setup*'], capture_output=True); time.sleep(1)
for l in ('en', 'es', 'de', 'ar'):
    subprocess.Popen([exe, '/LANG=' + l]); time.sleep(6)
    for k in range(5):
        foto(f'asistente/{l}{k}'); tecla(0x0D)
        if k == 3: time.sleep(1)
        if k == 4: break
    subprocess.run(['taskkill','/f','/im','AniSub-Setup*'], capture_output=True); time.sleep(1.5)
un = pathlib.Path.home()/'AppData/Local/Programs/AniSub/unins000.exe'
subprocess.Popen([str(un)]); time.sleep(4); foto('asistente/quitar')
