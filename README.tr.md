<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.svg">
    <img src="docs/img/logo.svg" alt="ΓR-343" width="360">
  </picture>
</p>

<p align="center"><b>Uçar mı, ne kadar hızlı ve ne kadar süre?</b><br>
RC uçaklar ve küçük dronlar için kanat, kuyruk, motor, pervane ve batarya hesapları; ücretsiz, tek bir masaüstü uygulamasında.</p>

<p align="center">
  <a href="https://github.com/BurkaX-0/GR-343/actions/workflows/ci.yml"><img src="https://github.com/BurkaX-0/GR-343/actions/workflows/ci.yml/badge.svg" alt="Testler ve derlemeler"></a>
</p>

<p align="center"><a href="README.md">English</a> | <b>Türkçe</b></p>

![Performans sayfası: 2 kg eğitim uçağının itkisi, sürüklemesi, tırmanması ve havada kalışı](docs/img/performance.webp)

RC modelciler, dron yapanlar ve öğrenci İHA takımları için. Sabit kanat, multirotor ya da VTOL aracınızın geometrisini, motorunu, pervanesini ve bataryasını girersiniz; tutunma kaybı hızını, dengeyi, en yüksek hızı, tırmanmayı, askı süresini ve görev sonunda kalan bataryayı verir.

## İndir

Sürüm 0.9.1, beta. Ücretsiz ve açık kaynaktır, 2-3 MB'tır, hesap istemez, çevrimdışı çalışır, Türkçe ve İngilizcedir. İngilizce açılır; dili sol alttaki **Settings** düğmesinden değiştirebilirsiniz.

| Sistem | Dosya |
|---|---|
| Windows 10 ve 11 | [**Yükleyici (.exe)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343_0.9.1_x64-setup.exe) |
| Ubuntu 22.04+, Debian 12+, Mint 21+, Pardus 23+ | [**Paket (.deb)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343_0.9.1_amd64.deb) |
| Fedora ve benzerleri | [**Paket (.rpm)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343-0.9.1-1.x86_64.rpm) |

[SHA-256 değerleri](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/SHA256SUMS.txt) | [Bütün sürümler](https://github.com/BurkaX-0/GR-343/releases) | [Değişiklikler](CHANGELOG.md)

macOS sürümü yoktur.

Windows yükleyicisi imzalı olmadığı için SmartScreen ve bazı antivirüsler tanınmayan dosya uyarısı verebilir. Çalıştırmadan önce SHA-256 değerinin [SHA256SUMS.txt](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/SHA256SUMS.txt) ile aynı olduğuna bakın (PowerShell'de `Get-FileHash`). Antivirüs belirli bir tehdit adı veriyorsa dosyayı çalıştırmayın ve o adı Issues sayfasına yazın. Linux'ta `sudo apt install ./GR-343_0.9.1_amd64.deb` ya da `sudo dnf install ./GR-343-0.9.1-1.x86_64.rpm` komutunu kullanın.

## 30 saniyede deneyin

Giriş ekranında *Örnekle başla* altından **1,5 kg quadcopter**'ı seçin: askı süresi 14:00 dk, itki/ağırlık 2,67 görmelisiniz. 2 kg eğitim uçağı ve geçişli bir VTOL de orada. Proje dosyaları, beklenen sonuçlar ve onları denetleyen test [examples](examples) klasöründedir.

![Giriş ekranı: yeni proje ya da üç örnekten biri](docs/img/start.webp)

## Neler yapar

- **Profil:** 2174 profil ve NACA üretici, viskoz analiz, polar, flap, akış ve ısı görünümü, CAD için DXF
- **Kanat:** girdap ağı ve doğrusal olmayan taşıma çizgisi, tutunma kaybı, açıklık yüklemesi, yer etkisi
- **Uçak:** kanat, kuyruk ve gövde birlikte; denge, statik pay, kumandalar, dinamik modlar
- **İtki:** pervane, motor, ESC ve batarya eşleştirme; varsa kendi test verinizle
- **Multirotor:** askı süresi, menzil, itki/ağırlık, pervane ve Kv arama
- **Performans ve görev:** hızlar, tırmanma, kalkış, V–n diyagramı, VTOL geçişi ve batarya bütçesi

Ön tasarım içindir: ses hızının epey altında uçan küçük araçlar (en çok Mach 0,8; şok dalgası yok). Rüzgâr tüneli, itki standı ve uçuş denemelerinin yerini tutmaz; buz, yağmur, tilt-rotor ve yapısal dayanım hesaplamaz.

Her sayfadaki `?` düğmesi, izlenecek sırayı ve doğru sonuç için önemli seçimleri gösterir.

| | |
|---|---|
| ![Profil çevresinde akış](docs/img/airfoil.webp) | ![Akış çizgileriyle uçak](docs/img/aircraft.webp) |
| ![Multirotor askı sonuçları](docs/img/multirotor.webp) | ![VTOL görevi ve batarya](docs/img/mission.webp) |

## Sonraki sürümde

Bu sayfadaki görüntüler geliştirme sürümünden alındı. Şunlar **0.9.1'de yoktur**:

- Gruplara ayrılmış yan menü ve her sayfa adının altında ana sonucu. 0.9.1'de menü düz bir listedir.
- Koyu görünüm:

  ![Koyu görünümde performans sayfası](docs/img/performance-dark.webp)
- Windows için kurulum istemeyen taşınabilir zip.

## Doğruluk

Sonuçlar ölçümlerle ve yerleşik programlarla karşılaştırılır; denetimlerin çoğu her değişiklikte çalışır. “Fazla”, uygulamanın ölçümden büyük değer verdiği anlamına gelir.

| Model | Karşılaştırma | Kapsam ve ayarlar | Fark | CI'da bloklayıcı test |
|---|---|---|---|---|
| Profil, viskoz | XFOIL 6.99 | NACA 0012, 2412; α 0–8°, Re 10⁶, Ncrit 9, 160 düğüm, XFOIL uyumlu model | Cd ≤ %1,4; Cl ≤ 0,011; sivri firar kenarında %2,8 ve 0,016 | evet, `gr-core/tests/xfoil_viscous.rs` |
| Profil, düşük Re | UIUC rüzgâr tüneli | E387, Clark-Y; Re 2–3·10⁵, Ncrit 9, 160 düğüm | Cl ortalama 0,04–0,06; Cd %3–6 | evet, `gr-core/tests/wind_tunnel.rs` |
| Profil, Cl max | NACA TR 824 | 13 profil; Re 9·10⁶, Ncrit 9, 160 düğüm | ortalama %8; NACA 0009'da %25 fazla | profillerin 3'ü, aynı dosya |
| Kanat | NACA TN 1270 | açıklık oranı 8–12; Re 2,9–4,3·10⁶, yarım kanatta 24 istasyonlu taşıma çizgisi | en iyi L/D %4–8, taşıma eğimi %2–8, CL max %2–19 fazla | 3 kanattan 1'i, `gr-api/tests/wind_tunnel.rs`; diğerleri elle çalıştırılır |
| Uçak | AeroSandbox girdap ağı | viskoz olmayan, Re yok; karşılaştırma ağı 8 × 14 – 16 × 10 | CL %0,15; nötr nokta %0,5 MAC; türevler ≤ %4 | evet, `gr-core/tests/plane_vlm.rs` |
| UIUC'de ölçülmüş pervane | UIUC rüzgâr tüneli | 149 pervane, 2,5–19 inç, 1.300–27.000 dev/dak | %1–4 | 6 pervane, `gr-core/tests/propeller_uiuc.rs` |
| Pervane, başka boyutlar | UIUC, her boyut sırayla dışarıda | 137 pervane, aynı aralık | ortalama itki %6, güç %8; en kötü %37 ve %64 | hayır, `prop_fit` ile elle |
| Multirotor askısı | beş ölçülmüş uçuş | 2,2–2,7 kg hexacopter ve 9,3 kg quadcopter; motor ve pervane test edilmeden | güç −%19 … +%17, süre −%10 … +%18 | evet, sınırlar ±%20 ve ±%19, `gr-core` birim testi `measured_hover_flights` |
| Yüzey ısı taşınımı | düz levha ve durma noktası bağıntıları | tutunmuş akış, kuru hava | %1–3; profil ölçümüyle karşılaştırılmadı | evet, `airfoil/field.rs` birim testleri |
| Sabit kanat performansı | Anderson CP-1 örneği | ders kitabı örneği | ≤ %2 | evet, `gr-core` birim testi `anderson_cp1` |

Bir profil noktası, Newton adımı 10⁻⁴'ün ve artık 10⁻⁶'nın altına 80 yinelemede inerse yakınsamış sayılır; diğer noktalar kullanılmaz. “Bloklayıcı”, test geçmeden yükleyici derlenmediği anlamına gelir. Testlerdeki sınırlar burada yazan farklardan biraz geniştir.

Motor sıcaklığı kaba bir kestirimdir (±20 °C). ΓR-343 eğitim içindir; model uçakların ve küçük insansız hava araçlarının ön tasarımında kullanılabilir. Sertifikalı değildir. İnsan taşıyan hava araçları için kullanmayın; uçuş güvenliği kararlarını yalnızca bu sayılara dayandırmayın.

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

Yanlış bir sonuç ya da hata mı buldunuz? [Bildirin](https://github.com/BurkaX-0/GR-343/issues/new/choose). İtki standı ve uçuş ölçümleri özellikle değerlidir; yukarıdaki farkları en çok onlar azaltır. Ölçüm gönderme ve koda katkı: [CONTRIBUTING.md](CONTRIBUTING.md). Planlar: [ROADMAP.md](ROADMAP.md). Güvenlik sorunları: [SECURITY.md](SECURITY.md).

## Lisans ve veri

Kod, [GNU Genel Kamu Lisansı sürüm 3 ya da sonrası](LICENSE) ile özgür yazılımdır: kullanabilir, inceleyebilir, değiştirebilir ve paylaşabilirsiniz; paylaştığınız sürümler aynı koşullarla açık kalmalıdır. Garantisi yoktur. Proje dosyalarınız ve sonuçlarınız sizindir.

Profil ve pervane verileri başka kaynaklardandır; kendi koşulları ve atıfları vardır: [DATA-LICENSE.md](DATA-LICENSE.md). Profil çözücüsü Mark Drela ve Harold Youngren'in XFOIL'ine dayanır (GPL); UIUC Low-Speed Airfoil Test programında üretilen verilerle kalibre edildi. Atıflar, ürün adları ve kitaplıklar: [NOTICE.md](NOTICE.md), [THIRD-PARTY.md](THIRD-PARTY.md). Uygulama veri toplamaz ve göndermez: [PRIVACY.md](PRIVACY.md).

ΓR-343 bağımsızdır; adı geçen ürün ve programların sahipleriyle bağlantısı yoktur. XFLR5 ve eCalc ile de bağlantılı değildir, onların proje dosyalarını okumaz ve yazmaz.

Ad: Γ, taşımanın kaynağı olan sirkülasyondur; 343 m/s, 20 °C'de ses hızıdır.
