# Data sources

The code licence (GPL-3.0-or-later, [LICENSE](LICENSE)) does not cover the data below. Each source keeps its own terms and credits. Türkçesi aşağıda.

## In the app

- **Airfoil coordinates**, 2174 files: the collection in [AeroSandbox](https://github.com/peterdsharpe/AeroSandbox) (Peter Sharpe, MIT). Much of it comes from the [UIUC Airfoil Coordinates Database](https://m-selig.ae.illinois.edu/ads/coord_database.html) (Michael Selig, University of Illinois), which lists about 1,650 airfoils; the rest comes from other designers and sites. We found no general licence on the UIUC page.
  - The title line of 257 files carries a copyright mark of its designer (for example Slobodan Midic, Nicolas Mathis, Th. Platon, Johannes W. Leinauer, Franck Aguerre, Matthieu Scherrer). We have no separate permission for these files. The rights stay with the designers; the app shows the title as it is in the file. If you are a designer and want a file removed or credited differently, please [open an issue](https://github.com/BurkaX-0/GR-343/issues).
  - S9104 and S9104BTE: Michael Selig, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  - Changes: coordinates rounded to 10⁻⁶, Lednicer files reordered to the Selig order, title limited to 100 characters, other comment lines left out, all files packed into `uiuc.grdb`.
- **Propeller model:** constants fitted to measurements in J.B. Brandt, R.W. Deters, G.K. Ananda, O.D. Dantsker, M.S. Selig, *UIUC Propeller Database*, Vols 1-4, University of Illinois at Urbana-Champaign, Department of Aerospace Engineering, https://m-selig.ae.illinois.edu/props/propDB.html, accessed 2027-01-01. The page asks for this citation and states no licence. The app holds no measurements: `blades.rs` has the fitted constants and the average blade shape of each family, from Vols 1-2.
- **Airfoil calibration:** two turbulence constants were chosen with the help of wind-tunnel data produced under the **UIUC Low-Speed Airfoil Test program** (C.A. Lyon, A.P. Broeren, P. Giguère, A. Gopalarathnam, M.S. Selig, *Summary of Low-Speed Airfoil Data*, Vol. 3, SoarTech, 1997) and of NACA TR 824.
- **Motor values:** Kv, resistance, no-load current and mass of the T-Motor MN3508, from the maker's product page (https://store.tmotor.com/goods.php?id=354).
- **Font:** Atkinson Hyperlegible Next, a subset, SIL OFL 1.1 (`app/src/fonts/OFL-AtkinsonHyperlegibleNext.txt`).

## Only in the tests

- **Propellers:** tables of six propellers from the UIUC Propeller Database (`crates/gr-core/tests/data/uiuc`), values unchanged, converted to CSV.
- **Airfoil measurements:** 18 points from the UIUC Low-Speed Airfoil Test program, Vol. 3 (see above). This data is free to copy and use, also in products, if the program is named and the data stays free to copy; see the terms and the program's Manifesto at https://m-selig.ae.illinois.edu/pd.html.
- **NACA TR 824, NACA TN 1270, NASA TM-4062, NASA TM-4074:** US government reports. The TR 824 maximum-lift and slope values come from the summary table found in textbooks and were not compared one by one with the report's graphs.
- **Multirotor flights:** five measured values from a University of Bologna study, https://cris.unibo.it/bitstream/11585/844724/4/multirotor_sizing_1st_round_review.pdf
- **XFOIL 6.99 and AeroSandbox results:** calculated by us with those programs.

---

# Veri kaynakları

Kodun lisansı (GPL-3.0-or-later) aşağıdaki verileri kapsamaz; her kaynağın kendi koşulları ve atıfları geçerlidir.

## Uygulamada

- **Profil koordinatları**, 2174 dosya: [AeroSandbox](https://github.com/peterdsharpe/AeroSandbox) derlemesi (Peter Sharpe, MIT). Büyük bölümü yaklaşık 1650 profil listeleyen [UIUC Airfoil Coordinates Database](https://m-selig.ae.illinois.edu/ads/coord_database.html)'den (Michael Selig, Illinois Üniversitesi), kalanı başka tasarımcı ve sitelerdendir. UIUC sayfasında genel bir lisans bulamadık.
  - 257 dosyanın başlığında tasarımcısının telif işareti vardır. Bu dosyalar için ayrıca alınmış iznimiz yoktur. Haklar tasarımcılarındır; uygulama başlığı dosyadaki gibi gösterir. Tasarımcısıysanız ve dosyanın çıkarılmasını ya da atfın değişmesini istiyorsanız [bildirin](https://github.com/BurkaX-0/GR-343/issues).
  - S9104 ve S9104BTE: Michael Selig, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  - Değişiklikler: koordinatlar 10⁻⁶'ya yuvarlandı, Lednicer dosyaları Selig sırasına çevrildi, başlık 100 karakterle sınırlandı, diğer açıklama satırları alınmadı, hepsi `uiuc.grdb` içinde toplandı.
- **Pervane modeli:** yukarıda künyesi verilen *UIUC Propeller Database* ölçümlerine uydurulmuş sabitler. Sayfa atıf istiyor, lisans belirtmiyor. Uygulamada ölçüm yoktur; `blades.rs`, Vol. 1-2'den uydurulmuş sabitleri ve aile ortalaması pala biçimlerini içerir.
- **Profil kalibrasyonu:** iki türbülans sabiti, **UIUC Low-Speed Airfoil Test** programında üretilen tünel verileri (Vol. 3, 1997) ve NACA TR 824 yardımıyla seçildi.
- **Motor değerleri:** T-Motor MN3508 ürün sayfasından Kv, direnç, boşta akım ve kütle.
- **Yazı tipi:** Atkinson Hyperlegible Next alt kümesi, SIL OFL 1.1.

## Yalnız testlerde

Altı pervanenin UIUC tabloları (değerler aynı, CSV'ye çevrildi); UIUC Low-Speed Airfoil Test programından 18 nokta (koşullar: https://m-selig.ae.illinois.edu/pd.html); NACA TR 824, TN 1270, NASA TM-4062 ve TM-4074 (ABD hükümeti raporları; TR 824 değerleri ders kitaplarındaki özet tablodandır, raporun grafikleriyle tek tek karşılaştırılmadı); Bologna Üniversitesi'nin beş uçuş ölçümü; XFOIL 6.99 ve AeroSandbox ile bizim hesapladığımız sonuçlar.
