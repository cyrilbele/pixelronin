# Trouver les licences et les sources

`THIRD_PARTY_NOTICES.md` dresse l’inventaire des composants de la distribution. Dans le kit extrait, ouvrez `licences/cargo-index.md` pour les versions et les textes associés aux dépendances Rust. Le code du cœur Geolith, les BIOS de remplacement ngdevkit et leur archive de sources accompagnent la distribution.

Le lecteur HTML offre un lien « Licences et sources du BIOS » en bas de page. Il fonctionne après déconnexion, comme le jeu. L’export pour MAME contient également les licences et les sources du BIOS libre avec lequel ses deux configurations sont vérifiées.

Le fichier compagnon `PixelRonin-toolchain-sources.tar` contient les sources du compilateur m68k, des outils Z80 et de leurs bibliothèques, ainsi que les recettes utilisées pour les construire et les relocaliser. Le jeu de démonstration utilise son propre code C, ses graphismes et ses effets sonores.

Pour remplacer le runtime ngdevkit lors de l’édition de liens d’un projet, utilisez les objets fournis par le build dans `relink.zip`. La page `developpement` décrit les commandes.
