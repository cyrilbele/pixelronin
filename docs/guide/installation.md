# Installer le SDK hors ligne

Décompressez l’archive `PixelRonin-macOS-arm64` dans un dossier accessible en écriture. Gardez `bin`, `toolchain`, `docs` et `licences` ensemble. Depuis le dossier extrait, la commande suivante rend le CLI disponible dans le terminal courant.

```sh
export PATH="$PWD/bin:$PATH"
pixelronin --version
pixelronin doctor
pixelronin docs search sprites
```

`doctor` indique l’emplacement des outils de compilation. Le compilateur fonctionne hors ligne. Le lecteur, la recherche documentaire et la lecture d’un ZIP compilé fonctionnent aussi depuis le binaire seul. Si la sortie audio du Mac est indisponible, lancez `pixelronin play --mute`.

Le kit natif cible les Mac Apple Silicon à partir du M1, sous macOS 26 ou ultérieur. Les compilateurs et le lecteur s’exécutent directement en arm64. La construction du SDK depuis les sources est décrite dans `pixelronin docs show developpement`.

## Utiliser une autre copie de la toolchain

`PIXELRONIN_TOOLCHAIN` désigne un répertoire à la même structure que `toolchain` dans le kit. Il contient `bin`, `include`, `lib` et les bibliothèques dynamiques relocalisées de macOS. La clé de compilation prend en compte le contenu des outils, des bibliothèques et des en-têtes.
