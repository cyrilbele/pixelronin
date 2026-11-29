# Lire les résultats de validation

`pixelronin check --hardware` vérifie le profil de cartouche et exécute le jeu avec le cœur d’émulation. Les compteurs sont des mesures en émulation MVS à l’horloge maître de 24 MHz, soit 405 504 cycles maîtres par image. L’affichage progresse d’environ 59,1856 images par seconde. L’occupation CPU indique les cycles pendant lesquels le cœur 68000 était sorti de STOP. La pile et le timing électrique sur console nécessitent des mesures matérielles.

`report.json` donne la taille de la partie utile de P1, la RAM statique du programme liée par GCC, les couleurs utilisées et les tuiles packées. `check` rapporte la ligne la plus chargée, le nombre maximal de colonnes et les resets du watchdog sur la durée du replay. Les 96 colonnes par ligne et le budget global de 381 colonnes appartiennent au matériel. Un dépassement de ligne peut rendre des sprites invisibles.

Sur la cartouche de démonstration, le replay de 430 images atteint 50 points, redémarre puis affiche 2 points. Le lecteur macOS et le lecteur navigateur donnent les mêmes empreintes aux six captures de référence. MAME 0.289 retrouve les mêmes valeurs en RAM sur ses machines AES et MVS à sept jalons. L’export NeoSD a aussi été comparé octet par octet au convertisseur ngdevkit.

## Matériel

| Cible physique | État |
|---|---|
| Console AES et flashcart | NOT TESTED |
| Console MVS et flashcart | NOT TESTED |

Le protocole de contrôle physique se trouve dans `pixelronin docs show mame`. Le rapport de livraison du dépôt détaille les builds, replays et comparaisons effectivement exécutés.

Un diagnostic `unsupported_bank_select` indique que le jeu a écrit dans le sélecteur de banques programme du 68000 alors que le profil utilise une seule puce P1 fixe. Le JSON contient l’image du premier accès, le PC de l’instruction et l’adresse du sélecteur. Cette erreur et un reset par watchdog donnent le code de sortie 3.

Le JSON indique la frame et l’ordonnée du pic de colonnes par ligne avant la coupure à 96. Il relève aussi les colonnes activées globalement dans SCB3, y compris les colonnes chaînées, et les palettes de la banque active contenant au moins un mot non nul. Une palette noire définie uniquement avec des zéros ne contribue pas à ce dernier compteur. `max_cpu_frame` localise le pic de cycles hors STOP. `end_pc_at_max_cpu` est le PC de fin de cette image. Les fenêtres de mesure et le replay déterminent ces maximums.

Dans un projet, `build_resources` fournit également la taille du programme, les octets de RAM statique issus des symboles de liens et les rapports des deux atlas. Pour un ZIP seul, cette propriété vaut `null`. Les six tailles physiques des puces restent disponibles pour les deux entrées.
