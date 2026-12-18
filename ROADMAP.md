# ΓR-343 — Yol Haritası

XFLR5 + eCalc birleşimi, masaüstü öncelikli analiz uygulaması. Web sitesi yalnızca tanıtım + indirme linki.

## Teknoloji kararı (öneri)
- **Masaüstü:** Tauri (küçük kurulum, Windows/macOS/Linux)
- **Arayüz:** TypeScript + React; grafikler: Plotly/uPlot; 3D: Three.js
- **Çözücü çekirdeği:** Rust (hızlı, bellek güvenli, Tauri ile doğal); her çözücü ayrı modül + birim testleri
- **Doğrulama:** Her çözücü için referans veri seti (XFOIL, UIUC tünel verisi, analitik çözümler) ve otomatik karşılaştırma testleri. Hata payı raporlanır.

## Boyut bütçesi (hedef: yükleyici < 10 MB)
- Tauri, Windows'taki hazır WebView2'yi kullanır; tarayıcı motoru pakete girmez (Electron ~150 MB'a karşı birkaç MB)
- Rust derleme profili: `opt-level="z"`, `lto=true`, `codegen-units=1`, `strip=true`, `panic="abort"`
- Grafik: Plotly (~3,5 MB) yerine **uPlot** (~50 KB); 3D: Three.js yalnızca kullanılan parçalar (tree-shaking)
- Veritabanları (profil, pervane, motor) pakete gömülmez: ilk kullanımda isteğe bağlı indirilir, sıkıştırılmış saklanır
- UPX gibi sıkıştırıcılar kullanılmaz (antivirüs yanlış alarmı riski)
- Her CI derlemesinde boyut ölçülür; bütçe aşılırsa derleme uyarı verir

## Aşamalar

### Faz 0: Altyapı
- Repo, Tauri iskeleti, CI (otomatik test + derleme)
- Birim sistemi (SI ⇄ imperial), proje dosya formatı (kaydet/aç, geri al/yinele)
- Doğrulama çerçevesi (referans veri → test → rapor)

### Faz 1: Giriş ekranı
- Seçim: **Sabit kanat** / **Multirotor (dron)** / **VTOL**
- Son projeler, yeni proje sihirbazı

### Faz 2: Profil (airfoil) modülü
- [x] NACA 4/5 üretici (dik = resmi tanım, düşey = XFOIL uyumlu), Selig/Lednicer .dat, normalize, yeniden panelleme
- [x] Viskoz olmayan lineer vorteks çözücü + küt firar kenarı paneli. XFOIL 6.99 ile: ΔCl ≤ 0.0007, ΔCm ≤ 0.0002, ΔCp ≤ 0.008; Joukowski tam çözümü < %0.5
- [x] Sınır tabakası kapanışları + eᴺ geçiş + gecikme denklemi; doğrudan yürütücü. Blasius θ %1, Hiemenz %2, Howarth ayrılma %3, XFOIL düz levha Cd farkı %2.6
- [x] Viskoz–viskoz olmayan bağlaşım (Newton, iz dahil), polar taraması (sürekli başlatma + yedek stratejiler). XFOIL ile (NACA 0012/2412, Re 1e6, α 0–8°): ΔCd ≤ %1.7, ΔCl ≤ 0.007, Δxtr ≤ 0.003
- [x] Sivri TE yakınsaması, 12× hız (seyrek-önce sütun sıralaması + vektörleşen LU): ~0.2 s/nokta
- [x] Sivri TE'de Cl farkı XFOIL'e göre 0.02–0.036'dan ≤0.016'ya indi (s0012, Re 1e6, α 0–8°; Cd ≤%2.5)
- [x] Doğrulama turu: Cdf XFOIL döküm integraliyle %0.2 (XFOIL polar "CDp" = basınç integrali, CD−CDF değil); durma noktası salınımı giderildi; düşük Re (1e5, 3e5) NACA 2412/4415 XFOIL'e Cd %2.1, Cl ≤0.017
- [x] HATA DÜZELTİLDİ: yakınsama kriteri sönümlenmiş adıma bakıyordu (sahte "yakınsadı"); artık adım + artık birlikte. Tüm doğrulama testleri yeni kriterle de geçiyor
- [x] İnce/sivri firar kenarlı profiller (E387) yakınsıyor. Kök neden: kare Neumann sisteminde TE düğüm γ'sı kötü koşulluydu (E387'de 1.57, komşular ~0.95). Çözüm: tam Dirichlet geçişi yerine, teğetlik denklemleri kısıtlı en küçük kareler + XFOIL GGCALC'deki "TE içinde açıortay boyunca iç hız = 0" koşulu. E387 Re 2e5/3e5, α −2…10° tüm noktalar yakınsıyor (test)
- [ ] E387 sonuçlarını NASA TM-4062 tünel verisiyle karşılaştır (veri dosyası gerekli)
- [ ] Rüzgâr tüneli: Ladson TM-4074 (NACA 0012, Re 6e6, sargı kum şeridi) Cd −%3…−30, Cl +0.004…+0.14 (α↑); kaba şerit pürüzlülüğü modellenmiyor → temiz veri gerekli (E387 TM-4062)
- [x] Viskoz analiz arayüzde: Re/Ncrit/zorlanmış geçiş/model, Re hesaplayıcı (kiriş-hız-irtifa), Cp viskoz+viskoz olmayan, sınır tabakası grafikleri (Cf, H, θ, δ*, ue), polar (Cl–α, Cl–Cd, Cm–α, Cl/Cd–α), çoklu polar, CSV
- [x] Sağlamlık: 4 profil × 17 açı (−4…12°) varsayılan geometride hepsi yakınsıyor (test)
- [ ] Profil veritabanı (UIUC/Airfoiltools, ~1600 profil) gömülü ve aranabilir
- İçe aktarma (Selig/Lednicer, UIUC), NACA 4/5 üretici, profil düzenleme (kamber, kalınlık, flap, yeniden panelleme)
- İnviskid panel yöntemi (lineer vorteks), viskoz sınır tabakası + eᴺ geçiş, viskoz-inviskid etkileşim
- Polar üretimi (α, Re, Mach, Ncrit taraması), Cp ve sınır tabakası grafikleri
- XFLR5 sorunlarına çözüm: yakınsamama tespiti ve otomatik kurtarma, stall bölgesi uyarıları
- ✅ Doğrulama: XFOIL ve tünel verisiyle karşılaştırma

### Faz 3: Kanat ve uçak geometrisi + aerodinamik
- Çok bölmeli kanat (kiriş, ok açısı, dihedral, burulma), yatay/dikey kuyruk, gövde
- Çözücüler: LLT (doğrusal olmayan), VLM, 3D panel
- 3D görünüm: Cp dağılımı, iz, ağırlık merkezi, nötr nokta
- Statik stabilite: nötr nokta, statik marj, trim
- ✅ Doğrulama: eliptik kanat analitik çözümü, yayınlanmış VLM/tünel verisi

### Faz 4: Dinamik stabilite ve kontrol
- Stabilite türevleri, modlar (fugoid, kısa periyot, dutch roll, spiral, roll), kontrol yüzeyi etkinliği

### Faz 5: İtki sistemi çekirdeği (eCalc tarafı)
- Motor modeli (Kv, Rm, I0, sıcaklık), ESC, batarya (iç direnç, deşarj eğrisi, sıcaklık)
- Pervane: BEMT + ölçüm verisi (UIUC/APC), kendi veritabanımız (kopya veri yok)
- Isınma/aşırı akım uyarıları

### Faz 6: Multirotor modülü
- Hover/maksimum itki, uçuş süresi, menzil, itki/ağırlık, verim haritaları, uyarılar

### Faz 7: Sabit kanat performansı
- Faz 3 sürüklemesi + Faz 5 itkisi birlikte: maks. hız, tırmanma, menzil/dayanıklılık, kalkış mesafesi, uçuş zarfı

### Faz 8: VTOL birleşik analiz
- Hover + geçiş + seyir, görev profili ve enerji bütçesi

### Faz 9: Çıktılar
- Rapor (PDF), CSV, profil DXF/DAT (SolidWorks'e aktarım), Türkçe/İngilizce arayüz

### Faz 10: Yayın
- Windows yükleyici, otomatik güncelleme, tanıtım sitesi + indirme linki

## Çalışma kuralı
Her faz küçük görevlere bölünür → önce test → kod → doğrulama → commit. Bir faz doğrulanmadan bir sonrakine geçilmez.
