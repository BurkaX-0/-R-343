# ΓR-343

Sabit kanat, multirotor ve VTOL için aerodinamik + itki analiz uygulaması (masaüstü).

- **Γ**: sirkülasyon — kaldırmanın kaynağı (L′ = ρVΓ)
- **R**: rüzgâr
- **343**: havada ses hızı, 20 °C'de ≈ 343 m/s (ISA deniz seviyesinde, 15 °C'de 340,3 m/s)

Yol haritası: [ROADMAP.md](ROADMAP.md)

## Geliştirme
```
cargo test -p gr-core        # çekirdek doğrulama testleri
cd app && npm install
npx tauri dev                # masaüstü uygulamasını çalıştır (Windows: Rust + Node gerekli)
```
Windows yükleyicisi her `main` gönderiminde GitHub Actions'ta derlenir (Actions → son çalışma → Artifacts).

## Veri kaynakları
Profil kütüphanesi: [UIUC Airfoil Coordinates Database](https://m-selig.ae.illinois.edu/ads/coord_database.html) (Michael Selig, Illinois Üniversitesi), [AeroSandbox](https://github.com/peterdsharpe/AeroSandbox) derlemesi üzerinden. Dosya başlıkları (tasarımcı atıfları dahil) olduğu gibi korunur; Selig'in bazı profilleri CC BY 4.0 lisanslıdır.
