# Contrat de la machine portable

Une instance neuve du module WASM représente une mise sous tension avec le BIOS MVS de développement. Le module n’importe aucune fonction. Le CLI et le navigateur lui transmettent les octets du même ZIP, le masque d’entrées pour chaque image et lisent ses pixels et échantillons. Le cœur ne consulte ni l’horloge du Mac, ni le réseau, ni un fichier externe.

| Export ABI v1 | Contrat |
|---|---|
| `pr_abi()` | Retourne 1. |
| `pr_reserve(n)`, puis `pr_load()` | Réserve jusqu’à 4 Mio, retourne l’adresse d’écriture du ZIP. Construisez la vue sur `memory.buffer` après cette allocation. `pr_load()` retourne 0 en cas de succès. |
| `pr_error_ptr/len`, `pr_title_ptr/len`, `pr_id_ptr/len` | Adresse et taille d’une chaîne UTF-8 en mémoire linéaire. |
| `pr_step(buttons)` | Avance d’une image MVS entière. Le premier appel produit l’image 1. Un nouvel interpréteur remet en route la machine. |
| `pr_pixels()` | Adresse du dernier raster visible de 320 × 224 pixels RGBA, ligne par ligne, alpha 255. |
| `pr_audio()`, `pr_stat(1)` | Adresse des échantillons i16 stéréo entrelacés et nombre de paires de la dernière image. Fréquence nominale 55 556 Hz. |
| `pr_ram(offset)` | Lit un octet de la RAM de travail, pour les offsets 0 à 65 535 depuis 0x100000. |
| `pr_stat(k)` | 0 image, 1 paires audio, 2 maximum de colonnes sur une ligne, 3 ordonnée de ce maximum, 4 cycles de la tranche 68000, 5 cycles hors STOP, 6 resets watchdog cumulés, 7 PC en fin d’image, 8 colonnes activées, 9 palettes contenant au moins un mot non nul dans la banque sélectionnée. |

Les indices 10 à 12 de `pr_stat(k)` donnent le nombre de sélections de banque programme non disponibles dans le profil fixe, l’adresse du premier accès et le PC de l’instruction correspondante. Les trois valeurs commencent à zéro.

Le cristal de 24 MHz donne 405 504 périodes par image, soit environ 59,1856 images/s. Les lecteurs pilotent la cadence murale. Le replay associe un numéro d’image croissant à un masque de 9 bits et conserve cet état jusqu’à l’événement suivant. Les bits 0 à 8 représentent haut, bas, gauche, droite, A, B, C, D et Start. La sauvegarde d’entrées native lie le fichier au SHA-256 du ZIP. Les fixtures sans empreinte peuvent servir à comparer deux builds.

Les sorties RAM et VRAM sont des observations du cœur. Les ordonnées 0 à 223 sont relatives à la fenêtre visible. Les cycles hors STOP incluent les instructions d’attente active et le démarrage. Ils ne donnent pas directement le temps passé dans une fonction C.
