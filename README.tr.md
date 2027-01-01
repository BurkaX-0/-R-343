<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.svg">
    <img src="docs/img/logo.svg" alt="ΓR-343" width="360">
  </picture>
</p>

<p align="center">Sabit kanat, multirotor ve VTOL için aerodinamik ve elektrikli itki analizi; küçük, tek bir masaüstü uygulamasında.</p>

<p align="center">
  <a href="https://github.com/BurkaX-0/-R-343/actions/workflows/ci.yml"><img src="https://github.com/BurkaX-0/-R-343/actions/workflows/ci.yml/badge.svg" alt="Testler ve derlemeler"></a>
</p>

<p align="center"><a href="README.md">English</a> | <b>Türkçe</b></p>

![Performans sayfası: 2 kg eğitim uçağının itkisi, sürüklemesi, tırmanması ve havada kalışı](docs/img/performance.webp)

## İndir

Sürüm 0.9.1 (beta). Ücretsizdir, çevrimdışı çalışır, Türkçe ve İngilizcedir. İngilizce açılır; dili sol alttaki **Settings** düğmesinden değiştirebilirsiniz.

| Sistem | Dosya |
|---|---|
| Windows 10 ve 11 | [**Yükleyici (.exe)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343_0.9.1_x64-setup.exe) |
| Ubuntu 22.04+, Debian 12+, Mint 21+, Pardus 23+ | [**Paket (.deb)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343_0.9.1_amd64.deb) |
| Fedora ve benzerleri | [**Paket (.rpm)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343-0.9.1-1.x86_64.rpm) |

[SHA-256 değerleri](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/SHA256SUMS.txt) | [Bütün sürümler](https://github.com/BurkaX-0/-R-343/releases) | [Değişiklikler](CHANGELOG.md)

Windows yükleyicisi imzalı olmadığı için SmartScreen uyarı verebilir: *Ek bilgi*, sonra *Yine de çalıştır*. Linux'ta `sudo apt install ./GR-343_0.9.1_amd64.deb` ya da `sudo dnf install ./GR-343-0.9.1-1.x86_64.rpm` komutunu kullanın.

## Neler yapar

- **Profil:** 2174 profil ve NACA üretici, viskoz analiz, polar, flap, akış ve ısı görünümü, CAD için DXF
- **Kanat:** girdap ağı ve doğrusal olmayan taşıma çizgisi, tutunma kaybı, açıklık yüklemesi, yer etkisi
- **Uçak:** kanat, kuyruk ve gövde birlikte; denge, statik pay, kumandalar, dinamik modlar
- **İtki:** pervane, motor, ESC ve batarya eşleştirme; varsa kendi test verinizle
- **Multirotor:** askı süresi, menzil, itki/ağırlık, pervane ve Kv arama
- **Performans ve görev:** hızlar, tırmanma, kalkış, V–n diyagramı, VTOL geçişi ve batarya bütçesi

Her sayfadaki `?` düğmesi, izlenecek sırayı ve doğru sonuç için önemli seçimleri gösterir.

| | |
|---|---|
| ![Profil çevresinde akış](docs/img/airfoil.webp) | ![Akış çizgileriyle uçak](docs/img/aircraft.webp) |
| ![Multirotor askı sonuçları](docs/img/multirotor.webp) | ![VTOL görevi ve batarya](docs/img/mission.webp) |

## Doğruluk

Sonuçlar ölçümlerle ve yerleşik programlarla karşılaştırılır; denetimlerin çoğu her değişiklikte çalışır.

| Model | Karşılaştırma | Fark |
|---|---|---|
| Profil, viskoz | XFOIL, NACA 0012 ve 2412, Re 10⁶ | Cd ≤ %1,7; Cl ≤ 0,007 |
| Profil, düşük Re | UIUC rüzgâr tüneli, E387 ve Clark-Y, Re 2–3·10⁵ | Cl ortalama 0,04–0,06; Cd %3–6 |
| Profil, Cl max | NACA TR 824, 13 profil, Re 9·10⁶ | ortalama %8; NACA 0009'da %25 fazla |
| Kanat | NACA TN 1270, üç kanat | en iyi L/D %4–8, taşıma eğimi %2–8, CL max %2–19 fazla |
| Uçak | AeroSandbox girdap ağı | CL %0,15; nötr nokta %0,5 MAC; türevler ≤ %4 |
| UIUC'de ölçülmüş pervane | 149 pervane, bütün devirler | %1–4 |
| Pervane, başka boyutlar | sırayla dışarıda bırakılan 137 ölçülmüş pervane | ortalama itki %6, güç %8; en kötü %37 ve %64 |
| Multirotor askısı | beş ölçülmüş uçuş, motor ve pervane test edilmeden | güç −%19 … +%17, süre −%10 … +%18 |

Motor sıcaklığı kaba bir kestirimdir (±20 °C). Uçuş güvenliği kararlarını yalnızca bu sayılara dayandırmayın.

## Kaynaktan derleme

Rust, Node.js 22 ve [Tauri gereksinimleri](https://v2.tauri.app/start/prerequisites/) gerekir.

```
cargo test
cd app
npm ci
npx tauri dev
```

Fizik `crates/gr-core`, uygulamayla arasındaki arayüz `crates/gr-api`, uygulama `app` klasöründedir.

## Geri bildirim

Yanlış bir sonuç ya da hata mı buldunuz? [Bildirin](https://github.com/BurkaX-0/-R-343/issues/new/choose). İtki standı ve uçuş ölçümleri özellikle değerlidir; yukarıdaki farkları en çok onlar azaltır. Planlar: [ROADMAP.md](ROADMAP.md).

## Lisans ve veri

Uygulama ücretsiz kullanılabilir. Kod için açık kaynak lisansı henüz seçilmedi. Veri kaynakları ve atıflar: [DATA-LICENSE.md](DATA-LICENSE.md).

Ad: Γ, taşımanın kaynağı olan sirkülasyondur; 343 m/s, 20 °C'de ses hızıdır.
