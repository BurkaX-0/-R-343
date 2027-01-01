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
| Uçak VLM | AeroSandbox VLM | CL %0,15; nötr nokta %0,5 MAC; türevler ≤ %4 |
| Pervane, yalnız çap × hatve | UIUC ölçümü, uydurmada kullanılmayan 3 pervane | durağan itki ortalama ≤ %10 (en kötü %16), güç ≤ %16 (en kötü %19); uçuşta en kötü %19 |
| Multirotor askısı | 5 ölçülmüş uçuş (iki kayıp katsayısı da bu uçuşlara göre seçildi) | güç −%22 … +%11, süre −%5 … +%22 |
| Sabit kanat performansı | Anderson CP-1 örneği | ≤ %2 |

Kanat sonuçları rüzgâr tüneli verisiyle henüz doğrulanmadı. Motor sıcaklığı kaba bir kestirimdir (±20 °C). Uçuş güvenliği kararlarını yalnızca bu hesaplara dayandırmayın.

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
