<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/img/logo-dark.svg">
    <img src="docs/img/logo.svg" alt="ΓR-343" width="360">
  </picture>
</p>

<p align="center">Aerodynamics and electric propulsion for fixed-wing, multirotor and VTOL aircraft, in one small desktop app.</p>

<p align="center">
  <a href="https://github.com/BurkaX-0/-R-343/actions/workflows/ci.yml"><img src="https://github.com/BurkaX-0/-R-343/actions/workflows/ci.yml/badge.svg" alt="Tests and builds"></a>
</p>

<p align="center"><b>English</b> | <a href="README.tr.md">Türkçe</a></p>

![Performance page: thrust, drag, climb and endurance of a 2 kg trainer](docs/img/performance.webp)

## Download

Version 0.9.1 (beta). Free, works offline, in English and Turkish.

| System | File |
|---|---|
| Windows 10 and 11 | [**Installer (.exe)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343_0.9.1_x64-setup.exe) |
| Ubuntu 22.04+, Debian 12+, Mint 21+ | [**Package (.deb)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343_0.9.1_amd64.deb) |
| Fedora and similar | [**Package (.rpm)**](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/GR-343-0.9.1-1.x86_64.rpm) |

[Checksums](https://github.com/BurkaX-0/-R-343/releases/download/v0.9.1/SHA256SUMS.txt) | [All versions](https://github.com/BurkaX-0/-R-343/releases) | [What changed](CHANGELOG.md)

The Windows installer is not code-signed, so SmartScreen may warn you: choose *More info*, then *Run anyway*. On Linux, run `sudo apt install ./GR-343_0.9.1_amd64.deb` or `sudo dnf install ./GR-343-0.9.1-1.x86_64.rpm`.

## What it does

- **Airfoil:** 2174 airfoils and a NACA generator, viscous analysis, polars, flaps, flow and heat view, DXF for CAD
- **Wing:** vortex lattice and nonlinear lifting line, stall, span loading, ground effect
- **Aircraft:** wing, tail and fuselage together; trim, static margin, controls, dynamic modes
- **Propulsion:** propeller, motor, ESC and battery matching, with your own test data if you have it
- **Multirotor:** hover time, range, thrust-to-weight, propeller and Kv search
- **Performance and mission:** speeds, climb, take-off, V–n diagram, VTOL transition and battery budget

Every page has a `?` button with the steps to follow and the choices that matter for a correct result.

| | |
|---|---|
| ![Flow around an airfoil](docs/img/airfoil.webp) | ![Aircraft with streamlines](docs/img/aircraft.webp) |
| ![Multirotor hover results](docs/img/multirotor.webp) | ![VTOL mission and battery](docs/img/mission.webp) |

## Accuracy

Results are compared with measurements and with established programs; most of these checks run on every change.

| Model | Compared with | Difference |
|---|---|---|
| Airfoil, viscous | XFOIL, NACA 0012 and 2412, Re 10⁶ | Cd ≤ 1.7 %, Cl ≤ 0.007 |
| Airfoil, low Re | UIUC wind tunnel, E387 and Clark-Y, Re 2–3·10⁵ | Cl 0.04–0.06 on average, Cd 3–6 % |
| Airfoil, Cl max | NACA TR 824, 13 airfoils, Re 9·10⁶ | 8 % on average; 25 % high on NACA 0009 |
| Wing | NACA TN 1270, three wings | best L/D 4–8 % high, lift slope 2–8 % high, CL max 2–19 % high |
| Aircraft | AeroSandbox vortex lattice | CL 0.15 %, neutral point 0.5 % MAC, derivatives ≤ 4 % |
| Propeller measured at UIUC | 149 propellers, all speeds | 1–4 % |
| Propeller, other sizes | 137 measured propellers, each left out in turn | thrust 6 %, power 8 % on average; worst 37 % and 64 % |
| Multirotor hover | five measured flights, motor and propeller untested | power −19 … +17 %, time −10 … +18 % |

Motor temperature is a rough estimate (±20 °C). Do not base flight-safety decisions on these numbers alone.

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

Found a wrong result or a bug? [Open an issue](https://github.com/BurkaX-0/-R-343/issues/new/choose). Thrust-stand and flight measurements are especially welcome: they are the best way to reduce the errors above. Plans are in [ROADMAP.md](ROADMAP.md) (Turkish).

## License and data

The app is free to use. An open-source licence for the code has not been chosen yet. Data sources and credits: [DATA-LICENSE.md](DATA-LICENSE.md).

The name: Γ is circulation, the source of lift; 343 m/s is the speed of sound at 20 °C.
