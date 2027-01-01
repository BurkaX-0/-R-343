# Changelog

## Next version

- Side menu grouped into geometry, power and flight. Each page shows its main result under its name, marked as old when its inputs have changed since.
- Dark appearance, or the same as the system (Settings). Printed reports stay light.
- Windows: a portable zip next to the installer. Every build is scanned with Microsoft Defender.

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
