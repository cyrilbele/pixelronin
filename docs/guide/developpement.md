# Compiler le SDK et ses outils

La distribution macOS fournit le kit exécutable. Le dépôt contient aussi le workspace Rust, le noyau WASM vérifié, les sources C originales du jeu, le cœur Geolith adapté aux cartouches et les sources ngdevkit du BIOS de développement.

Depuis un clone, Rust 1.90, CMake et les Command Line Tools de Xcode permettent de construire le CLI. Le module WASM livré est déjà embarqué dans le binaire. WASI SDK 25 sert à reconstruire ce module et n’est utilisé que pendant la construction du SDK.

```sh
cargo build --locked --release -p pixelronin
cargo test --locked --workspace
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
```

`WASI_SDK_PATH` pointe vers le répertoire contenant `bin/clang`, `bin/llvm-ar` et `share/wasi-sysroot`. Le script `scripts/build-kernel.sh` construit la cible Rust `wasm32-unknown-unknown` et vérifie que le module final n’importe aucune fonction du système hôte. Les deux lecteurs exécutent les mêmes octets WASM. Sur Mac, Wasmtime compile le module en code machine local. Dans le navigateur, le moteur WebAssembly du navigateur exécute ce module.

Pour modifier le compilateur m68k, utilisez la recette de la distribution dans `scripts`. Les fichiers `game.elf`, `game.map`, `game.sym`, `symbols.json`, `relink.zip` et `report.json` se trouvent près de `game.zip` dans le répertoire annoncé par `build`. Les objets de `relink.zip` permettent de refaire l’édition de liens avec une autre version du runtime ngdevkit.

## Recréer les outils de développement sur macOS arm64

La distribution binaire permet de compiler et jouer hors ligne. Pour reconstruire le SDK lui-même, la machine de développement utilise Rust 1.90.0 via rustup, les outils de ligne de commande Xcode, CMake, Node et Python 3.11 ou ultérieur. Le bootstrap utilise les six bibliothèques du compilateur présentes dans le dépôt et vérifie leur SHA-256.

```sh
python3 scripts/bootstrap-macos.py
export WASI_SDK_PATH="$PWD/.tools/wasi-sdk-25.0-arm64-macos"
export PIXELRONIN_TOOLCHAIN="$PWD/.tools/embedded"
sh scripts/build-kernel.sh
python3 scripts/cargo-build.py cli
```

La recette de livraison compile le CLI et sa bibliothèque SDL pour le processeur `apple-m1`. Elle remplace les chemins locaux du dépôt et des dépendances par des chemins stables. Une fois le cache Cargo rempli, la commande suivante reconstruit les sources dans un autre dossier, en mode Cargo hors ligne, et compare le SHA-256 du CLI macOS et du noyau WASM octet par octet.

```sh
python3 scripts/check-source-build.py --output .work/reconstruction.json
```

## Refaire les liens du jeu C

Décompressez le `relink.zip` du build, placez-vous dans le dossier extrait et lancez la commande suivante avec le chemin absolu du compilateur fourni. Le même jeu d’objets peut être relié à une copie modifiée du runtime, en remplaçant ses objets CRT et sa bibliothèque dans le sous-dossier `lib` de cette copie du compilateur.

```sh
sh relink-game.sh /chemin/vers/PixelRonin-macOS-arm64/toolchain jeu.elf
```

`jeu.elf.bin` contient les octets 68000 dans l’ordre du processeur. Le format P1 du profil ajoute des octets 0xFF jusqu’à 1 Mio puis permute chaque paire. Le programme de validation de livraison vérifie ce résultat contre le P1 de la démo.
