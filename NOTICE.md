# Notice

ΓR-343, copyright (C) 2026-2027 BurkaX-0. GPL-3.0-or-later, without warranty: see [LICENSE](LICENSE).

## XFOIL

The airfoil solver follows the method of XFOIL by Mark Drela and Harold Youngren. XFOIL is copyright (C) 1996, 2000 Mark Drela, Harold Youngren, and is free software under the GNU General Public License, version 2 or later: https://web.mit.edu/drela/Public/web/xfoil/

The boundary-layer relations in `crates/gr-core/src/bl/closure.rs`, and the parts of `airfoil/viscous.rs` and `airfoil/panel.rs` that name XFOIL routines in their comments, use the same equations, constants and in many places the same names as XFOIL 6.99. They are treated here as based on XFOIL. They were written in Rust in 2026 and changed: another discretisation and Newton system, recalibrated turbulence constants, other start-up and recovery steps. Errors in them are ours, not XFOIL's.

ΓR-343 is not XFOIL and is not endorsed by its authors.

## Methods from publications

- Propeller: M. Drela, *QPROP Formulation*, 2006. Motor: M. Drela, *Second-Order DC Electric Motor Model*.
- Boundary layer: M. Drela, M. B. Giles, AIAA Journal 25(10), 1987.

## Names

XFLR5, eCalc, APC, Aeronaut, Graupner, GWS, Kavon, Kyosho, Master Airscrew, Zingali, T-Motor, Microsoft, Windows and other product names belong to their owners. They are used only to say which product or program a value or a comparison refers to. ΓR-343 is independent: it is not connected with, sponsored by or endorsed by any of these owners, the University of Illinois, NASA or MIT.

## Use

ΓR-343 is for study and for the early design of model aircraft and small unmanned aircraft. It is not certified. Do not use it to design, approve or operate an aircraft that carries people, and do not base a safety decision on its results alone. Check them with tests. This is a warning, not an additional licence condition.

## Other files

Libraries and font: [THIRD-PARTY.md](THIRD-PARTY.md). Airfoil, propeller and motor data: [DATA-LICENSE.md](DATA-LICENSE.md). Privacy: [PRIVACY.md](PRIVACY.md).

---

# Bildirim (Türkçe)

**XFOIL:** Profil çözücüsü, Mark Drela ve Harold Youngren'in XFOIL yöntemini izler (GPL, sürüm 2 ya da sonrası). `bl/closure.rs` içindeki sınır tabakası bağıntıları ile `airfoil/viscous.rs` ve `airfoil/panel.rs` içinde XFOIL yordamlarını anan bölümler, XFOIL 6.99 ile aynı denklemleri, sabitleri ve çoğu yerde aynı adları kullanır; burada XFOIL'e dayalı sayılır. 2026'da Rust ile yazılmış ve değiştirilmiştir. ΓR-343, XFOIL değildir ve yazarlarınca onaylanmamıştır.

**Adlar:** XFLR5, eCalc, APC, T-Motor ve diğer ürün adları sahiplerine aittir; yalnız bir değerin ya da karşılaştırmanın hangi ürüne ait olduğunu belirtmek için kullanılır. ΓR-343 bağımsızdır; bu sahiplerle, Illinois Üniversitesi, NASA ya da MIT ile bağlantısı yoktur.

**Kullanım:** ΓR-343 eğitim içindir; model uçakların ve küçük insansız hava araçlarının ön tasarımında kullanılabilir. Sertifikalı değildir. İnsan taşıyan bir hava aracının tasarımında, onayında ya da uçuşunda kullanmayın; güvenlik kararını yalnız bu sonuçlara dayandırmayın, denemeyle doğrulayın. Bu bir uyarıdır, lisansa ek koşul değildir.
