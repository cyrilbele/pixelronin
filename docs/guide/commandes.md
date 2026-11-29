# Référence du CLI

`pixelronin --help` liste les commandes. `pixelronin <commande> --help` affiche ses options. Les chemins relatifs d’export ou de capture partent du répertoire courant. `--project DOSSIER` sélectionne le dossier de travail WDoc. Les commandes de lecture acceptent aussi `--cart jeu.zip`.

| Commande | Résultat |
|---|---|
| `new DOSSIER --template ronin-dodge` | Crée un dossier neuf contenant le jeu C, les PNG et son WDoc. |
| `open FICHIER.wdoc DOSSIER` | Ouvre les sources et les pièces jointes dans un dossier neuf. |
| `save`, `history`, `restore REVISION DOSSIER` | Enregistre, liste les révisions, restaure la révision dans une nouvelle copie. |
| `build` | Enregistre les sources, compile C et Z80 et publie le dernier build réussi. |
| `inspect` | Affiche le manifeste, les tailles et les empreintes. Depuis un projet, ajoute les informations de compilation. |
| `play` | Lance la fenêtre Mac avec les options `--mute`, `--frames N`, `--replay ENTREES.json` et `--record SORTIE.json`. |
| `render --frame N --out capture.png` | Rend les N premières images. `--replay` fournit les entrées pour cette capture. |
| `web --out jeu.html` | Écrit un lecteur autonome avec la cartouche et le module WASM. |
| `check --hardware --frames N` | Contrôle les puces puis mesure N images. Accepte `--replay`. |
| `export --target PROFIL --out FICHIER` | Écrit le ZIP `mvs-linear-v1`, le fichier `neosd` ou le paquet `mame`. |
| `docs list`, `docs show PAGE`, `docs search MOTS` | Liste les pages, affiche le Markdown ou cherche les mots dans le manuel. |
| `docs export DOSSIER` | Copie toutes les pages Markdown du binaire dans un nouveau dossier. Ouvrez le sommaire `README.md` pour naviguer entre elles. |
| `doctor` | Vérifie la présence du compilateur embarqué et affiche la version et l’empreinte du noyau. |

## Intégration à un outil

`--json` est une option globale. Le CLI imprime un seul objet JSON UTF-8 sur la sortie standard pour les commandes et les erreurs d’arguments. Une réussite comporte `schema: 1`, `ok: true`, `command` et `data`. Une erreur de commande comporte `ok: false`, `error` et `code`. Le diagnostic matériel en échec conserve ses mesures dans `data`.

| Code de sortie | Signification |
|---:|---|
| 0 | Commande exécutée. Un budget dépassé sans reset du watchdog peut produire un avertissement. Une recherche documentaire vide renvoie une liste vide. |
| 1 | Données, fichiers, compilation, conflit ou environnement invalides. |
| 2 | Arguments de ligne de commande invalides. |
| 3 | Le contrôle matériel émulé a relevé une erreur, par exemple un reset watchdog. |

```sh
pixelronin --json docs search "sprites palette"
pixelronin --project demo --json inspect
pixelronin --project demo --json check --hardware --frames 430
```

La recherche ignore les accents et la casse. Chaque mot doit figurer dans la page ou ses mots-clés. Le résultat contient son identifiant, son titre, un extrait et le numéro de ligne Markdown correspondant. Pour conserver une page, utilisez par exemple `pixelronin docs show sdk-c > mon-guide-c.md`.
