# Changelog

## Next version

- Side menu grouped into geometry, power and flight. Each page shows its main result under its name, marked as old when its inputs have changed since.
- Dark appearance, or the same as the system (Settings). Printed reports stay light.
- Airfoil results are at the top of the page and the polar controls are on the polar view. An airfoil can be sent to the wing with one button.
- The planform wizard also scales the tail and fuselage. Without a CG the static margin is marked as such.
- Keyboard: Ctrl+1 to 7 open the pages, arrow keys move in option groups.
- Errors say what to do next and find the field on every page.
- Print: charts are redrawn at page width; the airfoil list is no longer printed.
- Linux: saving works on systems without a desktop portal. A failed save shows a message on every system, and a change made just before closing is kept.
- Windows: a portable zip next to the installer. Every build is scanned with Microsoft Defender.
- New projects start at Re 200,000. Saved projects are unchanged.
- Credits and licence texts of all parts are included in the packages.

## 0.9.1 (2027-01-01)

First public beta, for Windows and Linux.

- Help for every page: press `?` next to the page name or F1. It lists the steps, the choices that matter for a correct result, and how to read it.
- Clearer errors: what went wrong, whether the numbers on screen are old, and a button that takes you to the field.
- Expected-error badges next to the results, and a note where a result has not been compared with measurements.
- Aircraft with viscous polars solve two to four times faster.
- Licensed under GPL-3.0-or-later.
- New start screen with recent projects and three example aircraft.
- Propeller model fitted to 149 propellers measured at UIUC, in 18 blade families.
- Maximum lift corrected against wind-tunnel data; wing results compared with NACA TN 1270.
- Mission phases use the air density at their own height.

Known limits: highly cambered airfoils (E423, S1223, FX 63-137) do not converge below Re 100,000. Lift slope is 2–8 % high. Motor temperature is a rough estimate. The installers are not code-signed.
