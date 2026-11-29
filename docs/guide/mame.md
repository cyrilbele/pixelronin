# Vérifier le build dans MAME

L’export MAME contient les ROM du jeu, une liste logicielle `hash/neogeo.xml` et les BIOS de remplacement ngdevkit pour AES et MVS. Les six puces proviennent du ZIP joué par PixelRonin. MAME reste un outil indépendant à installer pour ce contrôle.

```sh
pixelronin export --target mame --out verification.zip
unzip verification.zip -d verification
cd verification
mame aes demo -rompath roms -hashpath hash
mame neogeo demo -bios euro -rompath roms -hashpath hash
```

Ces commandes correspondent au projet créé par `pixelronin new demo`. Pour un autre identifiant, utilisez celui de `pixelronin inspect` à la place de `demo`. La liste logicielle fournit le CRC, le SHA-1, la taille et le signal de chargement de chaque ROM. MAME compare le BIOS libre aux sommes de son catalogue propriétaire. L’avertissement sur l’empreinte du BIOS de remplacement est attendu. Une erreur sur une puce `pr-*` du jeu doit être examinée.

## Essai physique AES ou MVS

Consignez la version du SDK, le SHA-256 du `.neo`, la révision de la console, le modèle et le micrologiciel de la flashcart. Console éteinte, installez la cartouche conformément à sa notice. Allumez et vérifiez démarrage à froid, affichage sur les bords, directions, bouton A, son de départ, collision, score et reprise. Recommencez après un second démarrage à froid. Conservez photo ou capture, résultat par étape et date. L’état `NOT TESTED` du kit reste distinct de votre propre fiche d’essai.
