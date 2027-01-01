# Contributing

[Türkçe](#katkıda-bulunma)

**Wrong result or bug.** [Open an issue](https://github.com/BurkaX-0/GR-343/issues/new/choose) and attach the project file: save it, rename it to `.txt` and drop it on the page.

**Measurements.** This is the most useful help. There is an issue form for it. What we need:

- Thrust stand: propeller brand, diameter × pitch, rpm, thrust, and torque or electrical power, air temperature and altitude.
- Hover or flight: total mass, motor, Kv, propeller, battery cells and capacity, measured power or current, time, and how much of the battery was used.
- Say how you measured it and whether the numbers may be published in the tests of this project.

**Code.** Open an issue first if the change is larger than a small fix, so that nobody works twice. Then:

```
cargo test
cd app
npm ci
npx tsc --noEmit
npx tauri dev
```

- Physics goes into `crates/gr-core` and comes with a test against a formula, a measurement or another program. Write the source in the test. Do not widen a test limit to make it pass.
- Text that the user sees is in `app/src/i18n.ts`, in English and Turkish. If you know only one of them, write that one and say so.
- The installer stays below 10 MB; ask before adding a dependency.

What you send is published under the project's licence, [GPL-3.0-or-later](LICENSE). Only send data and code that you are allowed to share.

# Katkıda bulunma

**Yanlış sonuç ya da hata.** [Bildirim açın](https://github.com/BurkaX-0/GR-343/issues/new/choose) ve proje dosyasını ekleyin: kaydedin, adını `.txt` yapıp sayfaya sürükleyin. Türkçe yazabilirsiniz.

**Ölçümler.** En yararlı katkı budur; bunun için ayrı bir bildirim formu var. Gerekenler:

- İtki standı: pervane markası, çap × hatve, devir, itki, tork ya da elektrik gücü, hava sıcaklığı ve rakım.
- Askı ya da uçuş: toplam kütle, motor, Kv, pervane, batarya hücre sayısı ve kapasitesi, ölçülen güç ya da akım, süre, bataryanın ne kadarının kullanıldığı.
- Nasıl ölçtüğünüzü ve sayıların bu projenin testlerinde yayımlanıp yayımlanamayacağını yazın.

**Kod.** Küçük düzeltmeden büyükse önce bildirim açın ki aynı işi iki kişi yapmasın. Komutlar yukarıdadır.

- Fizik `crates/gr-core` içindedir ve bir formül, ölçüm ya da başka bir programla karşılaştıran testle gelir. Kaynağı teste yazın. Testi geçirmek için sınırı genişletmeyin.
- Kullanıcının gördüğü metinler `app/src/i18n.ts` dosyasında İngilizce ve Türkçedir. Yalnız birini biliyorsanız onu yazın ve belirtin.
- Yükleyici 10 MB'ın altında kalır; yeni bağımlılık eklemeden önce sorun.

Gönderdikleriniz projenin lisansıyla, [GPL-3.0-or-later](LICENSE) ile yayımlanır. Yalnız paylaşma hakkınız olan veri ve kodu gönderin.
