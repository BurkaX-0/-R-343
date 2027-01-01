# ΓR-343

Sabit kanat, multirotor ve VTOL için aerodinamik + itki analiz uygulaması (masaüstü).

- **Γ**: sirkülasyon — kaldırmanın kaynağı (L′ = ρVΓ)
- **R**: rüzgâr
- **343**: havada ses hızı, 20 °C'de ≈ 343 m/s (ISA deniz seviyesinde, 15 °C'de 340,3 m/s)

Sürüm 0.9.0 (beta). Yol haritası: [ROADMAP.md](ROADMAP.md)

## Neler yapar
- **Profil:** NACA üretici, 2174 profillik kütüphane, viskoz çözücü (panel + sınır tabakası + eᴺ), polar, flap ve kalınlık düzenleme, DAT/DXF/XYZ dışa aktarma
- **Akış ve ısı görünümü:** hız, basınç ve sıcaklık alanı, akış çizgileri, yüzeyde ısı taşınım katsayısı
- **Kanat:** VLM, doğrusal olmayan taşıma çizgisi, profil sürüklemesi, yer etkisi, yan kayma
- **Uçak:** kanat + kuyruk + gövde, denge, statik ve dinamik kararlılık, kumanda yüzeyleri
- **İtki:** pervane (pala elemanı–girdap), motor, ESC, batarya eşleştirme; ölçülmüş pervane verisiyle kalibrasyon
- **Multirotor:** askı ve ileri uçuş, süre, menzil, uyarılar, pervane/Kv arama
- **Performans ve görev:** hız zarfı, tırmanma, kalkış, V–n, VTOL geçişi, enerji bütçesi
- Türkçe ve İngilizce; proje dosyası, geri al/yinele, CSV, yazdır/PDF. Çevrimdışı çalışır.

## Doğruluk (otomatik testlerle denetlenir)
| Model | Karşılaştırma | Fark |
|---|---|---|
| Profil, viskoz | XFOIL (NACA 0012/2412, Re 10⁶) | Cd ≤ %1,7; Cl ≤ 0,007 |
| Profil, düşük Re | UIUC rüzgâr tüneli (E387, Clark-Y, Re 2–3·10⁵) | Cl ortalama 0,04–0,06; Cd %3–6; tutunma kaybına yakın Cl −%4 … %0 |
| Profil, Cl max | NACA TR 824, 13 profil, Re 9·10⁶ | ortalama %8 (NACA 0009'da %25 fazla) |
| Kanat | NACA TN 1270, üç kanat | (L/D)max %4–8, sıfır taşıma açısı ≤ 0,1°, taşıma eğimi %2–8 fazla, CL max %2–19 fazla (en kalın kökte en kötü) |
| Uçak VLM | AeroSandbox VLM | CL %0,15; nötr nokta %0,5 MAC; türevler ≤ %4 |
| Pervane, UIUC'de ölçülmüş boyut | 149 pervane, 18 aile, bütün devirler | durağan %1–3, uçuşta %1–4 |
| Pervane, ailenin ölçülmemiş boyutu | beş katlı çapraz doğrulama, 137 pervane | ortalama itki %6, güç %8; onda birinde %11 ve %15'ten fazla (en kötü %37 ve %64, Graupner CAM Slim) |
| Multirotor askısı | 5 ölçülmüş uçuş (motor ve pervane test edilmeden) | güç −%19 … +%17, süre −%10 … +%18 |
| Sabit kanat performansı | Anderson CP-1 örneği | ≤ %2 |

Motor sıcaklığı kaba bir kestirimdir (±20 °C). Uçuş güvenliği kararlarını yalnızca bu hesaplara dayandırmayın.

## Geliştirme
```
cargo test                   # çekirdek ve API testleri
cd app && npm install
npx tauri dev                # masaüstü uygulaması (Windows: Rust + Node gerekli)
```
Tarayıcıda denemek için: `cargo run --release -p gr-api --example devserver` ve ayrı bir uçbirimde `cd app && npm run dev`.

Windows yükleyicisi her `main` gönderiminde GitHub Actions'ta derlenir (Actions → son çalışma → Artifacts). `v*` etiketi gönderilince yükleyici ve SHA-256 değeriyle **taslak** bir sürüm oluşur; yayımlamak depo sahibine kalır.

## Lisans ve veri
Kodun lisansı henüz seçilmedi. Veri kaynakları ve atıflar: [DATA-LICENSE.md](DATA-LICENSE.md)
