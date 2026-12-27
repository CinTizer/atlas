# Atlas Setup (Windows installer)

Small branded installer (Rust/egui) that unpacks Atlas and creates shortcuts.

## Build
1. Put `AtlasClient-win64.zip` into `payload/AtlasClient-win64.zip`
2. Build:
```powershell
cargo build --release
```
Result: `target/release/atlas-setup.exe` (rename to `AtlasSetup.exe`).
