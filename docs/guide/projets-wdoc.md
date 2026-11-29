# Ouvrir, enregistrer et transporter un projet WDoc

`game.wdoc` contient le projet complet. Les fichiers `src`, `include`, `assets`, `pixelronin.json` et `README.md` du dossier de travail en sont une projection éditable. Le répertoire `build` contient les résultats de compilation. Pour transporter vos sources, enregistrez puis copiez `game.wdoc`. Vous pouvez le lire dans un lecteur WDoc pour consulter sa couverture et ses pièces jointes.

```sh
pixelronin save
pixelronin open game.wdoc ../copie
pixelronin history
pixelronin restore IDENTIFIANT_DE_REVISION ../ancienne-version
```

`open` crée un nouveau dossier. `history` affiche les empreintes et dates des révisions de contenu, dans l’ordre de l’archive. `restore` écrit une nouvelle copie qui contient l’ancienne version des fichiers et conserve les révisions. Les modifications locales sont enregistrées par `save` et par `build`. Deux enregistrements identiques conservent le même historique.

## Conflit après une modification externe

Si `game.wdoc` a changé depuis son ouverture et que la projection diverge, le CLI signale un conflit. Conservez le dossier contenant vos modifications. Ouvrez le WDoc externe dans un nouveau dossier, comparez les deux versions, reportez vos changements dans ce nouveau dossier et lancez `pixelronin save`. Une écriture réussie remplace l’archive atomiquement.

## Format lu et produit

Les documents PixelRonin suivent WDoc 0.1. `index.html` est la couverture. Les fichiers du jeu vivent sous `wdoc-attachment/project/`. `manifest.json` inventorie les fichiers originaux par SHA-256 en base64url. Les révisions de contenu utilisent l’empreinte canonique du scope WDoc et le préfixe `revisions/`. Les empreintes contrôlent l’intégrité des fichiers. Le profil d’édition prend en charge les projets locaux non signés. Un document de projet sans manifeste peut être ouvert puis migré par `save`. Le CLI signale les signatures, les brouillons de formulaires ou l’historique Git embarqué pour permettre leur traitement dans WDoc.

Les ressources binaires restent dans l’archive. Le lecteur vérifie chaque ZIP avant la décompression, puis les tailles réelles et les CRC. Les limites de ce profil sont 1 000 entrées, 10 Mo par fichier et 30 Mo décompressés au total, révisions comprises. Si ces limites sont atteintes, vos fichiers de travail restent disponibles.
