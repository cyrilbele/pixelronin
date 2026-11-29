# Sources des outils macOS arm64

`recipe.tar.gz` contient le dépôt ngdevkit-toolchain à la révision `5479fbf10bfb214e1476412c62013244447a9f18`, avec ses correctifs. Les formules des bouteilles et des six bibliothèques locales se trouvent sous `recipes/`. Les archives référencées par `sources.json` sont regroupées dans le fichier compagnon livré avec le SDK.

Pour refaire les outils, extrayez `recipe.tar.gz`, installez les dépendances de construction indiquées par les deux formules ngdevkit puis lancez GNU Make dans le dépôt extrait. Indiquez le chemin absolu du dossier `archives` du paquet de sources.

```sh
gmake install-ngbinutils install-nggcc install-ngsdcc \
  prefix="$PWD/out" LOCAL_PACKAGE_DIR="/chemin/vers/archives"
```

La recette emploie les en-têtes de newlib 4.0.0 pour construire libgcc. Pour reconstruire ngdevkit, consultez le README macOS de l’archive `ngdevkit-source.tar.gz` et sa formule. Le script `relocate-toolchain.py` sélectionne les exécutables et bibliothèques nécessaires et remplace les références Mach-O vers Homebrew par des chemins relatifs. Il applique une signature locale ad hoc aux fichiers modifiés. Le profil livré compile des programmes C freestanding.

Pour obtenir un environnement de développement à partir des bouteilles vérifiées, exécutez `python3 scripts/bootstrap-macos.py` à la racine du dépôt. Le manuel `developpement` indique les autres dépendances de développement.

Cette livraison a utilisé gettext 1.0, GMP 6.3.0, isl 0.27, MPC 1.3.1, MPFR 4.2.2 et zstd 1.5.7 révision Homebrew 1. La distribution extraite n’a pas besoin d’une installation Homebrew pour compiler les jeux.

Le bootstrap utilise par défaut les six bibliothèques dynamiques prérelocalisées de `host-libs-macos-arm64.tar.gz`. Le manifeste `host-libs.json` fixe les empreintes de l’archive et de chaque dylib. Les recettes et les sources de ces versions sont incluses dans le paquet compagnon. Les bibliothèques installées sur le Mac de développement n’interviennent pas dans ce chemin.

Pour vérifier les sources de binutils sur un Mac Apple Silicon équipé des Command Line Tools, indiquez le kit extrait et le paquet compagnon au script suivant. Il reconstruit `as`, `ld`, `nm`, `objcopy` et `size` dans un dossier temporaire, les substitue dans une copie du kit, puis compare le ZIP de la démo recompilée à celui livré.

```sh
python3 scripts/check-toolchain-sources.py --kit dist/PixelRonin-macOS-arm64 \
  --sources dist/PixelRonin-toolchain-sources.tar --output .work/binutils.json
```

L’option `--full` reconstruit aussi le pilote GCC, son compilateur C `cc1`, l’assembleur Z80 et son éditeur de liens. Elle utilise les bibliothèques de développement GMP, MPFR, MPC et isl du Mac et les en-têtes Boost demandés par la configuration de SDCC. `--brew-prefix` indique le préfixe de ces bibliothèques. `--boost-include` désigne le dossier qui contient `boost/`. Les objets de démarrage et les bibliothèques cibles 68000 proviennent du kit testé. Le mode complet produit une cartouche avec les neuf exécutables reconstruits.

```sh
python3 scripts/check-toolchain-sources.py --full --kit dist/PixelRonin-macOS-arm64 \
  --sources dist/PixelRonin-toolchain-sources.tar --boost-include /chemin/vers/include \
  --output .work/outils-croises.json
```
