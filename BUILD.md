# Endinsy Pixel Souls — beta source
Dark Souls Remastered / Dark Souls III 0.6.26 and Elden Ring 0.9.15.
This is the source of the offline/read-only Windows boss-tracker beta. It does not modify saves or inject code into the games. Do not use with active anti-cheat. Game-specific compatibility requires live offline verification.

## Build
Two independent Rust crates, no third-party Cargo dependencies, edition 2021. Rust 1.101.0 was used for the beta. Run from a terminal:
```sh
rustup toolchain install 1.101.0
cd ds
cargo +1.101.0 test --locked --offline
cargo +1.101.0 build --release --locked --offline
cd ../er
cargo +1.101.0 test --locked --offline
cargo +1.101.0 build --release --locked --offline
```
Native Windows MSVC builds require the Visual C++ build tools. For the exact beta cross-compilation environment, use Linux x86-64 and:
```sh
rustup target add --toolchain 1.101.0 x86_64-pc-windows-gnullvm
# Download official LLVM-MinGW 20260616 UCRT Ubuntu 22.04 x86-64 archive.
# SHA256: 534b92e067b22a6b4441f48ae9240a3341b17825d04d577eab0cf85c44b4deda
tar -xf llvm-mingw-20260616-ucrt-ubuntu-22.04-x86_64.tar.xz
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$PWD/llvm-mingw-20260616-ucrt-ubuntu-22.04-x86_64/bin/x86_64-w64-mingw32-clang"
for crate in ds er; do
  (cd "$crate" && cargo +1.101.0 build --release --locked --offline --target x86_64-pc-windows-gnullvm)
done
```
LLVM-MinGW release: https://github.com/mstorsjo/llvm-mingw/releases/tag/20260616

The source package is intentionally separate from the portable Windows distribution: portraits, launch scripts, user profiles and game installations are not included. The UI code and factual game mappings are included. Original project code is MIT-licensed; portraits, third-party materials and game marks are excluded from this grant.

## Tests and provenance
Private logs were not exported. The 13 text regression fixtures are synthetic examples reconstructed from numeric mapping IDs; original randomizer options, filenames, seeds and locations were removed. Canonical boss names are retained solely where a test checks tracker behavior. The one DCX test now constructs a synthetic compressed event without any game file. Regression fixtures are sanitized; the current beta includes shared widget language, unified graceful shutdown and optional DS1/DS3 wide roulette sources (above: 2560 × 154; icons only: 2560 × 92; stats only: 900 × 90; combined: 1920 × 150). Archived game assets, saves, logs, cache and user settings are excluded. Static Elden Ring tables are factual identifiers, canonical names and mappings required by the program; the mapping is limited to factual identifiers and game labels; third-party rights are not granted by the code license.

Linux regression results: DS 228 passed / 2 ignored, ER 164 passed / 1 ignored. Ignored cases are not counted as successes. See source manifest for beta executable hashes and build status. This is not a substitute for offline live-game validation.

Optional isolated Linux integration test (52 HTTP assertions; free localhost port 17847 and a built DS executable required): from the repository root, run `python3 ds/research/qa-wide-http.py ds/target/debug/endinsy-pixel-souls`. The test uses synthetic logs, a temporary executable directory and manual test marks; it does not read or modify a game.
