# ΓR-343 Tasarım Kuralları

Kaynak: uçuş testi uçaklarının boya düzeni + teknik resim. Amaç: mühendislik aracı gibi görünmek, şablon gibi değil.

## Renkler
| Ad | Hex | Kullanım |
|---|---|---|
| film | `#E6EAED` | uygulama zemini |
| sheet | `#F3F5F6` | çalışma yüzeyleri, paneller |
| ink | `#1E2833` | metin, çizimler |
| ink-2 | `#5A6875` | ikincil metin, ölçü çizgileri |
| rule | `#C5CED6` | ayırıcılar, ızgara |
| edge | `#75838F` | girdi ve seçenek kenarı (en az 3:1) |
| test | `#D4461A` | yalnızca seçim/vurgu/odak (uçuş testi turuncusu) |
| test-text | `#B93A12` | hata ve uyarı metni (kontrast ≥ 4.5) |
| data | `#2A5C8A` | grafik ana serisi |

## Yazı
- Atkinson Hyperlegible Next (OFL), Türkçe kesit, ~31 KB. Sayılar `tabular-nums`.
- Yunan harfleri sistem fontundan gelir; logodaki Γ çizilmiş yoldur.
- Ölçek: 1.2 oran (0.833 / 1 / 1.2 / 1.44 / 2.488 rem). Büyük harfli etiket yok.

## Biçim
- Paneller köşesiz, 1 px `rule` kenarlık; gölge yok, degrade yok.
- Düğme/girdi: 2 px köşe. Odak: 2 px turuncu çerçeve.
- Animasyon yalnızca kullanıcı eylemine yanıt olarak (≤120 ms, doğrusal).
- Çizimler teknik resim dilinde: ölçü çizgisi, kesikli pervane diski, sembolik etiket (b, d).
