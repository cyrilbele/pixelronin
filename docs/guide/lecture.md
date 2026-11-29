# Jouer, capturer une image et enregistrer un replay

`pixelronin play` ouvre le dernier build dans une fenêtre macOS. La taille initiale correspond à trois pixels d’écran pour un pixel de la console. Le lecteur garde des pixels entiers lorsque la fenêtre est assez grande. Une perte de focus suspend l’avancement. Les boutons P et R mettent en pause et redémarrent la machine.

```sh
pixelronin play --cart /chemin/jeu.zip
pixelronin render --frame 120 --out image.png
pixelronin web --out lecteur.html
```

Le HTML contient le module WASM, le BIOS libre et la cartouche. Il s’ouvre depuis le disque sans serveur. **Jouer** active aussi WebAudio. Les flèches, Espace/Z et Entrée pilotent le jeu. Vous pouvez utiliser les commandes tactiles ou une manette prise en charge par le navigateur. **Importer une ROM** remplace la cartouche après vérification. **Exporter la ROM** enregistre les octets du paquet actif. Pour recompiler du C, revenez au CLI sur le Mac.

## Replay déterministe

Un replay JSON version 1 est une suite de changements d’état appliqués avant l’image indiquée. Les images commencent à 1. L’état est maintenu jusqu’à l’événement suivant. `buttons` combine les bits Haut 1, Bas 2, Gauche 4, Droite 8, A 16, B 32, C 64, D 128 et Start 256. Un SHA-256 de cartouche facultatif lie le replay à un build précis.

```json
{"schema":1,"events":[{"frame":20,"buttons":16},{"frame":21,"buttons":0},{"frame":40,"buttons":8},{"frame":65,"buttons":0}]}
```

```sh
pixelronin render --frame 120 --replay parcours.json --out partie.png
pixelronin check --hardware --frames 600 --replay parcours.json --json
```

Le CLI renvoie l’empreinte du framebuffer RGBA brut en plus du chemin PNG. Cette empreinte permet une comparaison exacte sur les deux lecteurs. `check` mesure les cycles 68000, les colonnes sprites par ligne et les réinitialisations du watchdog pendant les images effectivement exécutées.

## Enregistrer les commandes du Mac

```sh
pixelronin play --record partie.json
pixelronin play --replay partie.json
pixelronin render --frame 180 --replay partie.json --out partie-180.png
```

Quittez avec Échap pour enregistrer le replay. Une remise à zéro pendant l’enregistrement recommence sa chronologie. `--frames N` arrête la session après N images émulées. Dans le navigateur, ouvrez « Rejouer des entrées » et chargez le même JSON. Les manettes standard utilisent la croix ou le stick gauche et les boutons de façade. Le test automatique couvre les entrées rejouées et le clavier. La matrice de validation précise l’état des essais de périphériques physiques.
