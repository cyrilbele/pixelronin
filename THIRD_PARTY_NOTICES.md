# Composants et licences de PixelRonin 0.1

Le kit macOS, le lecteur autonome et les ROM de démonstration utilisent les composants ci-dessous. Le dossier `licences` de la distribution contient les textes des auteurs. Le lecteur HTML permet aussi de télécharger les notices et les sources du BIOS. Les fichiers utilisateurs C et PNG sont conservés tels quels dans WDoc.

| Composant | Utilisation | Licence et provenance |
|---|---|---|
| Geolith, révision `138ce218` | Émulation MVS dans le module WASM | BSD-3-Clause. Musashi 4.60 et le Z80 ont leurs propres notices MIT. YMFM utilise BSD-3-Clause. [Sources](https://github.com/libretro/geolith-libretro/tree/138ce218fd8ce43c39473f6495a0b4c0a6b61b6e) |
| ngdevkit, révision `6962480` | BIOS AES/MVS de remplacement, zoom, démarrage et script d’édition de liens | LGPL-3.0-or-later. Les licences, sources complètes de cette révision et objets permettant de refaire les liens accompagnent la distribution. [Sources](https://github.com/dciabrin/ngdevkit/tree/6962480b4aaab53c85235a383ff6ab8d59330bc1) |
| ngdevkit-toolchain, révision `5479fbf` | Recette et correctifs des exécutables croisés | LGPL-3.0-or-later pour la recette, licences amont pour les outils. [Recette](https://github.com/dciabrin/ngdevkit-toolchain/tree/5479fbf10bfb214e1476412c62013244447a9f18) |
| GCC 15.3.0 et binutils 2.44 | Compilateur C, assembleur, éditeur de liens et outils d’inspection | GPL-3.0-or-later pour les exécutables. Les fichiers de libgcc portant l’exception GCC Runtime Library Exception 3.1 incluent cette exception. [GCC](https://gcc.gnu.org/onlinedocs/libstdc++/manual/license.html) · [binutils](https://sourceware.org/binutils/) |
| SDCC 4.4.0, SDAS et SDLD | Assemblage et édition de liens Z80 | GPL-3.0-or-later pour les outils SDAS/SDLD utilisés. Les sources complètes de la distribution SDCC accompagnent le kit de sources. [SDCC 4.4.0](https://sourceforge.net/projects/sdcc/files/sdcc/4.4.0/) |
| gettext 1.0, GMP 6.3.0, MPC 1.3.1, MPFR 4.2.2, isl 0.27, zstd 1.5.7 | Bibliothèques dynamiques locales des compilateurs sur le Mac de validation | Avis amont et recettes Homebrew dans les sources des outils. libintl utilise la LGPL, GMP LGPL-3.0-or-later ou GPL-2.0-or-later, MPC/MPFR LGPL-3.0-or-later, isl MIT et zstd BSD-3-Clause ou GPLv2. [gettext](https://www.gnu.org/software/gettext/) · [GMP](https://gmplib.org/) · [MPC](https://www.multiprecision.org/mpc/) · [MPFR](https://www.mpfr.org/) · [isl](https://libisl.sourceforge.io/) · [zstd](https://github.com/facebook/zstd) |
| Wasmtime 36.0.23 et Cranelift | Exécution native du noyau WASM | Apache-2.0 WITH LLVM-exception. [Wasmtime](https://github.com/bytecodealliance/wasmtime) |
| Rust-SDL2 0.38.1 et SDL 2.26.4 | Fenêtre, audio et périphériques | Bindings MIT, SDL zlib. SDL est lié statiquement au CLI macOS. [Rust-SDL2](https://github.com/Rust-SDL2/rust-sdl2) · [SDL](https://github.com/libsdl-org/SDL) |
| Bibliothèque standard Rust et dépendances Cargo | CLI et noyau portable | `Cargo.lock` fixe les versions. `licences/cargo-index.md` liste chaque paquet pour les cibles livrées et `licences/rust-standard` conserve les avis du compilateur Rust 1.90.0. [Rust](https://www.rust-lang.org/policies/licenses) |
| WDoc 0.1 | Format de document et validateur de référence de l’intégration | Projet WDoc sous MIT. PixelRonin implémente le profil de projet local en Rust. [WDoc](https://github.com/wdoc-info/monorepo) |

Les dessins de Ronin Dodge, ses glyphes, le jeu C et le pilote sonore ont été réalisés pour cet exemple. L’icône et la planche PixelRonin proviennent du brief fourni. Les ROM de jeu et le BIOS de développement distribués sont identifiés par empreinte. MAME reste un outil indépendant de validation. ppu.toys, sous MIT, a servi de référence pour la boucle CLI et le manuel. [MAME](https://github.com/mamedev/mame) · [ppu.toys](https://github.com/LioraLabs/ppu.toys)

## Sources et reconstruction

L’archive `PixelRonin-toolchain-sources.tar` contient les archives amont, les recettes Homebrew utilisées, les correctifs ngdevkit et le script de relocalisation. `third_party/toolchain/sources.json` fixe les empreintes. La version binaire comprend aussi le code source d’adaptation du noyau, le runtime du SDK, les exemples et les instructions de reconstruction. La compilation d’un jeu avec le kit extrait fonctionne sans réseau.

Chaque build fournit `relink.zip` avec les objets du jeu et les tables générées. Le manuel de développement donne la commande pour les relier au runtime ngdevkit de votre choix. Le ZIP d’export MAME contient aussi les sources et licences du BIOS.
