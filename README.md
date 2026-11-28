# Audio Visualizer V3

Echtzeit-Audio-Visualizer für **Windows 11** und **Linux (Arch Linux, Ubuntu, Linux Mint)** mit zwei getrennten Fenstern: einer kompakten, rahmenlosen Steueroberfläche und einem separaten Visualizer-Fenster für Beamer oder Zweitmonitor. Entwickelt in Rust mit `wgpu`, `egui`, `winit`, WASAPI (Windows) und PulseAudio / PipeWire (Linux).

---

## Download & Installation

Alle fertigen Pakete stehen unter [Releases](https://github.com/Ilay-dev/Audio-Visualizer-V3/releases/latest) zum Download bereit:

### Windows 11
- **`Visualizer-v3-Setup.exe`** — Windows-Installer für das gesamte System
- **`Visualizer-v3.exe`** — Portable Einzeldatei (kein Setup erforderlich)

### Ubuntu & Linux Mint (`.deb`)
```bash
sudo apt update
sudo apt install ./visualizer-v3_3.1.1_ubuntu-mint_amd64.deb
```

### Arch Linux (`.pkg.tar.zst`)
```bash
sudo pacman -U ./visualizer-v3-3.1.1-1-x86_64.pkg.tar.zst
```
*(Alternativ lokal aus dem Repo bauen mit `packaging/arch/PKGBUILD` über `makepkg -si`.)*

### Portable Linux (`.tar.gz`)
```bash
tar -xzf Visualizer-v3-3.1.1-linux-x86_64.tar.gz
cd Visualizer-v3
./install.sh   # Installiert lokal (~/.local) oder systemweit mit sudo (/usr/local)
```

---

## Ersteinrichtung (Sprache / Language Setup)

Beim allerersten Start erscheint ein einmaliger **Setup-Screen**, auf dem **Deutsch** oder **English** ausgewählt werden kann. Die Auswahl wird dauerhaft gespeichert (`%APPDATA%\Visualizer-v3\config.json` unter Windows bzw. `~/.config/visualizer-v3/config.json` unter Linux), sodass im Hauptprogramm kein störender Sprachschalter nötig ist.

*(Um den Setup-Screen später erneut aufzurufen, kann das Programm optional mit `--setup` gestartet werden.)*

---

## Features

- **2-Fenster-Architektur**: Rahmenlose Steueroberfläche im minimalistischen Schwarz/Weiß/Grau-Design mit Custom Top Bar sowie ein unabhängiges Visualizer-Fenster, das auch dann flüssig weiterrendert, wenn die Steueroberfläche fokussiert ist.
- **Audioquellen**:
  - **System-Audio** (Windows: WASAPI Loopback · Linux: PipeWire / PulseAudio Monitor)
  - **Mikrofon**
  - **Demo-Beat (126 BPM)** zum Testen ohne Musik
- **Visuelle Modi & Presets**:
  - 12 GPU-Shader-Visualizer-Modi
  - 10 Farbpaletten
  - 18 Presets mit sanftem Crossfade und optionalem Auto-Wechsel
- **Low-End-PC-Modus & Performance**:
  - Render-Skalierung von `35%` bis `100%`
  - FPS-Modi (`Eco 30 FPS`, `60 FPS`, `VSync`)
  - Low-End-Shader-Modus und automatischer GPU-Adapter-Fallback (Vulkan / DX12 / OpenGL / Software)

## Tastenkürzel (Visualizer-Fenster)

| Taste / Aktion | Funktion / Shortcut |
| --- | --- |
| `F`, `F11` oder Doppelklick | Fullscreen umschalten / Toggle fullscreen |
| `Esc` | Fullscreen beenden / Exit fullscreen |
| `Leertaste` / `Space` | Pause / Weiter (Resume) |
| `←` / `→` | Vorheriges / nächstes Preset (Prev / Next preset) |

---

## Selber bauen (Build from Source)

### Linux-Abhängigkeiten
- **Ubuntu / Linux Mint**: `sudo apt install build-essential pkg-config libpulse-dev libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libvulkan1`
- **Arch Linux**: `sudo pacman -S base-devel rust pkgconf libpulse libxkbcommon vulkan-icd-loader`

```bash
# Tests ausführen
cargo test --release

# Release-Binary bauen
cargo build --release
```

Windows-Installer: `installer/Visualizer-v3.iss` (Inno Setup 6).
