# Audio Visualizer V3

Echtzeit-Audio-Visualizer für Windows 11 mit zwei getrennten Fenstern: einer kompakten, rahmenlosen Steueroberfläche und einem separaten Visualizer-Fenster für Beamer oder Zweitmonitor. Entwickelt in Rust mit `wgpu`, `egui`, `winit` und WASAPI.

## Download

Die fertigen Dateien findest du unter [Releases](https://github.com/Ilay-dev/Audio-Visualizer-V3/releases/latest):

- **`Visualizer-v3-Setup.exe`** — Windows-Installer zur systemweiten Installation
- **`Visualizer-v3.exe`** — Portable Einzeldatei (kein Setup erforderlich)

## Features

- **2-Fenster-Architektur**: Rahmenlose Steueroberfläche im dunklen Schwarz/Weiß/Grau-Design mit Custom Top Bar sowie ein unabhängiges Visualizer-Fenster, das auch dann flüssig weiterrendert, wenn das Steuerungsfenster den Fokus hat.
- **Audioquellen**:
  - **System-Audio (WASAPI Loopback)** mit automatischer Erkennung des Standardgeräts
  - **Mikrofon**
  - **Demo-Beat (126 BPM)** zum Testen ohne Musik
- **Visuelle Modi & Presets**:
  - 12 GPU-Shader-Visualizer-Modi
  - 10 Farbpaletten
  - 18 Presets mit sanftem Crossfade und optionalem Auto-Wechsel
- **Low-End-PC-Modus & Performance**:
  - Render-Skalierung von `35%` bis `100%`
  - FPS-Modi (`Eco 30 FPS`, `60 FPS`, `VSync`)
  - Low-End-Shader-Modus und automatischer GPU-Adapter-Fallback (`HighPerformance` → Standard → `WARP`)

## Tastenkürzel (Visualizer-Fenster)

| Taste / Aktion | Funktion |
| --- | --- |
| `F`, `F11` oder Doppelklick | Fullscreen umschalten (Borderless) |
| `Esc` | Fullscreen beenden |
| `Leertaste` | Nächstes Preset |
| `←` / `→` | Vorheriges / nächstes Preset |

## Selber bauen

Voraussetzungen: Rust-Toolchain (MSVC) und optional [Inno Setup 6](https://jrsoftware.org/isinfo.php) für den Installer.

```powershell
# Tests ausführen
cargo test --release

# Release-EXE bauen
cargo build --release
```

Das Inno-Setup-Skript liegt unter `installer/Visualizer-v3.iss`.
