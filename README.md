<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.svg">
    <img src="docs/img/logo.svg" alt="ΓR-343" width="360">
  </picture>
</p>

<p align="center"><b>Will it fly, how fast and for how long?</b><br>
Wing, tail, motor, propeller and battery calculations for RC aircraft and small drones, in one free desktop app.</p>

<p align="center">
  <a href="https://github.com/BurkaX-0/GR-343/actions/workflows/ci.yml"><img src="https://github.com/BurkaX-0/GR-343/actions/workflows/ci.yml/badge.svg" alt="Tests and builds"></a>
</p>

<p align="center"><b>English</b> | <a href="README.tr.md">Türkçe</a></p>

![Performance page: thrust, drag, climb and endurance of a 2 kg trainer](docs/img/performance.webp)

For RC modellers, drone builders and student UAV teams. You enter the geometry, motor, propeller and battery of a fixed-wing, multirotor or VTOL aircraft; it gives you stall speed, balance, top speed, climb, hover time and the battery left after a mission.

## Download

Version 0.9.1, beta. Free and open source, 2 to 3 MB, no account, works offline, in English and Turkish.

| System | File |
|---|---|
| Windows 10 and 11 | [**Installer (.exe)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343_0.9.1_x64-setup.exe) |
| Ubuntu 22.04+, Debian 12+, Mint 21+ | [**Package (.deb)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343_0.9.1_amd64.deb) |
| Fedora and similar | [**Package (.rpm)**](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/GR-343-0.9.1-1.x86_64.rpm) |

[Checksums](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/SHA256SUMS.txt) | [All versions](https://github.com/BurkaX-0/GR-343/releases) | [What changed](CHANGELOG.md)

There is no macOS version.

The Windows installer is not code-signed, so SmartScreen and some antivirus programs may warn about an unknown file. Check that its SHA-256 matches [SHA256SUMS.txt](https://github.com/BurkaX-0/GR-343/releases/download/v0.9.1/SHA256SUMS.txt) (`Get-FileHash` in PowerShell) before you run it. If your antivirus names a specific threat, do not run the file; please open an issue with that name. On Linux, run `sudo apt install ./GR-343_0.9.1_amd64.deb` or `sudo dnf install ./GR-343-0.9.1-1.x86_64.rpm`.

## Try it in 30 seconds

On the start screen, choose **1.5 kg quadcopter** under *Start from an example*: you should see a hover time of 14:00 min and a thrust-to-weight of 2.67. A 2 kg trainer and a VTOL with transition are there too. The project files, expected results and the test that checks them are in [examples](examples).

![Start screen: new project or one of three examples](docs/img/start.webp)

## What it does

- **Airfoil:** 2174 airfoils and a NACA generator, viscous analysis, polars, flaps, flow and heat view, DXF for CAD
- **Wing:** vortex lattice and nonlinear lifting line, stall, span loading, ground effect
- **Aircraft:** wing, tail and fuselage together; trim, static margin, controls, dynamic modes
- **Propulsion:** propeller, motor, ESC and battery matching, with your own test data if you have it
- **Multirotor:** hover time, range, thrust-to-weight, propeller and Kv search
- **Performance and mission:** speeds, climb, take-off, V–n diagram, VTOL transition and battery budget

It is for early design: small aircraft well below the speed of sound (Mach 0.8 at most, no shock waves). It does not replace wind-tunnel, thrust-stand or flight tests, and it does not model ice, rain, tilt-rotors or structural strength.

Every page has a `?` button with the steps to follow and the choices that matter for a correct result.

| | |
|---|---|
| ![Flow around an airfoil](docs/img/airfoil.webp) | ![Aircraft with streamlines](docs/img/aircraft.webp) |
| ![Multirotor hover results](docs/img/multirotor.webp) | ![VTOL mission and battery](docs/img/mission.webp) |

## In the next version

The pictures on this page were taken from the development version. These parts of it are **not in 0.9.1**:

- Side menu in groups, with the main result of each page under its name. In 0.9.1 the menu is a plain list.
- Dark appearance:

  ![Performance page in the dark appearance](docs/img/performance-dark.webp)
- A portable zip for Windows that runs without installing.

## Accuracy

Results are compared with measurements and with established programs; most of these checks run on every change. “High” means the app gives more than the measurement.

| Model | Compared with | Range and settings | Difference | Blocking test in CI |
|---|---|---|---|---|
| Airfoil, viscous | XFOIL 6.99 | NACA 0012, 2412; α 0–8°, Re 10⁶, Ncrit 9, 160 nodes, XFOIL-compatible model | Cd ≤ 1.4 %, Cl ≤ 0.011; with a sharp trailing edge 2.8 % and 0.016 | yes, `gr-core/tests/xfoil_viscous.rs` |
| Airfoil, low Re | UIUC wind tunnel | E387, Clark-Y; Re 2–3·10⁵, Ncrit 9, 160 nodes | Cl 0.04–0.06 on average, Cd 3–6 % | yes, `gr-core/tests/wind_tunnel.rs` |
| Airfoil, Cl max | NACA TR 824 | 13 airfoils; Re 9·10⁶, Ncrit 9, 160 nodes | 8 % on average; 25 % high on NACA 0009 | 3 of the airfoils, same file |
| Wing | NACA TN 1270 | aspect ratio 8–12; Re 2.9–4.3·10⁶, lifting line with 24 stations per side | best L/D 4–8 % high, lift slope 2–8 % high, CL max 2–19 % high | 1 of 3 wings, `gr-api/tests/wind_tunnel.rs`; the others run by hand |
| Aircraft | AeroSandbox vortex lattice | inviscid, no Re; reference mesh 8 × 14 to 16 × 10 | CL 0.15 %, neutral point 0.5 % MAC, derivatives ≤ 4 % | yes, `gr-core/tests/plane_vlm.rs` |
| Propeller measured at UIUC | UIUC wind tunnel | 149 propellers, 2.5–19 in, 1,300–27,000 rpm | 1–4 % | 6 propellers, `gr-core/tests/propeller_uiuc.rs` |
| Propeller, other sizes | UIUC, each size left out in turn | 137 propellers, same range | thrust 6 %, power 8 % on average; worst 37 % and 64 % | no, run by hand with `prop_fit` |
| Multirotor hover | five measured flights | 2.2–2.7 kg hexacopter and a 9.3 kg quadcopter; motor and propeller untested | power −19 … +17 %, time −10 … +18 % | yes, limits ±20 % and ±19 %, `gr-core` unit test `measured_hover_flights` |
| Surface heat transfer | flat-plate and stagnation-point formulas | attached flow, dry air | 1–3 %; not compared with an airfoil measurement | yes, `gr-core` unit tests in `airfoil/field.rs` |
| Fixed-wing performance | Anderson CP-1 worked example | textbook case | ≤ 2 % | yes, `gr-core` unit test `anderson_cp1` |

An airfoil point counts as converged when the Newton step is below 10⁻⁴ and the residual below 10⁻⁶, within 80 iterations; other points are not used. “Blocking” means that no installer is built while the test fails. Limits in the tests are slightly wider than the differences listed here.

Motor temperature is a rough estimate (±20 °C). ΓR-343 is for study and early design of model and small unmanned aircraft. It is not certified. Do not use it for aircraft that carry people, and do not base flight-safety decisions on these numbers alone.

## Build from source

You need Rust, Node.js 22 and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```
cargo test
cd app
npm ci
npx tauri dev
```

The physics is in `crates/gr-core`, the interface between it and the app in `crates/gr-api`, the app itself in `app`.

## Feedback

Found a wrong result or a bug? [Open an issue](https://github.com/BurkaX-0/GR-343/issues/new/choose). Thrust-stand and flight measurements are especially welcome: they are the best way to reduce the errors above. How to send them and how to help with the code: [CONTRIBUTING.md](CONTRIBUTING.md). Plans: [ROADMAP.md](ROADMAP.md). Security problems: [SECURITY.md](SECURITY.md).

## License and data

The code is free software under the [GNU General Public License, version 3 or later](LICENSE): you may use, study, change and share it, and versions you share must stay open under the same terms. It comes without warranty. Your project files and results are yours.

Airfoil and propeller data come from other sources and have their own terms and credits: [DATA-LICENSE.md](DATA-LICENSE.md). The airfoil solver is based on XFOIL by Mark Drela and Harold Youngren (GPL). It was calibrated with data produced under the UIUC Low-Speed Airfoil Test program. Credits, product names and libraries: [NOTICE.md](NOTICE.md), [THIRD-PARTY.md](THIRD-PARTY.md). The app collects and sends no data: [PRIVACY.md](PRIVACY.md).

ΓR-343 is independent and not connected with the makers of the products and programs it names. In particular it is not affiliated with XFLR5 or eCalc, and it does not read or write their project files.

The name: Γ is circulation, the source of lift; 343 m/s is the speed of sound at 20 °C.
