# Veri kaynakları

Kod GPL-3.0-or-later lisanslıdır ([LICENSE](LICENSE)). O lisans aşağıdaki verileri kapsamaz: her kaynağın kendi koşulları ve atıfları geçerlidir.

*The code licence (GPL-3.0-or-later) does not cover the data below; each source keeps its own terms and credits.*

- **Profil koordinatları:** [UIUC Airfoil Coordinates Database](https://m-selig.ae.illinois.edu/ads/coord_database.html), Michael Selig, Illinois Üniversitesi; [AeroSandbox](https://github.com/peterdsharpe/AeroSandbox) (MIT) derlemesi üzerinden. Dosya başlıkları ve tasarımcı atıfları korunur. Kaynak sayfa genel bir lisans belirtmiyor; bazı profiller CC BY 4.0'dır.
- **Pervane ölçümleri:** J.B. Brandt, R.W. Deters, G.K. Ananda, O.D. Dantsker, M.S. Selig, *UIUC Propeller Database*, Vols 1–4, University of Illinois at Urbana-Champaign, https://m-selig.ae.illinois.edu/props/propDB.html, erişim 2027-01-01. Kaynak sayfa lisans belirtmiyor, atıf istiyor. Uygulamaya ölçüm gömülmez: `blades.rs`, Vol. 1–2 ölçümlerine uydurulmuş model sabitlerini ve aile ortalaması pala biçimlerini içerir. Altı pervanenin tabloları yalnız testlerdedir (`crates/gr-core/tests/data/uiuc`; arşivin özgün dosyalarıyla karşılaştırıldı).
- **Profil ölçümleri** (yalnız testlerde, 18 nokta): C.A. Lyon, A.P. Broeren, P. Giguère, A. Gopalarathnam, M.S. Selig, *Summary of Low-Speed Airfoil Data*, Vol. 3, SoarTech, 1997 (UIUC LSAT). Veri sayfası, veriyi kullanan ürünlerde kaynağın açıkça belirtilmesini istiyor; veri klasöründe GPL metni var.
- **NACA TR 824 ve TN 1270** (yalnız testlerde): ABD hükümeti yayınları. TR 824'ün Cl max ve eğim değerleri ders kitaplarında dolaşan özet tablodandır, raporun grafikleriyle tek tek karşılaştırılmadı.
- **Motor değerleri:** T-Motor MN3508 ürün sayfası, yük tablosu (https://store.tmotor.com/goods.php?id=354).
- **Multirotor uçuş ölçümleri** (testlerde): Bologna Üniversitesi, https://cris.unibo.it/bitstream/11585/844724/4/multirotor_sizing_1st_round_review.pdf
- **Yazı tipi:** Atkinson Hyperlegible Next, SIL OFL 1.1 (`app/src/fonts/OFL-AtkinsonHyperlegibleNext.txt`).
