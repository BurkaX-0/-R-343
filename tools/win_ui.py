#!/usr/bin/env python3
"""Arayüz turu: aynı senaryo Windows'ta kurulu uygulamada, Linux'ta tarayıcıda.

  python tools/win_ui.py win   <gr-343.exe> <klasör>   # WebView2, CDP 9222
  python tools/win_ui.py linux <adres> <klasör>        # Chrome + devserver
  python tools/win_ui.py karsilastir <a.json> <b.json>
  python tools/win_ui.py coz <günlük.txt> <klasör>     # iş günlüğünden dosyaları çıkarır

Yalnız `playwright` ve (Windows'ta) `pillow` ister. Bulgular metin olarak yazılır;
"KONTROL ... HATA" satırı varsa çıkış kodu 1'dir.
"""
import base64, gzip, io, json, math, os, re, subprocess, sys, threading, time

PORT = 9222
WAIT = r"""()=>{const a=document.querySelector('.tab-panel:not([hidden]) .plots');
return !!a&&![...a.children].some(e=>e.matches('.note')&&/…$/.test(e.textContent))&&!!a.querySelector('svg,dl,.notice,canvas')}"""
# Her hesap çağrısının girdisi ve ham yanıtı; konsola düşmeyen CSP engelleri
HOOK = r"""(()=>{if(window.__gr)return;const L=window.__gr={calls:[],csp:[],busy:0};
addEventListener('securitypolicyviolation',e=>L.csp.push(e.effectiveDirective+' '+e.blockedURI+' '+(e.sourceFile||'')));
const f=window.fetch;window.fetch=async function(u,o){const url=String(u&&u.url||u);
 let cmd=null,args=null;
 try{if(/\/api\/\w+/.test(url)){cmd=url.match(/\/api\/(\w+)/)[1];args=JSON.parse(o.body)}
 else if(/ipc.*\/call/.test(url)){const b=JSON.parse(typeof o.body==='string'?o.body:new TextDecoder().decode(o.body));cmd=b.cmd;args=b.args}}catch(e){L.calls.push({cmd:'?',err:String(e)})}
 if(!cmd)return f.apply(this,arguments);
 L.busy++;const t=performance.now();
 try{const r=await f.apply(this,arguments);const x=await r.clone().text();L.calls.push({cmd,args:JSON.stringify(args),ms:Math.round(performance.now()-t),body:x});return r}finally{L.busy--}};})()"""
EXTRACT = r"""()=>{const p=document.querySelector('.tab-panel:not([hidden])')||document.querySelector('.start');
const tx=e=>e.innerText.replace(/\s+/g,' ').trim();
const vis=e=>{const r=e.getBoundingClientRect();return r.width>0&&r.height>0&&getComputedStyle(e).visibility!=='hidden'};
const own=e=>[...e.childNodes].some(n=>n.nodeType===3&&n.data.trim());
const all=[...document.querySelectorAll('.frame *')].filter(e=>own(e)&&vis(e)&&!e.closest('option'));
const cut=[];for(const e of document.querySelectorAll('.frame *')){if(!vis(e)||!(e instanceof HTMLElement)||e.matches('.liblist .tt'))continue;const c=getComputedStyle(e);
 if(e.matches('input:not([type=file]):not([type=checkbox]):not([type=range])')&&e.scrollWidth>e.clientWidth+1)cut.push('input '+e.value);
 else if(own(e)&&e.scrollWidth>e.clientWidth+1&&c.overflowX!=='visible'&&!e.matches('select'))cut.push(e.tagName.toLowerCase()+' '+tx(e).slice(0,60));
 else if(c.overflowX==='auto'&&e.scrollWidth>e.clientWidth+1)cut.push('yatay kaydırma '+e.tagName.toLowerCase()+'.'+e.className+' +'+(e.scrollWidth-e.clientWidth));
 const r=e.getBoundingClientRect();if(own(e)&&r.right>innerWidth+1&&!e.closest('svg,.table-wrap'))cut.push('pencere dışı '+tx(e).slice(0,60));}
const pl=p.querySelector('.plots')||p;
return {title:document.querySelector('[aria-current]')?.firstChild?.data||'start',
dl:[...p.querySelectorAll('dl')].map(d=>[...d.querySelectorAll('dt,dd')].map(tx)),
tables:[...pl.querySelectorAll('table')].map(t=>[...t.rows].map(r=>[...r.cells].map(tx).join(' | '))),
notices:[...p.querySelectorAll('.error,.caution,.notice')].map(tx),bands:[...pl.querySelectorAll('.band')].map(tx),
svgtext:[...pl.querySelectorAll('svg text')].map(e=>e.textContent),
paths:[...pl.querySelectorAll('svg path,svg polyline')].map(e=>e.getAttribute('d')||e.getAttribute('points')||''),
rects:all.map(e=>{const r=e.getBoundingClientRect();return [e.tagName.toLowerCase(),tx2(e),...[r.x,r.y,r.width,r.height].map(v=>Math.round(v*10)/10)]}),
cut:[...new Set(cut)],win:[innerWidth,innerHeight,devicePixelRatio],pageScroll:[document.documentElement.scrollWidth,document.documentElement.scrollHeight],
sb:[...document.querySelectorAll('.inputs,.plots')].filter(vis).map(e=>e.offsetWidth-e.clientWidth)};
function tx2(e){return (e.textContent||'').replace(/\s+/g,' ').trim().slice(0,40)}}"""

OUT = "."
R = {"checks": [], "pages": {}, "calls": {}, "console": [], "csp": [], "info": {}, "layout": {}}


def say(*a):
    print(*a, flush=True)


def check(name, ok, detail=""):
    """ok None ise yalnız bilgi"""
    w = "BİLGİ" if ok is None else "TAMAM" if ok else "HATA"
    R["checks"].append([name, w, str(detail)])
    say(f"KONTROL {w}: {name}" + (f" -> {detail}" if detail != "" else ""))


# ---------------------------------------------------------------- Windows
if os.name == "nt":
    import ctypes as C
    from ctypes import wintypes as W

    u32, dwm = C.windll.user32, C.windll.dwmapi
    u32.SetProcessDpiAwarenessContext(C.c_void_p(-4))
    u32.SendMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, C.c_void_p]
    u32.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
    u32.SetWindowPos.argtypes = [W.HWND, W.HWND, C.c_int, C.c_int, C.c_int, C.c_int, W.UINT]
    PROC = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)

    def text_of(h):
        b = C.create_unicode_buffer(300)
        u32.GetWindowTextW(h, b, 300)
        return b.value

    def class_of(h):
        b = C.create_unicode_buffer(200)
        u32.GetClassNameW(h, b, 200)
        return b.value

    def windows(pid=None, parent=None):
        out = []

        def f(h, _):
            p = W.DWORD()
            u32.GetWindowThreadProcessId(h, C.byref(p))
            if (pid is None or p.value == pid) and (parent or u32.IsWindowVisible(h)):
                out.append(h)
            return True

        u32.EnumChildWindows(parent, PROC(f), 0) if parent else u32.EnumWindows(PROC(f), 0)
        return out

    def rect(h, client=False):
        r = W.RECT()
        (u32.GetClientRect if client else u32.GetWindowRect)(h, C.byref(r))
        return (r.left, r.top, r.right, r.bottom)

    def work_area():
        r = W.RECT()
        u32.SystemParametersInfoW(48, 0, C.byref(r), 0)
        return (r.left, r.top, r.right, r.bottom)

    def set_scale(pct):
        """Ekran ölçeğini oturumu kapatmadan değiştirir (Ayarlar penceresinin kullandığı çağrı)."""
        steps = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500]
        np, nm = C.c_uint32(), C.c_uint32()
        u32.GetDisplayConfigBufferSizes(2, C.byref(np), C.byref(nm))
        paths, modes = C.create_string_buffer(72 * np.value), C.create_string_buffer(64 * nm.value)
        e = u32.QueryDisplayConfig(2, C.byref(np), paths, C.byref(nm), modes, None)
        if e or not np.value:
            return f"QueryDisplayConfig {e}"
        src = paths.raw[:12]  # adapterId (8) + id (4)
        g = C.create_string_buffer((-3 & 0xFFFFFFFF).to_bytes(4, "little") + (32).to_bytes(4, "little") + src + bytes(12), 32)
        e = u32.DisplayConfigGetDeviceInfo(g)
        if e:
            return f"ölçek okunamadı {e}"
        lo, cur, hi = (int.from_bytes(g.raw[20 + 4 * i : 24 + 4 * i], "little", signed=True) for i in range(3))
        rel = steps.index(pct) + lo
        say(f"  ölçek: izin {steps[0]}..{steps[hi - lo]} %, şimdi {steps[cur - lo]} %")
        if rel > hi:
            return "bu çözünürlükte izin yok"
        s = C.create_string_buffer((-4 & 0xFFFFFFFF).to_bytes(4, "little") + (24).to_bytes(4, "little") + src + rel.to_bytes(4, "little", signed=True), 24)
        e = u32.DisplayConfigSetDeviceInfo(s)
        return f"ayarlanamadı {e}" if e else ""

    def system_dark(on):
        import winreg

        k = winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        winreg.SetValueEx(k, "AppsUseLightTheme", 0, winreg.REG_DWORD, 0 if on else 1)
        res = W.DWORD()
        u32.SendMessageTimeoutW(0xFFFF, 0x1A, 0, C.c_wchar_p("ImmersiveColorSet"), 2, 2000, C.byref(res))

    def grab(h=None, name=None):
        from PIL import ImageGrab

        im = ImageGrab.grab(all_screens=True) if h is None else ImageGrab.grab(rect(h))
        if name:
            b = io.BytesIO()
            im.convert("RGB").save(b, "WEBP", quality=45)
            open(os.path.join(OUT, name + ".webp"), "wb").write(b.getvalue())
        return im.convert("RGB")

    def title_tone(h):
        v = C.c_int(-1)
        hr = dwm.DwmGetWindowAttribute(W.HWND(h), 20, C.byref(v), 4)
        im = grab(h)
        px = im.getpixel((im.width // 2, 14))
        return {"koyu_bayrak": v.value if hr == 0 else f"okunamadı {hr & 0xFFFFFFFF:#x}", "piksel": px, "koyu": sum(px) < 384}


class App:
    """Windows'ta exe + CDP, Linux'ta Chrome. Kapatıp açma ikisinde de aynı kullanıcı klasörüyle."""

    def __init__(self, pw, kind, target):
        self.pw, self.win, self.target = pw, kind == "win", target
        self.proc = self.ctx = self.browser = self.pg = self.way = None

    def connect(self):
        args = f"--remote-debugging-port={PORT}"
        exe = os.environ.get("EXE2", self.target) if self.way == "exe2" else self.target
        if self.way == "kayıt":
            import winreg

            with winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments") as k:
                winreg.SetValueEx(k, os.path.basename(exe), 0, winreg.REG_SZ, args)
        self.proc = subprocess.Popen([exe], env=dict(os.environ, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=args), cwd=os.path.expanduser("~"))
        err, end = None, time.time() + 40
        while time.time() < end:
            if self.proc.poll() is not None:
                raise SystemExit(f"uygulama kapandı, çıkış kodu {self.proc.returncode}")
            try:
                self.browser = self.pw.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}")
                if self.browser.contexts and self.browser.contexts[0].pages:
                    return True
                self.browser.close()
            except Exception as e:
                err = e
            time.sleep(0.5)
        say(f"CDP '{self.way}' ile açılmadı:", str(err).splitlines()[0][:200])
        self.proc.kill()
        time.sleep(4)
        return False

    def start(self):
        t = time.time()
        if self.win:
            # Yönetici yetkili süreçte (GitHub makinesi) ortam değişkeni yok sayılabiliyor:
            # sırayla kayıt defteri ve aynı koddan, yalnız kapısı açık derlenmiş exe denenir
            for self.way in [self.way] if self.way else ["ortam", "kayıt", "exe2"]:
                if self.connect():
                    break
            else:
                raise SystemExit("CDP bağlantısı hiçbir yolla kurulamadı")
            R["info"]["cdp_yolu"] = self.way
            self.ctx = self.browser.contexts[0]
            self.pg = self.ctx.pages[0]
            # Playwright sayfaya "açık görünüm" taklidi koyar; sistem ayarı görünsün
            self.pg.emulate_media(color_scheme="null")
            self.pg.wait_for_selector(".start", timeout=60000)
        else:
            self.ctx = self.pw.chromium.launch_persistent_context(os.path.join(OUT, "profil"), executable_path="/usr/bin/google-chrome", viewport={"width": 1280, "height": 800}, color_scheme="light", ignore_default_args=["--hide-scrollbars"])
            self.pg = self.ctx.pages[0]
            self.pg.goto(self.target)
            self.pg.wait_for_selector(".start")
        R["info"].setdefault("açılış_sn", []).append(round(time.time() - t, 1))
        self.pg.on("console", lambda m: m.type in ("error", "warning") and self.log(f"{m.type}: {m.text[:400]}"))
        self.pg.on("pageerror", lambda e: self.log(f"pageerror: {str(e)[:400]}"))
        self.pg.on("requestfailed", lambda r: self.log(f"istek başarısız: {r.url[:120]} {r.failure}"))
        self.cdp = self.ctx.new_cdp_session(self.pg)
        # Bağlanmadan önce yazılmış kayıtlar da gelsin
        self.cdp.on("Log.entryAdded", lambda e: e["entry"]["level"] in ("error", "warning") and self.log(f"log {e['entry']['source']}: {e['entry']['text'][:300]} {e['entry'].get('url', '')[:100]}"))
        self.cdp.send("Log.enable")
        self.pg.add_init_script(HOOK)
        self.pg.wait_for_timeout(300)
        return self.pg

    def log(self, s):
        if s not in R["console"]:
            R["console"].append(s)
            say("KONSOL", s)

    def hwnd(self):
        h = [h for h in windows(self.proc.pid) if text_of(h)]
        return max(h, key=lambda h: rect(h)[2] - rect(h)[0])

    def stop(self, hard=False):
        if not self.win:
            # Sekme kapanışı: sayfanın kapanış olayları çalışsın
            self.pg.close(run_before_unload=True)
            time.sleep(1)
            self.ctx.close()
            return
        if hard:
            self.proc.kill()
        else:
            u32.PostMessageW(self.hwnd(), 0x10, 0, 0)  # WM_CLOSE: çarpı düğmesi
        try:
            self.proc.wait(20)
        except subprocess.TimeoutExpired:
            check("pencere kapanınca süreç biter", False)
            self.proc.kill()
        try:
            self.browser.close()
        except Exception:
            pass
        time.sleep(3)


class Tour:
    def __init__(self, app):
        self.app = app

    @property
    def pg(self):
        return self.app.pg

    def ms(self, n):
        self.pg.wait_for_timeout(n)

    def reload(self):
        self.pg.reload()
        self.pg.wait_for_selector(".frame")
        self.ms(500)

    def shot(self, name):
        try:
            d = self.app.cdp.send("Page.captureScreenshot", {"format": "webp", "quality": 45})["data"]
            open(os.path.join(OUT, name + ".webp"), "wb").write(base64.b64decode(d))
        except Exception as e:
            say("görüntü alınamadı", name, str(e)[:150])

    def settle(self):
        """Hesap yok ve görünen metin 1 sn değişmiyor"""
        self.ms(500)
        self.pg.wait_for_function(WAIT, timeout=240000)
        prev, same, t = None, 0, time.time()
        while same < 3 and time.time() - t < 240:
            self.ms(400)
            s = self.pg.evaluate("()=>(window.__gr?window.__gr.busy:0)+'|'+document.querySelector('.tab-panel:not([hidden])').textContent")
            same = same + 1 if s == prev and s.startswith("0|") else 0
            prev = s

    def tab(self, i):
        self.pg.locator(".tab > button:first-of-type").nth(i).click()
        self.settle()

    def key(self, k):
        self.pg.locator(f'.tab-panel[data-key="{k}"]').wait_for(state="attached")
        keys = self.pg.evaluate("[...document.querySelectorAll('.tab-panel')].map(e=>e.dataset.key)")
        self.tab(keys.index(k))

    def keys(self):
        return self.pg.evaluate("[...document.querySelectorAll('.tab-panel')].map(e=>e.dataset.key)")

    def example(self, i):
        if self.pg.locator("header button").count():
            self.home()
        self.pg.locator(".recent").nth(1).locator(".open").nth(i).click()
        self.ms(300)

    def home(self):
        self.pg.locator("header button").first.click()
        self.pg.wait_for_selector(".start")

    def drain(self):
        d = self.pg.evaluate("()=>{const g=window.__gr;if(!g)return null;const r={calls:g.calls,csp:g.csp};g.calls=[];g.csp=[];return r}")
        if d is None:
            return []
        for c in d["csp"]:
            if c not in R["csp"]:
                R["csp"].append(c)
                say("CSP", c)
        return d["calls"]

    def take(self, name):
        x = self.pg.evaluate(EXTRACT)
        calls = self.drain()
        x["calls"] = []
        for c in calls:
            if c["cmd"] == "?":
                say("çağrı çözülemedi", c)
                continue
            k = c["cmd"] + " " + c["args"]
            x["calls"].append([c["cmd"], c["ms"]])
            if k not in R["calls"]:
                R["calls"][k] = digest(c["body"])
        R["pages"][name] = x
        big = ["  ".join(f"{a}={b}" for a, b in zip(d[::2], d[1::2])) for d in x["dl"]]
        say("SAYFA", json.dumps({"sayfa": name, "sonuç": big, "tablo_satırı": [len(t) for t in x["tables"]], "uyarı": x["notices"], "kesik": x["cut"][:12], "çağrı": x["calls"], "pencere": x["win"]}, ensure_ascii=False))
        return x

    def fonts(self):
        """Çizimde gerçekten kullanılan yazı tipleri"""
        c, out = self.app.cdp, {}
        c.send("DOM.enable"), c.send("CSS.enable")
        stack = [c.send("DOM.getDocument", {"depth": -1})["root"]]
        while stack:
            n = stack.pop()
            kids = n.get("children", [])
            stack += kids
            if n["nodeName"] in ("SCRIPT", "STYLE", "TITLE", "HEAD", "OPTION"):
                continue
            tx = "".join(k.get("nodeValue", "") for k in kids if k["nodeType"] == 3).strip()
            if not tx:
                continue
            try:
                fs = c.send("CSS.getPlatformFontsForNode", {"nodeId": n["nodeId"]})["fonts"]
            except Exception:
                continue
            for f in fs:
                o = out.setdefault(f"{f['familyName']}{' (gömülü)' if f['isCustomFont'] else ' (sistem)'}", [0, []])
                o[0] += int(f["glyphCount"])
                if not f["isCustomFont"] and len(o[1]) < 8 and tx[:50] not in o[1]:
                    o[1].append(tx[:50])
        return out

    def metrics(self, w, h, dpr):
        self.app.cdp.send("Emulation.setDeviceMetricsOverride", {"width": w, "height": h, "deviceScaleFactor": dpr, "mobile": False})
        self.ms(400)

    def metrics_off(self):
        self.app.cdp.send("Emulation.clearDeviceMetricsOverride")
        self.ms(300)

    def setting(self, lang=None, theme=None, units=None):
        self.pg.click(".status-btn")
        s = self.pg.locator(".settings select")
        for i, v in enumerate((lang, theme, units)):
            if v:
                s.nth(i).select_option(v)
        self.ms(300)
        self.pg.keyboard.press("Escape")
        self.ms(200)
        check("ayarlar Esc ile kapanır, odak düğmeye döner", self.pg.locator(".settings").count() == 0 and self.pg.evaluate("document.activeElement.className") == "status-btn")


def digest(body):
    """Yanıttaki sayılar (sırayla) ve sayı dışı içeriğin özeti"""
    import hashlib

    try:
        v = json.loads(body)
    except ValueError:
        return {"metin": body[:300]}
    nums, rest = [], []

    def walk(x, p):
        if isinstance(x, bool) or x is None or isinstance(x, str):
            rest.append(f"{p}={x}")
        elif isinstance(x, (int, float)):
            nums.append(x)
        elif isinstance(x, list):
            rest.append(f"{p}[{len(x)}]")
            for y in x:
                walk(y, p + "[]")
        else:
            for k in sorted(x):
                walk(x[k], f"{p}.{k}")

    walk(v, "")
    # Uzun alanlarda günlüğü şişirmeyecek kadar örnek; bit bit eşitliği özet söyler
    step = max(1, math.ceil(len(nums) / 1500))
    return {
        "n": len(nums),
        "sha": hashlib.sha256(json.dumps(nums).encode()).hexdigest()[:16],
        "yapı": hashlib.sha256("\n".join(rest).encode()).hexdigest()[:16],
        "adım": step,
        "s": [float(f"{x:.13g}") for x in nums[::step]],
        "hata": v.get("error") if isinstance(v, dict) else None,
    }


NAMES = ["trainer", "quad", "vtol"]


def run(app):
    T = Tour(app)
    pg = app.start()
    R["info"].update(ua=pg.evaluate("navigator.userAgent"), url=pg.url, pencere=pg.evaluate("[innerWidth,innerHeight,devicePixelRatio,screen.width,screen.height]"))
    say("BİLGİ", json.dumps(R["info"], ensure_ascii=False))
    if app.win:
        h = app.hwnd()
        cr = rect(h, True)
        check("ilk açılış penceresi 1280x800", cr[2:] == (1280, 800), f"içerik {cr[2:]}, çerçeve {rect(h)}, çalışma alanı {work_area()}, başlık '{text_of(h)}'")
        grab(None, "w-masaustu-ilk")
    check("ilk açılış İngilizce, açık görünüm, son proje yok", pg.evaluate("document.documentElement.lang+document.documentElement.dataset.theme") == "enlight" and pg.locator(".recent").first.locator("li").count() == 0)
    T.reload()  # dinleyiciler bağlıyken baştan yüklenir
    check("yazı tipi yüklendi", pg.evaluate("document.fonts.ready.then(()=>[...document.fonts].map(f=>f.family+':'+f.status).join())"), pg.evaluate("[...document.fonts].map(f=>f.family+':'+f.status).join()"))
    T.take("start")
    R["info"]["font_start"] = T.fonts()
    T.shot("start")

    # 1) Üç örnek, her sayfa
    for i, nm in enumerate(NAMES):
        T.example(i)
        for j, k in enumerate(T.keys()):
            T.tab(j)
            x = T.take(f"{nm}/{k}")
            T.shot(f"{nm}-{k}")
            f = T.fonts()
            for a, (n, ex) in f.items():
                o = R["info"].setdefault("fontlar", {}).setdefault(a, [0, []])
                o[0] += n
                o[1] = (o[1] + [e for e in ex if e not in o[1]])[:25]
        R["pages"][f"{nm}/menü"] = {"menü": pg.locator(".tab").all_inner_texts()}
        say("MENÜ", nm, [m.replace("\n", " | ") for m in pg.locator(".tab").all_inner_texts()])
    say("YAZI TİPLERİ", json.dumps(R["info"]["fontlar"], ensure_ascii=False))

    for step in (settings, errors, layout) + ((native,) if app.win else ()) + (persist,):
        t = time.time()
        # Bir adımın takılması sonrakileri engellemesin: Windows turu pahalı
        try:
            step(app, T)
        except Exception as e:
            import traceback

            say(traceback.format_exc()[-1500:])
            check(f"{step.__name__} adımı sonuna kadar çalıştı", False, repr(e)[:300])
            try:
                T.shot(f"cokme-{step.__name__}")
                if app.win:
                    grab(None, f"w-cokme-{step.__name__}")
                T.metrics_off()
                T.reload()
            except Exception:
                app.stop(hard=True)
                app.start()
                T.reload()
        say(f"ADIM {step.__name__}: {time.time() - t:.0f} sn")
    pg = app.pg
    # CSP gerçekten çalışıyor mu (beklenen engeller, bu yüzden en sonda)
    if app.win:
        v = pg.evaluate("""async()=>{const o=[];addEventListener('securitypolicyviolation',e=>o.push(e.effectiveDirective));
          let n='açık';try{await fetch('https://example.com/')}catch{n='engelli'}const e=await new Promise(r=>setTimeout(()=>{try{(0,eval)('1');r('açık')}catch{r('engelli')}}));
          const s=document.createElement('script');s.textContent='window.__x=1';document.head.append(s);
          await new Promise(r=>setTimeout(r,300));return {ağ:n,eval:e,satıriçi:window.__x?'açık':'engelli',olay:o}}""")
        check("CSP dış ağı, eval'i ve satır içi betiği engeller (deneme için bilerek yapıldı)", v["ağ"] == v["satıriçi"] == v["eval"] == "engelli", v)


def settings(app, T):
    pg = app.pg
    T.example(0)
    T.key("navPropulsion")
    si = pg.evaluate(EXTRACT)["dl"]
    T.setting(lang="tr")
    check("Türkçe", pg.evaluate("document.documentElement.lang") == "tr", pg.locator("nav").inner_text().replace("\n", " "))
    for k in T.keys():
        T.key(k)
        T.take(f"trainer-tr/{k}")
    T.shot("tr-gorev")
    T.setting(units="us")
    for k in ("navPlane", "navPropulsion", "navPerformance", "navMission"):
        T.key(k)
        T.take(f"trainer-tr-us/{k}")
    T.shot("tr-us-gorev")
    T.setting(units="si", lang="en")
    T.key("navPropulsion")
    check("birim gidiş dönüşü sonucu değiştirmez", pg.evaluate(EXTRACT)["dl"] == si)
    tone = lambda: pg.evaluate("[document.documentElement.dataset.theme,getComputedStyle(document.body).backgroundColor]")
    if app.win:
        u32.SetForegroundWindow(app.hwnd())
        say("başlık açık:", title_tone(app.hwnd()), tone())
    T.setting(theme="dark")
    T.ms(800)
    check("koyu görünüm sayfada", tone()[0] == "dark", tone())
    if app.win:
        v = title_tone(app.hwnd())
        check("koyu görünüm pencere başlığında", v["koyu"], v)
        grab(app.hwnd(), "w-koyu-pencere")
    for k in T.keys():
        T.key(k)
        T.shot(f"koyu-{k}")
        low = pg.evaluate(CONTRAST)
        if low:
            say("KONTRAST (koyu)", k, json.dumps(low, ensure_ascii=False))
        R["info"].setdefault("kontrast", {})[k] = low
    T.setting(theme="system")
    if app.win:
        for dark in (True, False):
            system_dark(dark)
            T.ms(5000)
            v, s = title_tone(app.hwnd()), tone()
            check(f"sistem {'koyu' if dark else 'açık'}: sayfa ve başlık uyar", (s[0] == "dark") == dark == v["koyu"], (s, v))
    else:
        for c in ("dark", "light"):
            pg.emulate_media(color_scheme=c)
            T.ms(300)
            check(f"sistem {c}: sayfa uyar", tone()[0] == c, tone())
    T.setting(theme="light")
    T.ms(500)
    if app.win:
        v = title_tone(app.hwnd())
        check("açık görünüme dönünce başlık açık", not v["koyu"], v)


CONTRAST = r"""()=>{const px=s=>{const m=s.match(/[\d.]+/g).map(Number);return m.length>3?m:[...m,1]};
const L=c=>{const f=v=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4};return .2126*f(c[0])+.7152*f(c[1])+.0722*f(c[2])};
const out=new Set();for(const e of document.querySelectorAll('.frame *')){const r=e.getBoundingClientRect();if(!r.width||e.closest('svg,option,:disabled')||![...e.childNodes].some(n=>n.nodeType===3&&n.data.trim()))continue;
let b=null;for(let p=e;p;p=p.parentElement){const c=px(getComputedStyle(p).backgroundColor);if(c[3]>.99){b=c;break}}if(!b)continue;
const a=L(px(getComputedStyle(e).color)),z=L(b),k=(Math.max(a,z)+.05)/(Math.min(a,z)+.05);if(k<4.5)out.add(k.toFixed(2)+' '+e.textContent.trim().slice(0,40))}return [...out].slice(0,10)}"""


def errors(app, T):
    pg = app.pg
    vis = lambda: [x.replace("\n", " ") for x in pg.locator(".tab-panel:not([hidden])").locator(".notice,.error").all_inner_texts()]
    T.example(0)
    T.key("navPropulsion")
    inp = pg.locator(".tab-panel:not([hidden]) .inputs input[inputmode=decimal]")
    first = inp.nth(0).input_value()
    for v in ("abc", "", "-5", "1e9", "99999", "11,5"):
        inp.nth(0).fill(v)
        T.ms(700)
        T.settle()
        say("HATA DURUMU itki ilk alan", repr(v), vis(), "menü:", pg.locator("[aria-current] small").inner_text())
        R["pages"][f"hata/itki {v!r}"] = {"notices": vis()}
    inp.nth(0).fill("abc")
    T.ms(600)
    T.key("navPerformance")
    n = vis()
    b = pg.locator(".tab-panel:not([hidden]) .notice button")
    if b.count():
        b.first.click()
        T.ms(500)
    check("performans sayfası hatayı söyler ve alana götürür", bool(n) and pg.evaluate("document.activeElement.value") == "abc", n)
    T.shot("hata-itki")
    inp.nth(0).fill(first)
    T.ms(600)
    T.settle()
    check("düzeltince hata kalkar", not vis(), vis())
    T.key("airfoil")
    dat = pg.locator(".tab-panel:not([hidden]) .inputs input[type=file]").first
    for nm, buf in {"bos.dat": b"", "yazi.dat": b"merhaba\nbu profil degil\n", "ikili.dat": bytes(range(256)) * 9, "kisa.dat": b"x\n1 0\n0 0\n1 0\n"}.items():
        dat.set_input_files({"name": nm, "mimeType": "text/plain", "buffer": buf})
        T.ms(700)
        T.settle()
        check(f"bozuk profil dosyası ({nm}) uyarı verir", bool(vis()), vis())
    pg.locator(".tab-panel:not([hidden]) .seg").first.locator("button", has_text="NACA").click()
    nac = pg.locator(".tab-panel:not([hidden]) .inputs input[maxlength='5']")
    for v in ("24x2", "9", "99999999", "23112", "0000", "2412"):
        nac.fill(v)
        T.ms(700)
        T.settle()
        say("HATA DURUMU NACA", v, vis(), pg.locator("[aria-current] small").inner_text())
        R["pages"][f"hata/naca {v}"] = {"notices": vis()}
    T.home()
    files = {"bozuk.gr343": b"zzz", "bos.gr343": b"", "baska.json": b'{"a":1}', "ikili.gr343": bytes(range(256)) * 20}
    for nm, buf in files.items():
        pg.locator("input[type=file]").set_input_files({"name": nm, "mimeType": "application/octet-stream", "buffer": buf})
        T.ms(300)
        check(f"bozuk proje dosyası ({nm}) uyarı verir", pg.locator(".notice").count() == 1, pg.locator(".notice").all_inner_texts())
    bad = {"format": "GR-343 project", "version": 1, "name": "Çok garip <b>ğüşıöç</b> Ω", "vehicle": "fixed", "fields": {"wing.rows": "x", "fwd.prop": 5, "fwd.motor": None, "airfoil.source": "yok", "plane.massText": {}}}
    pg.locator("input[type=file]").set_input_files({"name": "ğüş.gr343", "mimeType": "application/json", "buffer": json.dumps(bad).encode()})
    T.ms(500)
    for k in T.keys():
        T.key(k)
    check("yanlış türde alan taşıyan dosya çökertmez", pg.locator(".module").count() == 1, vis())
    T.home()
    T.drain()


def layout(app, T):
    """Ölçek ve küçük pencere, iki sistemde aynı ölçülerle (CDP ile)"""
    pg = app.pg
    for lang in ("en", "tr"):
        T.setting(lang=lang)
        for ex in (1, 2):
            T.example(ex)
            for k in T.keys():
                T.key(k)
            for w, h, d in ((1280, 800, 1.25), (1280, 720, 1.5), (960, 600, 1), (960, 600, 1.5)):
                T.metrics(w, h, d)
                for k in T.keys():
                    T.key(k)
                    x = pg.evaluate(EXTRACT)
                    nm = f"{lang}/{NAMES[ex]}/{k}@{w}x{h}x{d}"
                    R["layout"][nm] = {a: x[a] for a in ("cut", "win", "pageScroll", "sb")}
                    over = x["pageScroll"][0] > x["win"][0] or x["pageScroll"][1] > x["win"][1] + 1
                    bad = [c for c in x["cut"] if c.startswith("pencere dışı")]
                    if over or bad or x["cut"]:
                        say("YERLEŞİM", nm, "sayfa taşıyor" if over else "", x["cut"][:10])
                    if lang == "tr" and ex == 2 and (w, d) in ((960, 1), (1280, 1.5)) and k in ("navWing", "navPlane", "navMission"):
                        T.shot(f"olcek-{k}-{w}x{h}x{d}")
            T.metrics_off()
            T.home()
    T.setting(lang="en")
    b = [k for k, v in R["layout"].items() if v["pageScroll"][0] > v["win"][0] or any(c.startswith("pencere dışı") for c in v["cut"])]
    check("hiçbir ölçek ve en küçük pencerede içerik pencere dışına taşmaz", not b, b)


def persist(app, T):
    pg = app.pg
    T.example(1)
    T.ms(600)
    pg.fill(".project-name", "Kalıcı proje ĞÜŞİÖÇ")
    T.ms(1200)
    T.setting(theme="dark", lang="tr", units="us")
    T.home()
    T.example(0)
    T.key("navPropulsion")
    inp = pg.locator(".tab-panel:not([hidden]) .inputs input[inputmode=decimal]").nth(0)
    # Son değişiklikten hemen sonra kapat: 0,7 sn'lik gecikmeli kayıt yetişmeli
    inp.fill("12.5")
    app.stop()
    pg = app.start()
    r = [x.replace("\n", ", ") for x in pg.locator(".recent").first.locator(".open").all_inner_texts()]
    check("kapatıp açınca son projeler duruyor", any("Kalıcı proje ĞÜŞİÖÇ" in x for x in r), r)
    check("ayarlar duruyor (tr, koyu, ABD)", pg.evaluate("[document.documentElement.lang,document.documentElement.dataset.theme,localStorage['gr343.units']].join()") == "tr,dark,us")
    raw = pg.evaluate("JSON.parse(localStorage['gr343.recent']||'[]').map(r=>[r.name,JSON.stringify(r.doc['fwd.prop']||'')])")
    # ABD biriminde çap zaten inç
    check("değişiklikten hemen sonra kapatınca son değer kaydedilmiş", any("12.5" in x[1] for x in raw), raw)
    if app.win:
        v = title_tone(app.hwnd())
        check("koyu ayarla açılışta başlık koyu", v["koyu"], v)
        grab(None, "w-yeniden-acilis")
    if r:
        pg.locator(".recent").first.locator(".open").first.click()
        T.ms(500)
        T.settle()
        check("son proje açılıyor", pg.locator(".module").count() == 1, pg.input_value(".project-name"))
        T.home()
    if app.win:
        app.stop(hard=True)
        pg = app.start()
        check("süreç öldürülünce (elektrik kesintisi gibi) son projeler duruyor", pg.locator(".recent").first.locator("li").count() == len(r))
    T.setting(theme="light", lang="en", units="si")
    say("KULLANICI KAYDI", pg.evaluate("Object.keys(localStorage).map(k=>k+':'+localStorage[k].length)"))


def native(app, T):
    """Yalnız gerçek pencerede görülebilenler"""
    pg, h = app.pg, app.hwnd()
    inner = lambda: pg.evaluate("[innerWidth,innerHeight,devicePixelRatio]")
    T.example(2)
    for k in T.keys():
        T.key(k)
    T.key("navPlane")

    def smallest(tag):
        drag_corner(h)
        T.ms(1200)
        i = inner()
        check(f"en küçük pencere 960x600 ({tag})", abs(i[0] - 960) <= 2 and abs(i[1] - 600) <= 2, f"içerik {i}, çerçeve {rect(h)}, çalışma alanı {work_area()}")
        for k in T.keys():
            T.key(k)
            x = pg.evaluate(EXTRACT)
            bad = [c for c in x["cut"] if c.startswith("pencere dışı")]
            check(f"  {k}: taşma yok", not bad and x["pageScroll"][0] <= x["win"][0], x["cut"][:8])
        grab(h, f"w-enkucuk-{tag}")

    smallest("100")
    for pct in (125, 150):
        e = set_scale(pct)
        T.ms(3000)
        if e:
            check(f"ekran ölçeği %{pct}", None, e)
            continue
        check(f"açıkken ölçek %{pct}: sayfa ölçeği uyar", abs(inner()[2] - pct / 100) < 0.01, f"{inner()} çerçeve {rect(h)}")
        smallest(str(pct))
        # Baştan açılış: pencere ekrana sığıyor mu
        app.stop()
        pg = app.start()
        h = app.hwnd()
        r, w = rect(h), work_area()
        check(f"%{pct} ölçekte açılan pencere çalışma alanına sığıyor", r[2] <= w[2] and r[3] <= w[3], f"içerik {inner()}, çerçeve {r}, çalışma alanı {w}")
        T.example(2)
        for k in T.keys():
            T.key(k)
        T.key("navPlane")
        grab(None, f"w-acilis-{pct}")
    say("ölçek 100'e döndü", set_scale(100) or "")
    T.ms(2000)
    u32.SetWindowPos(h, None, 20, 20, 1296, 839, 0x14)
    T.ms(800)
    u32.ShowWindow(h, 3)
    T.ms(1000)
    check("ekranı kaplama", inner()[0] > 1280, inner())
    grab(None, "w-tamekran")
    u32.ShowWindow(h, 9)
    T.ms(600)
    save_dialog(app, T)
    # Yazdırma penceresi sayfayı kilitlerse tur takılmasın
    w = threading.Timer(90, app.proc.kill)
    w.start()
    try:
        print_dialog(app, T)
    finally:
        w.cancel()


def drag_corner(h):
    """Fareyle sağ alt köşeden küçültür (SetWindowPos alt sınırı uygulamaz)"""
    u32.SetWindowPos(h, None, 10, 10, 1750, 950, 0x14)
    time.sleep(0.8)
    l, t, x, y = rect(h)
    # Görünmez kenarlık payı: köşe tutamağı içerik sınırının hemen dışında
    x, y = x - 6, y - 6
    u32.SetCursorPos(x, y)
    time.sleep(0.2)
    u32.mouse_event(2, 0, 0, 0, 0)
    for i in range(1, 21):
        u32.SetCursorPos(int(x + (l + 250 - x) * i / 20), int(y + (t + 200 - y) * i / 20))
        time.sleep(0.04)
    u32.mouse_event(4, 0, 0, 0, 0)


def dialogs(app):
    return [x for x in windows(app.proc.pid) if class_of(x) == "#32770"]


def save_dialog(app, T):
    pg, path = app.pg, os.path.join(os.path.abspath(OUT), "kayit-ğüş.gr343")
    for act in ("vazgeç", "kaydet"):
        pg.locator("header button").last.click()
        d = []
        for _ in range(40):
            T.ms(250)
            d = dialogs(app)
            if d:
                break
        if not d:
            check("kaydet penceresi açılır", False, [(class_of(x), text_of(x)) for x in windows(app.proc.pid)])
            return
        T.ms(1000)
        if act == "vazgeç":
            owner = u32.GetWindow(d[0], 4)
            check("kaydet penceresi uygulamanın üstünde açılır", owner == app.hwnd(), text_of(d[0]))
            grab(None, "w-kaydet")
            u32.PostMessageW(d[0], 0x111, 2, 0)
        else:
            ed = []
            for x in windows(None, d[0]):
                if class_of(x) == "Edit":
                    b = C.create_unicode_buffer(300)
                    u32.SendMessageW(x, 0x0D, 300, C.cast(b, C.c_void_p))
                    say("  kutu:", u32.GetDlgCtrlID(x), repr(b.value))
                    if b.value:
                        ed.append(x)
            u32.SendMessageW(ed[0], 0x0C, 0, C.cast(C.c_wchar_p(path), C.c_void_p))
            T.ms(300)
            u32.PostMessageW(d[0], 0x111, 1, 0)
        T.ms(2000)
    ok = os.path.exists(path)
    check("proje dosyası yazıldı", ok, os.path.getsize(path) if ok else "yok")
    if ok:
        d = json.load(open(path, encoding="utf-8"))
        check("kaydedilen dosya okunuyor", d["format"] == "GR-343 project", [d["name"], d["vehicle"], len(d["fields"])])
        T.home()
        pg.locator("input[type=file]").set_input_files(path)
        T.ms(800)
        check("kaydedilen dosya geri açılıyor", pg.locator(".module").count() == 1)


def print_dialog(app, T):
    pg = app.pg
    before = set(windows())
    pg.locator("header button").nth(3).click()
    T.ms(9000)
    new = [(class_of(x), text_of(x)) for x in windows() if x not in before]
    grab(None, "w-yazdir")
    say("YAZDIR: yeni pencereler", new, "| CDP hedefleri", [p.url[:80] for p in app.ctx.pages])
    for _ in range(2):
        u32.keybd_event(0x1B, 0, 0, 0), u32.keybd_event(0x1B, 0, 2, 0)
        time.sleep(1.5)
    try:
        pg.evaluate("1")
        T.ms(500)
        check("yazdırma penceresi kapanınca uygulama çalışıyor", pg.locator("header button").nth(3).is_enabled())
    except Exception as e:
        check("yazdırma sonrası", False, str(e)[:200])


# ---------------------------------------------------------------- karşılaştırma
def nums(s):
    return [float(x.replace("−", "-")) for x in re.findall(r"[-−]?\d+(?:\.\d+)?(?:e[-+]?\d+)?", s)]


def compare(fa, fb):
    A, B = (json.load(open(f, encoding="utf-8")) for f in (fa, fb))
    say("| Sayfa | Sonuç metni | Uyarı | Tablo | Eksen yazısı | Çizgi (en büyük px) | Yerleşim kayması (en büyük px) | Kesik |")
    say("|---|---|---|---|---|---|---|---|")
    for k in A["pages"]:
        a, b = A["pages"][k], B["pages"].get(k)
        if b is None:
            say(f"| {k} | ikinci tarafta yok |")
            continue
        if "dl" not in a:
            if a != b:
                say(f"| {k} | FARKLI {a} / {b} |")
            continue
        eq = lambda f: "aynı" if a[f] == b[f] else "FARKLI"
        pa, pb = [nums(p) for p in a["paths"]], [nums(p) for p in b["paths"]]
        if [len(x) for x in pa] != [len(x) for x in pb]:
            line = f"FARKLI sayı ({len(pa)}/{len(pb)})"
        else:
            line = f"{max((abs(x - y) for p, q in zip(pa, pb) for x, y in zip(p, q)), default=0):.1f}"
        ra, rb = a["rects"], b["rects"]
        if [r[:2] for r in ra] == [r[:2] for r in rb]:
            m = max(((max(abs(x - y) for x, y in zip(p[2:], q[2:])), p[1]) for p, q in zip(ra, rb)), default=(0, ""))
            box = f"{m[0]:.1f} ({m[1][:24]})" if m[0] >= 0.5 else f"{m[0]:.1f}"
        else:
            box = f"öğe {len(ra)}/{len(rb)}"
        say(f"| {k} | {eq('dl')} | {eq('notices')} | {eq('tables')} | {eq('svgtext')} | {line} | {box} | {'aynı' if a['cut'] == b['cut'] else str(a['cut'][:3]) + ' / ' + str(b['cut'][:3])} |")
        for x, y in zip(sum(a["dl"], []), sum(b["dl"], [])):
            if x != y:
                say(f"    {x}  /  {y}")
    ca, cb = A["calls"], B["calls"]
    common = [k for k in ca if k in cb]
    say(f"\nHesap çağrısı: {len(ca)} / {len(cb)}, ortak girdi {len(common)}, bit bit aynı yanıt {sum(ca[k].get('sha') == cb[k].get('sha') for k in common)}")
    worst, pairs, din = {}, [(k, k) for k in common], 0.0
    ra, rb = ([k for k in x if k not in common] for x in (ca, cb))
    for k in ra:
        # Girdide hesaplanmış profil koordinatları var; son basamakları ayrışabilir
        m = next((j for j in rb if j.split()[0] == k.split()[0] and len(nums(j)) == len(nums(k)) and all(abs(x - y) <= 1e-9 * max(1, abs(x)) for x, y in zip(nums(k), nums(j)))), None)
        if m is None:
            say("  eşi yok:", k[:120])
            continue
        rb.remove(m)
        pairs.append((k, m))
        din = max([din] + [abs(x - y) for x, y in zip(nums(k), nums(m))])
    say(f"Eşlenen çağrı {len(pairs)}; girdisi son basamakta farklı {len(pairs) - len(common)} (en büyük mutlak fark {din:.1e})")
    for k, j in pairs:
        a, b = ca[k], cb[j]
        cmd = k.split()[0]
        w = worst.setdefault(cmd, [0, 0, 0.0, ""])
        w[0] += 1
        w[1] += a.get("sha") == b.get("sha")
        if a.get("n") != b.get("n") or a.get("yapı") != b.get("yapı"):
            w[3] = "yapı farklı"
        elif "s" in a:
            big = max(map(abs, a["s"]), default=0)
            for x, y in zip(a["s"], b["s"]):
                # Sıfıra yakın sayılarda göreli fark anlamsız: en büyük değerin 1e-9'u taban
                w[2] = max(w[2], abs(x - y) / max(abs(x), abs(y), big * 1e-9, 1e-300))
    say("| Komut | Çağrı | Bit bit aynı | En büyük göreli fark | Not |\n|---|---|---|---|---|")
    for c, w in sorted(worst.items()):
        say(f"| {c} | {w[0]} | {w[1]} | {w[2]:.1e} | {w[3]} |")
    d = [(k, A["layout"][k]["cut"], B["layout"].get(k, {}).get("cut")) for k in A["layout"] if A["layout"][k]["cut"] != B["layout"].get(k, {}).get("cut")]
    say(f"\nÖlçek/küçük pencere: {len(A['layout'])} durum, kesilen metni farklı {len(d)}")
    for x in d[:25]:
        say("  ", *x)


def dump(files):
    """Artefakt indirilemeyen yerde günlükten okunabilsin diye"""
    for f in files:
        b = open(f, "rb").read()
        if f.endswith(".json"):
            b, f = gzip.compress(b, 9), f + ".gz"
        s = base64.b64encode(b).decode()
        say(f"@@BAS {os.path.basename(f)}")
        for i in range(0, len(s), 8000):
            say("@@" + s[i : i + 8000])
        say("@@SON")


def undump(log, out):
    os.makedirs(out, exist_ok=True)
    name, buf = None, []
    for ln in open(log, encoding="utf-8", errors="replace"):
        m = re.search(r"@@(\S*)(?: (\S+))?\s*$", ln)
        if not m:
            continue
        if m[1] == "BAS":
            name, buf = os.path.basename(m[2]), []
        elif m[1] == "SON" and name:
            b = base64.b64decode("".join(buf))
            if name.endswith(".gz"):
                name, b = name[:-3], gzip.decompress(b)
            open(os.path.join(out, name), "wb").write(b)
            say(name, len(b))
            name = None
        elif name:
            buf.append(m[1])


def main():
    global OUT
    sys.stdout.reconfigure(encoding="utf-8")
    cmd = sys.argv[1]
    if cmd == "karsilastir":
        return compare(*sys.argv[2:4])
    if cmd == "coz":
        return undump(*sys.argv[2:4])
    OUT = sys.argv[3]
    os.makedirs(OUT, exist_ok=True)
    from playwright.sync_api import sync_playwright

    with sync_playwright() as pw:
        app = App(pw, cmd, sys.argv[2])
        if cmd == "win":
            guard = threading.Timer(35 * 60, lambda: app.proc.kill())
            guard.daemon = True
            guard.start()
        try:
            run(app)
        except BaseException as e:
            import traceback

            traceback.print_exc()
            sys.stderr.flush()
            check("senaryo sonuna kadar çalıştı", False, repr(e)[:300])
            try:
                Tour(app).shot("cokme")
                if app.win:
                    grab(None, "w-cokme")
            except Exception:
                pass
        try:
            app.stop()
        except Exception:
            pass
    json.dump(R, open(os.path.join(OUT, f"{cmd}.json"), "w", encoding="utf-8"), ensure_ascii=False)
    bad = [c for c in R["checks"] if c[1] == "HATA"]
    say(f"\nÖZET: {len(R['checks'])} kontrol, {len(bad)} hata, konsol {len(R['console'])}, CSP {len(R['csp'])}")
    for c in bad:
        say("  HATA", c[0], "->", c[2])
    if os.environ.get("GUNLUGE_BAS"):
        dump([os.path.join(OUT, f) for f in sorted(os.listdir(OUT)) if f.endswith((".json", ".webp"))])
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
