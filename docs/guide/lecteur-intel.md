# Jouer avec le lecteur macOS Intel

L’archive `PixelRonin-lecteur-macOS-x86_64.tar.gz` contient le binaire x86_64, Ronin Dodge et son replay. Ses commandes de lecture, de capture, de diagnostic, d’export et de documentation fonctionnent avec une cartouche déjà compilée. Le kit de développement Apple Silicon contient le compilateur de jeux C.

Extrayez l’archive. Dans le dossier obtenu, lancez la fenêtre de jeu avec les commandes suivantes.

```sh
export PATH="$PWD/bin:$PATH"
pixelronin play --cart examples/Ronin-Dodge.zip
```

Utilisez **Espace** pour commencer et les flèches pour vous déplacer. **P** met le jeu en pause, **R** redémarre la cartouche et **Échap** ferme la fenêtre.

```sh
pixelronin render --cart examples/Ronin-Dodge.zip --replay examples/replay.json --frame 90 --out ronin.png
pixelronin check --hardware --cart examples/Ronin-Dodge.zip --frames 430 --replay examples/replay.json
pixelronin docs search manette
```

Le dossier `manuel` contient le sommaire et les pages Markdown. L’archive fournit aussi la version HTML autonome, le WDoc avec les sources du jeu et les objets permettant de refaire ses liens.

Le binaire x86_64 a fait l’objet d’essais sur un Mac Apple Silicon avec Rosetta. **Mac Intel physique • NOT TESTED.** Les textes de licence accompagnent le lecteur dans `licences`.
