# Créer et jouer à un premier jeu

Le SDK macOS Apple Silicon contient le compilateur C pour Motorola 68000, l’assembleur Z80, le lecteur, le BIOS libre, le modèle Ronin Dodge et ce manuel. Décompressez le kit puis ajoutez son répertoire `bin` au `PATH`. Vous pouvez aussi appeler le binaire par son chemin complet.

```sh
pixelronin new demo --template ronin-dodge
cd demo
pixelronin build
pixelronin play
```

Déplacez le rōnin avec les flèches. Espace, Z ou Entrée lancent la manche. Évitez les shurikens et attrapez les sceaux dorés. P met en pause, R redémarre la cartouche et Échap ferme la fenêtre. Une manette reconnue par SDL utilise la croix ou le stick gauche, A et Start.

## Modifier le C

Ouvrez `src/main.c`. Dans `update`, changez le bonus d’un sceau de `25` à `50`. Relancez `pixelronin build`. Le CLI enregistre la modification dans `game.wdoc`, compile les sources en instructions 68000 et indique le chemin du ZIP obtenu. `pixelronin play` ouvre le dernier build réussi. Pour enregistrer vos modifications avant de compiler, utilisez `pixelronin save`.

```sh
pixelronin render --frame 120 --out titre.png
pixelronin check --hardware
pixelronin web --out demo.html
pixelronin export --target neosd --out demo.neo
```

Double-cliquez sur `demo.html` pour jouer localement dans un navigateur. Le fichier réunit le lecteur et le même ZIP. Le bouton **Exporter la ROM** restitue ce ZIP. Pour savoir comment vérifier la cartouche dans un autre émulateur, ouvrez `pixelronin docs show mame`.
