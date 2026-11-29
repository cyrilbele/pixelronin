# Rapport de validation de PixelRonin 0.1.0

Essais locaux du 29 novembre 2026 sur un Mac Apple M4 Pro, sous macOS 26.6.2. La cible de compilation native est le M1. Un Mac M1 physique distinct reste NOT TESTED. Le projet de référence est celui produit par `pixelronin new demo --template ronin-dodge`. Son titre est « Ronin Dodge » et son identifiant cartouche est `demo`.

| Cible ou contrôle | Résultat | Observation |
|---|---|---|
| Cartouche originale, compilateur m68k et Z80 | PASS | GCC 15.3.0, GNU binutils 2.44 et SDAS/SDLD 4.4.0 construisent les six puces. Deux projections WDoc aux chemins différents ont produit les mêmes huit artefacts, ELF, map et objets de relink compris. |
| Spike autonome dans MAME AES | PASS | 119 VBlank après 120 images. Quinze images de direction droite déplacent le sprite de x = 120 à x = 135. Les deux émulateurs retrouvent les mêmes 192 pixels occupés dans le rectangle (135, 90)–(150, 105). |
| Ronin Dodge dans MAME 0.289, modes AES et MVS | PASS | Six variables RAM identiques aux sept points de contrôle, y compris le score de 50 à la collision et la reprise à l’image 401. Le WAV indépendant contient un signal. |
| Bus 68000 et banques de palette | PASS | Le programme de sonde retrouve les 15 mots attendus dans les deux émulateurs, avec l’ordre des octets, les miroirs, l’en-tête P1 et le changement de banque palette. Une écriture de l’octet 0xAB donne le mot 0xABAB, puis 0xCD donne 0xCDCD. |
| Export NeoSD | PASS | Les 2 887 680 octets du fichier ont été comparés à la sortie du `romtool.py` ngdevkit verrouillé. |
| Noyau WASM et hôte natif | PASS | Import système nul. Six empreintes RGBA de référence, suivi du watchdog et signal PCM stéréo. |
| Fenêtre et sortie son natives | PASS | La vraie fenêtre SDL du Mac a exécuté 150 images avec la sortie audio ouverte. 140 800 paires stéréo et pic i16 de 10 921. |
| Manette | PASS sur périphérique SDL virtuel | Boutons numériques, diagonale, axe analogique et zone morte testés par l’API de manette SDL. Manette matérielle branchée • NOT TESTED. |
| Chrome 158.0.8127.38 et WebKit Playwright 26.4 | PASS | Fichier HTML ouvert avec `file://`, six images identiques à l’hôte Mac, détection des imports invalides, export du ZIP exact, replay, pause et reset. Aucune requête HTTP(S). |
| Safari 26.6.2 installé | PASS | Un banc d’essai sur 127.0.0.1 a servi le HTML livré sans en changer les octets. Le code exécuté dans Safari a contrôlé la première image de son Canvas, les six empreintes, le PCM et les commandes lecture/pause. WebDriver est désactivé sur ce Mac. La sortie physique des haut-parleurs dans Safari reste NOT TESTED. |
| WDoc | PASS | Le validateur officiel à la révision `ece3013` accepte le document initial, une révision, une restauration et une migration depuis un projet sans manifeste. Les tests Rust couvrent aussi corruption, conflits d’écriture, couverture personnalisée et octets binaires. |
| SDK C et import PNG | PASS | Tests hôte pour AABB, score, transitions, animation, entrées, RNG, allocation et débordement de compteur. Les deux atlas redessinés depuis le générateur original sont identiques aux PNG livrés. Les tests de packing décodent chaque pixel C et FIX et couvrent la transparence, les flips et la quantification. |
| Budgets et diagnostics | PASS | Une fixture de 99 colonnes signale la ligne 80 à l’image 2, limite 96. Une autre déclenche six resets en cinquante images, premier reset à l’image 8. Une sélection de banque P hors profil donne l’image 1, l’adresse 0x2FFFF0 et le PC 0x1810. Les deux erreurs donnent le code de sortie 3. |
| Diagnostic du CLI M1 livré sur 552 000 images | PASS | En 29 min 44 s, le replay a appliqué 13 800 changements de boutons. Aucun reset watchdog, aucune sélection de banque hors profil. L’image finale a pour SHA-256 `4689a20c73e9125f188f8fac2844f7af9d58f687b7c57d5f6300bcb5746f7bdd`. |
| Chrome à cadence réelle | PASS | Après 50 min 41 s, les pixels du Canvas et le PC 68000 de l’image 180 004 concordent avec le rendu natif. Zéro requête distante, zéro reset et 8 126 464 octets de mémoire WASM du début à la fin. WebAudio a émis 180 010 tampons, avec huit au maximum en attente de fin. [Relevé Chrome](validation/endurance-chrome.json) |
| WebKit 26.4 à cadence réelle | PASS | Après 33 min 48 s et 120 000 images, le Canvas et le PC 68000 concordent avec le rendu natif. Le test a observé 120 001 tampons WebAudio, sept au maximum en attente de fin, une mémoire WASM stable de 8 126 464 octets et zéro requête distante. [Relevé WebKit](validation/endurance-webkit.json) |
| SDL à cadence réelle, binaire du kit M1 | PASS | Le binaire de la distribution a joué 216 000 images en 1 h 00 min 50 s avec les pilotes SDL virtuels. Il a produit 202 752 000 paires stéréo, avec un pic de 10 921 et zéro reset. Les 13 champs de diagnostic de la dernière image concordent avec `render` sur le même replay. [Relevés natifs](validation/endurance.json) |
| SDL à cadence réelle, version de développement | PASS | L’exécutable arm64 archivé au début des essais a joué 552 000 images en 2 h 35 min 29 s avec les pilotes SDL virtuels. Il a produit 518 144 000 paires stéréo et zéro reset watchdog. Les huit champs qu’il exposait à la dernière image, dont le PC 68000 et les cycles hors STOP, concordent avec le diagnostic du binaire livré sur les mêmes 13 800 entrées. Les empreintes du CLI et du noyau identifient chaque version dans le relevé natif. |
| Kit extrait sur Mac et manuel autonome | PASS | Le test extrait le kit hors du dépôt, interdit le réseau au niveau de macOS et limite le `PATH` à `/usr/bin:/bin`. Il vérifie la tranche arm64 unique et la signature des 16 fichiers Mach-O, recompile le WDoc, le modèle neuf et le C copié du manuel, puis reconstruit P1 avec les objets de relink. Une copie isolée du CLI exporte les 13 pages Markdown à l’octet près, retrouve le guide des graphismes par recherche et produit la capture attendue. |
| Reconstruction du SDK | PASS | Après déplacement des sources dans un chemin extérieur avec espaces et accent, le CLI macOS et le module WASM reconstruits avec le cache Cargo hors ligne ont chacun la même empreinte SHA-256 que leur référence. Un clone Git neuf du commit `01a3879` a aussi reproduit ces deux fichiers et la cartouche complète. |
| Sources de la chaîne 68000 et Z80 | PASS | Les Command Line Tools d’Apple ont recompilé les neuf exécutables à partir du compagnon de sources, avec le réseau interdit par macOS. GCC 15.3.0, binutils 2.44 et les outils Z80 de SDCC 4.4.0 ont produit la même cartouche avec les bibliothèques cibles du kit. Le contrôle des cinq binutils seuls retrouve aussi les mêmes octets. [Neuf exécutables](validation/outils-croises.json) · [Binutils seuls](validation/binutils.json) |
| CI GitHub hébergée | NOT TESTED | Le workflow macOS arm64 est fourni et ses commandes s’exécutent localement. Aucun résultat de CI distante n’est revendiqué. |
| AES/MVS physiques, flashcart NeoSD, Linux, Windows | NOT TESTED | Aucune console ni cartouche matérielle n’a participé à cette session. La chaîne de compilation du jeu distribuée est arm64. Les étapes sur console sont dans le [manuel MAME et matériel](guide/mame.md). |

## Mesures sur la démo

Le replay de 430 images démarre la partie, effectue des déplacements, atteint l’écran de fin avec 50 points et redémarre avec le meilleur score conservé. L’image 90 présente x = 42, y = 170 et un score de 5. À l’image 430, la nouvelle partie est au tick 29 avec 2 points et un record de 50.

| Ressource | Relevé |
|---|---:|
| Programme avant padding P1 | 7 860 octets |
| RAM statique du programme, déterminée à l’édition de liens | 120 octets |
| Pilote Z80 avant padding | 401 octets |
| Atlas sprite | 320 tuiles logiques, 250 physiques, 15 couleurs visibles |
| Atlas FIX | 1 280 tuiles logiques, 183 physiques, 6 couleurs visibles |
| Maximum de colonnes activées | 27 à l’image 138 |
| Maximum sur une ligne | 23 à la ligne 170 de l’image 107 |
| Palettes contenant au moins un mot non nul | 2 dans la banque sélectionnée |
| Maximum 68000 hors STOP | 202 756 cycles à l’image 3 du démarrage |
| Pic PCM calculé par PixelRonin | 10 921 sur une échelle i16 |
| Pic WAV de MAME MVS | 9 676 sur une échelle i16, mixage à 48 kHz |

Une image compte nominalement 202 752 cycles 68000. Le cœur poursuit l’instruction engagée à la frontière d’une tranche. Le pic de démarrage de quatre cycles au-delà du nominal est une observation de l’émulateur. La taille de la pile utilisée en pointe reste sans mesure instrumentée.

## Captures et comparaison indépendante

Les [empreintes de référence](../tests/golden/frames.json) portent sur 320 × 224 × 4 octets RGBA dans l’ordre des lignes. Trois PNG issus du lecteur sont conservés avec les fixtures.

| Titre à l’image 120 | Partie à l’image 90 | Fin à l’image 400 |
|---|---|---|
| ![Titre Ronin Dodge](../tests/golden/titre-120.png) | ![Saut latéral du ronin](../tests/golden/jeu-90.png) | ![Fin de partie à 50 points](../tests/golden/fin-400.png) |

MAME et Geolith appliquent deux modèles de conversion de palette. Sur les sept captures, les 15 couleurs visibles se correspondent une à une, avec un écart maximal de 9 unités sur un canal RGB. Le rapport de l’oracle conserve les différences au même numéro d’image et à l’image suivante. Pour l’écran titre, la géométrie concorde à l’image 16. En jeu, le callback de capture MAME voit le raster correspondant à l’image publiée suivante de PixelRonin. À l’image 90, 315 pixels diffèrent au même numéro, puis aucun après alignement et conversion de palette. Le test fixe ces conventions avant la comparaison des sept captures. Les valeurs RAM se comparent au même numéro dans les deux modes.

Les mesures sont conservées avec la cartouche de référence. [Comparaison MAME](validation/mame.json) · [Sonde du bus](validation/bus.json) · [Spike VBlank](validation/spike.json) · [Diagnostics du CLI](validation/cli.json)

Le rapport des navigateurs contient les six empreintes par moteur. Les captures montrent la lecture du HTML autonome sur un écran de bureau et dans une fenêtre de 375 pixels de large. [Mesures des navigateurs](validation/navigateurs.json) · [Capture bureau](validation/lecteur-bureau.png) · [Capture mobile](validation/lecteur-mobile.png)

Les relevés de l’hôte et du validateur WDoc précisent les résultats et les empreintes de leurs entrées. [Tests hôte](validation/hote.json) · [Validateur WDoc](validation/wdoc.json) · [Reconstruction hors ligne](validation/reconstruction.json) · [Reconstruction depuis Git](validation/clone.json)

Le contrôle hors ligne donne la tranche native et la version minimale de macOS inscrite dans chaque exécutable et bibliothèque. Il identifie aussi les octets de la cartouche, du lecteur HTML, de l’export NeoSD et de P1 reconstruite. Le fichier `verification-distribution.json` qui accompagne l’archive ajoute son empreinte et le nombre de liens documentaires vérifiés. À côté de lui, `verification-reconstruction.json` compare l’archive complète à celle reconstruite depuis un clone Git neuf avec le même WDoc d’entrée et les mêmes relevés de validation. [Kit extrait et manuel embarqué](validation/kit-hors-ligne.json)

## Empreintes de référence

| Fichier | SHA-256 |
|---|---|
| ZIP joué par tous les lecteurs | `f334a97e53c8aa72ca66733d1aa2985bde06046469e5eb29bfcf729d6e246df3` |
| Export NeoSD | `de083991dbb10764568e722ac8739c0bd62fd44c7915bc7758bdc4b44e4f3c59` |
| Pixels du titre à l’image 120 | `0fbc12eea9ab6320a78f86058dbbb33d57febb23b984922e015c5e96c5ba6fbe` |
| Noyau WASM livré | `768f878ab60e68dbe5fa26294941e7026d6a64cbf62cc18565edc3bd6726da98` |
| CLI macOS arm64 livré | `9fab447b3400f4176ee4896fba635b71b5a70df9ece2d33421f670565cd0819a` |
| Lecteur autonome avec Ronin Dodge | `7d5600e475be0b828cf7d1af9c08d6fc90bd1ce576f5db72c0913bc4f4f930cc` |
| Paquet compagnon des sources de la chaîne | `43f8426877457793e0e5e0e57b8a551e642270e85b10283ef864de9f64d3d384` |

## Reproduire

Préparez les outils comme décrit dans le [guide de développement](guide/developpement.md). Dans les commandes Python utilisant des images, l’interpréteur doit disposer de Pillow 11.3.0. Les tests de navigateurs utilisent Playwright Core 1.59.1 et ses navigateurs locaux.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
mkdir -p .work
cc -std=c11 -Wall -Wextra -Werror -pedantic -Isdk/include tests/host/sdk.c sdk/src/logic.c -o .work/sdk-test
.work/sdk-test
python3 scripts/draw-demo.py --out .work/art
cmp examples/ronin-dodge/assets/sprites.png .work/art/sprites.png
cmp examples/ronin-dodge/assets/fix.png .work/art/fix.png
target/release/pixelronin new .work/demo
target/release/pixelronin --project .work/demo build
target/release/pixelronin --project .work/demo web --out .work/player.html
python3 scripts/check-cli.py --output .work/cli
python3 scripts/spike.py --output .work/spike
python3 scripts/bus-oracle.py --output .work/bus
mkdir -p .work/ngdevkit
tar xzf third_party/ngdevkit/ngdevkit-source.tar.gz -C .work/ngdevkit
python3 scripts/oracle.py --project .work/demo --output .work/oracle --romtool .work/ngdevkit/tools/romtool.py
npm ci --prefix tests/browser
tests/browser/node_modules/.bin/playwright-core install chromium webkit
node tests/browser/runner.mjs .work/player.html .work/browser chromium webkit
python3 scripts/safari-selftest.py .work/player.html --output .work/browser/safari.json
bun scripts/check-wdoc.mjs /chemin/vers/wdoc/monorepo .work/demo/game.wdoc .work/cli/*.wdoc
python3 scripts/package.py --project .work/demo
python3 scripts/check-source-build.py --output .work/reconstruction.json
/usr/bin/sandbox-exec -p '(version 1) (allow default) (deny network*)' "$(command -v python3)" scripts/check-distribution.py dist/PixelRonin-macOS-arm64.tar.gz --check-network-denied --output .work/distribution.json
python3 scripts/toolchain-sources.py --out dist/PixelRonin-toolchain-sources.tar
python3 scripts/check-toolchain-sources.py --kit dist/PixelRonin-macOS-arm64 --sources dist/PixelRonin-toolchain-sources.tar --output .work/binutils.json
```

La construction de jeux, le manuel et la lecture fonctionnent hors ligne avec le kit extrait. Les installations de dépendances ci-dessus concernent la reconstruction et la validation du SDK. Les commandes de création utilisent des dossiers neufs. Le kit macOS porte des signatures ad hoc, sans notarisation Apple.

Pour reconstruire les neuf exécutables de la chaîne croisée, ajoutez `--full` à la commande `check-toolchain-sources.py`. Ce contrôle utilise les bibliothèques de développement GMP, MPFR, MPC et isl et les en-têtes Boost pour configurer SDCC. Le contrôle local a utilisé Boost 1.87.0. Les options et les chemins sont décrits dans le fichier `source/third_party/toolchain/README.md` du kit. [Empreinte de l’archive Boost utilisée](https://archives.boost.io/release/1.87.0/source/boost_1_87_0.tar.bz2.json)

## Reproduire les essais d’endurance

Le parcours applique 13 800 changements d’entrées sur 552 000 images. Le test `play` utilise la cadence murale de la console et les pilotes vidéo et audio virtuels de SDL. Le diagnostic `check` calcule les mêmes images à la vitesse du processeur hôte. Les deux commandes enregistrent les durées, les empreintes et le résultat dans leur dossier de sortie.

```sh
cart="$(target/release/pixelronin --json --project .work/demo build | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["package"])')"
python3 scripts/endurance.py --cli target/release/pixelronin --cart "$cart" --mode play --output .work/endurance
python3 scripts/endurance.py --cli dist/PixelRonin-macOS-arm64/bin/pixelronin --cart "$cart" --mode play --frames 216000 --output .work/endurance-kit
python3 scripts/endurance.py --cli target/release/pixelronin --cart "$cart" --project .work/demo --mode check --output .work/endurance-diagnostic
node tests/browser/endurance.mjs .work/player.html .work/endurance/inputs.json target/release/pixelronin "$cart" 180000 .work/endurance-chrome
node tests/browser/endurance.mjs .work/player.html .work/endurance/inputs.json target/release/pixelronin "$cart" 120000 .work/endurance-webkit webkit
```

Les essais navigateur chargent le replay dans le lecteur HTML et laissent tourner le Canvas et WebAudio à cadence réelle. Ils demandent ensuite au CLI natif de rendre le numéro d’image effectivement observé et comparent l’empreinte des pixels et le compteur programme 68000. WebKit charge le HTML et le replay locaux avec les requêtes HTTP(S) bloquées, puis le banc d’essai active aussi son mode hors ligne. `PIXELRONIN_CHROME` peut désigner l’exécutable d’un Chrome déjà installé.
