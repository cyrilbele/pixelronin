# PixelRonin SDK

**New games. Legendary hardware.** Créez un jeu Neo Geo en C, compilez ses six ROM et jouez à la même cartouche sur Mac, dans un navigateur ou dans MAME. Le kit macOS arm64 contient le compilateur 68000, les outils Z80, le lecteur et le manuel français. Le projet se transporte dans un fichier WDoc.

## Jouer tout de suite

Dans la distribution extraite, ouvrez **`examples/Ronin-Dodge.html`**. Cliquez sur **Jouer**, puis appuyez sur **Espace** ou **Entrée** pour commencer. Les flèches déplacent le ronin. Évitez les shurikens et attrapez les sceaux dorés. Un nouvel appui sur A relance la partie après une collision. L’HTML fonctionne hors ligne et permet de récupérer le ZIP exact depuis **Exporter la ROM**.

## Créer et compiler sur Mac

Extrayez `PixelRonin-macOS-arm64.tar.gz`, ouvrez un terminal dans le dossier extrait et lancez les commandes suivantes. La cible vérifiée est macOS 26 sur Apple Silicon. Les outils de compilation fournis demandent macOS 26 ou ultérieur.

Après assemblage depuis les sources, le dossier `dist/` contient les archives et une copie du kit déjà extraite.

```sh
export PATH="$PWD/bin:$PATH"
pixelronin doctor
pixelronin new demo --template ronin-dodge
cd demo
pixelronin build
pixelronin play
```

Le paquet `PixelRonin-lecteur-macOS-x86_64.tar.gz` permet de lire une cartouche déjà compilée. Son binaire a été vérifié sous Rosetta sur Apple Silicon. Le [guide du lecteur Intel](docs/guide/lecteur-intel.md) indique les commandes et l’état du test sur Mac Intel physique.

Modifiez `src/main.c` ou les PNG sous `assets/`, puis relancez `pixelronin build`. Cette commande enregistre les sources dans `game.wdoc`. Le dernier build réussi reste disponible quand le compilateur signale une erreur.

```sh
pixelronin render --frame 120 --out titre.png
pixelronin check --hardware
pixelronin web --out jouer.html
pixelronin export --target neosd --out demo.neo
pixelronin export --target mame --out verification.zip
```

`check --hardware` mesure les ressources de la machine émulée. Le [rapport de validation](docs/rapport-validation.md) distingue les essais sur Mac, dans les navigateurs, dans MAME et sur console physique. **AES/MVS physiques et flashcart matérielle • NOT TESTED.**

## Consulter le manuel

Le CLI contient le Markdown complet. Ces commandes fonctionnent hors ligne et en dehors de tout projet.

```sh
pixelronin docs
pixelronin docs search palette transparence
pixelronin docs show graphismes
pixelronin docs export mon-manuel
pixelronin --json docs search "replay"
```

L’[index du manuel](docs/README.md) ouvre les mêmes pages en texte. Le [guide WDoc](docs/guide/projets-wdoc.md) décrit les sauvegardes, révisions, restaurations et conflits. Le [profil cartouche](docs/guide/cartouche.md) détaille les ROM P/C/S/M/V, le padding et l’export NeoSD.

## Développer le SDK

Le [guide de développement](docs/guide/developpement.md) décrit Rust, la reconstruction du noyau WASM et du kit macOS. Le lecteur natif et le navigateur exécutent le même module. Le [contrat machine](docs/guide/machine.md) fixe l’ABI, les entrées, le son et l’horloge.

La [décision d’architecture](docs/adr/0001-choix-du-sdk.md), le [suivi P0](TASKS.md), le [brief initial](PROMPT.md) et les [avis de tiers](THIRD_PARTY_NOTICES.md) accompagnent les sources. Le paquet compagnon `PixelRonin-toolchain-sources.tar` contient les sources du compilateur et de ses bibliothèques.
