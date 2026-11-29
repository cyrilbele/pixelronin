# Programmer le jeu en C

Incluez `pixelronin.h` et définissez `int main(void)`. L’initialisation ngdevkit prépare les sections de données et la pile. PixelRonin charge les couleurs des atlas dans les palettes 1 et 2 de la banque matérielle active. Le point d’entrée suivant affiche la première tuile de sprite au centre et la déplace vers la droite.

```c
#include "pixelronin.h"
int main(void) {
    int16_t x = 152;
    pr_init();
    pr_sprite(1, x, 104, 0, 1, 0);
    for (;;) {
        pr_vblank();
        PrInput pad = pr_input();
        if ((pad.held & PR_RIGHT) && x < 304) ++x;
        pr_move(1, x, 104, 1);
    }
}
```

| Fonction ou type | Utilisation |
|---|---|
| `pr_vblank()` | Attend la prochaine interruption verticale et retourne un compteur modulo 65 536. |
| `pr_input()` | Lit P1 et Start. `held`, `pressed` et `released` permettent de distinguer une pression de son maintien. Lisez une fois par image. |
| `pr_sprite`, `pr_strip`, `pr_move`, `pr_hide` | Dessinent ou déplacent une colonne 1 à 381. Une colonne accepte jusqu’à 32 tuiles. Les coordonnées sont relatives à la fenêtre visible. |
| `pr_fix`, `pr_text`, `pr_number` | Dessinent au premier plan dans la grille 40 × 28. Le texte utilise les numéros logiques ASCII de l’atlas FIX. |
| `pr_background`, `pr_palette` | Écrivent la couleur du fond ou les 16 mots d’une palette numérotée de 0 à 255 dans la banque active. |
| `PrSpritePool`, `pr_alloc` | Allouent dans un intervalle prédéfini. La valeur zéro indique l’épuisement. |
| `PrAnimation`, `pr_animate` | Choisissent une tuile en fonction du compteur, du nombre de poses et de la durée de chaque pose. |
| `PrBox`, `pr_overlap` | Testent deux rectangles. Deux bords qui se touchent seuls laissent le jeu se poursuivre. |
| `pr_random`, `pr_score_add` | Produisent un aléa reproductible à partir d’une graine de 16 bits, et une addition de score saturée à 65 535. |
| `pr_sound` | Envoie une commande au processeur Z80. Le pilote fourni utilise le générateur SSG du YM2610 pour le départ, le bonus et la collision. |

`src/main.c` de Ronin Dodge montre comment alterner les scènes titre, jeu et fin de partie. Le compilateur prend aussi en charge les autres fichiers `.c` sous `src` et les en-têtes sous `include`. Le projet est freestanding. Les entiers de taille fixe, `memcpy` et `memset` sont disponibles. Le compilateur réserve au moins 4 Kio à la pile du 68000 sous les adresses utilisées par le BIOS.

## Chronométrer une scène

`PrScene` conserve l’identifiant et l’instant d’entrée. Appelez `pr_scene_enter(&scene, id, tick)` au changement de scène et `pr_scene_age(&scene, tick)` pour connaître son âge en VBlank modulo 65 536. Cette structure tient dans quatre octets et se stocke avec l’état du jeu.

```c
PrScene intro;
pr_scene_enter(&intro, 0, 65534);
uint16_t age = pr_scene_age(&intro, 3); /* cinq VBlank écoulés */
```
