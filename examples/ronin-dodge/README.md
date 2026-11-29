# Ronin Dodge

Traversez le col au crépuscule. Les flèches déplacent le rōnin, les shurikens terminent la manche et chaque sceau doré rapporte 25 points. Appuyez sur A ou Start pour commencer ou rejouer. Au clavier, Z et la barre d’espace correspondent à A. Entrée correspond à Start.

Modifiez `src/main.c`, puis lancez `pixelronin build` et `pixelronin play`. Pour un premier changement visible, remplacez `25` par `50` dans le calcul du bonus. Le jeu réserve les colonnes de sprites 1 à 20 au paysage, 24 et 25 au personnage et 32 à 41 aux objets.

Les deux atlas PNG sont originaux. Les 14 premières rangées de `assets/sprites.png` dessinent le décor. Le personnage et les objets occupent les deux rangées suivantes. Dans `assets/fix.png`, les 160 premières tuiles comprennent la police ASCII et la suite forme l’écran titre. Le fichier `pixelronin.json` sélectionne les atlas et impose la palette stricte.

`pixelronin docs search palette` retrouve les règles de conversion. `pixelronin docs show sdk-c` affiche les fonctions de dessin, d’entrée et de collision utilisables dans un jeu.
