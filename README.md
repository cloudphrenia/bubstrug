# Bubble Struggle — Native macOS Universal Engine (Rust + Metal)

The first of the two .swf recomps I wanted to try with Gemini. This is the 2000s favorite **Bubble Struggle** Shockwave Flash game completely rewritten in Rust as a universal Mac app. 

## Features

- **Bring-Your-Own-SWF (Nothing else is needed!):** On first launch, drag your `bubble_struggle.swf` onto the app window or click **Choose `bubble_struggle.swf`…** to pick it from Finder. 
- **Unmodified Gameplay:** Fixed 100 Hz simulation timestep covering all 22 playable levels + Victory screen, 1P & 2P Co-op modes, all 4 weapons (Harpoon, Sticky Hook, Remote Mine, Laser), all 12 power-ups (including Shield, 1-Up, and Slow-Mo), doors, barriers, descending ceiling, low-gravity space levels, and the Level 22 triple-splitting boss ball.
- **Native macOS Integration:**
  - Universal binary (`apple silicon` + `intel`)
  - **Apple Silicon Game Mode** — enter native full-screen with **`⌃⌘F`**, **`F11`**, or the green window button
  - Automatically replaces the placeholder app icon with the authentic SWF icon (both in the Dock and on `Bubble Struggle.app` in Finder) after the initial .swf import
  - Local saves for controls, volume, and Top-10 High Scores stored in `~/Library/Application Support/BubbleStruggle/config.json`
  - 2× Retina resolution with Metal GPU presentation
  - Native CoreAudio mixing


## Screenshots

<img width="1092" height="774" alt="Screenshot 2026-12-29 at 9 52 43 PM" src="https://github.com/user-attachments/assets/dc05f985-820a-4d6d-9a7d-11dc0e2d5316" />
<img width="1092" height="774" alt="Screenshot 2026-12-29 at 9 56 07 PM" src="https://github.com/user-attachments/assets/1ce40cdb-39df-4032-a315-c66a9d6f04c4" />
<img width="1092" height="774" alt="Screenshot 2026-12-29 at 9 56 14 PM" src="https://github.com/user-attachments/assets/fe9eb3cc-5b67-4723-a236-0c624b3b96cc" />




## Installation (Using the Prebuilt macOS DMG)

1. Download `BubbleStruggle-macOS-Universal.dmg` from Releases and drag **Bubble Struggle.app** to **Applications**.
2. macOS Gatekeeper may warn about an unidentified developer:
   - Open **System Settings → Privacy & Security** and click **Open Anyway**
3. Launch **Bubble Struggle.app** and drop your own copy of `bubble_struggle.swf` onto the window (or click **Choose `<your_bubble-struggle_gamefile>.swf`…**).


## Controls

| Action | Player 1 (Default) | Player 2 (Default) |
|---|---|---|
| Move Left | `←` (Left Arrow) | `X` |
| Move Right | `→` (Right Arrow) | `C` |
| Fire Weapon | `Space` | `W` |
| Pause / Resume | `P` / `O` / `Esc` | — |
| Toggle Full-Screen (Game Mode) | `⌃⌘F` or `F11` | — |

Both players can rebind keys or switch to **Mouse** control inside the in-game **Controls** menu.

## License

The Rust engine source code in this repository is licensed under the [GNU General Public License v3.0 (GPL-3.0)](LICENSE). Third-party Rust crate licenses and copyright notices are listed in [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt) (and bundled inside `Bubble Struggle.app/Contents/Resources/`). Original *Bubble Struggle* assets remain the property of their respective copyright holder and are not included in this repository.


> **Legal Notice:** This repository and its prebuilt releases contain **zero** copyrighted game assets (no `.swf`, artwork, vector shapes, fonts, audio, or level codes). You must supply your own copy of the original 22-level `bubble_struggle.swf` file on first launch. All original artwork, vector shapes, comic fonts, animated sprites, sound effects, level codes, and the original red-ball app icon are extracted locally once into `~/Library/Application Support/BubbleStruggle/cache/`.
