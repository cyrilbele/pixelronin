# Préparer les sprites et la couche FIX

Placez vos images PNG sous `assets/`. Dans `pixelronin.json`, `sprites` sélectionne l’atlas de sprites et `fix` l’atlas du premier plan. Le compilateur parcourt les tuiles de gauche à droite, puis de haut en bas. Les dimensions de l’image doivent être des multiples de 16 pour les sprites et de 8 pour FIX. Les animations utilisent plusieurs tuiles dans le même atlas.

## Transparence et palette

Chaque atlas partage une palette de 15 couleurs visibles. Un pixel de valeur alpha 0 laisse apparaître la couche inférieure. Un pixel de valeur alpha 255 dessine sa couleur, y compris le noir. Un alpha intermédiaire produit une erreur avec les coordonnées du pixel. Les couleurs visibles sont ramenées à 5 bits par composante.

En mode `strict_palette: true`, la seizième couleur visible déclenche une erreur avec le fichier et la position. Avec `false`, un découpage médian pondéré construit une palette déterministe de 15 couleurs. `report.json` indique le nombre de couleurs d’origine en RGB555 et le nombre utilisé. Au démarrage, `pr_init` charge les sprites dans la palette 1 et FIX dans la palette 2 de la même banque matérielle. Chaque banque contient 256 palettes de 16 entrées. `pr_palette` permet de colorer plusieurs instances du même motif.

## Tuiles et retournements

Les sprites sont stockés en plans de bits dans les ROM C1 et C2. Le packing réutilise les motifs identiques et leurs retournements horizontaux ou verticaux. FIX est stocké dans S1 et réutilise uniquement les motifs identiques. L’API accepte le numéro logique dans l’atlas même après déduplication. La tuile physique zéro reste transparente.

Un sprite Neo Geo est une colonne de 16 pixels. `pr_strip` assemble plusieurs tuiles en hauteur et `pr_move` change la position de toute la colonne. Les colonnes de numéro supérieur recouvrent les précédentes. FIX recouvre tous les sprites. La fenêtre visible mesure 320 × 224 pixels. Utilisez une marge si l’image doit rester lisible sur un tube cathodique.
