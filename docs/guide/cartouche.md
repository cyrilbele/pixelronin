# Exporter une cartouche Neo Geo

Le profil `mvs-linear-v1` est une cartouche homebrew non chiffrée à programme linéaire. Le build utilise l’identifiant de développement `0x0999`. Cet identifiant est partagé entre projets locaux. Il ne constitue pas une attribution pour une édition commerciale.

| ROM du ZIP | Taille | Rôle et ordre des octets |
|---|---:|---|
| `pr-p1.p1` | 1 Mio | Programme 68000 à 0x000000–0x0FFFFF. Chaque mot de 16 bits de l’ELF big-endian est permuté pour le dump P1. Padding 0xFF. |
| `pr-c1.c1`, `pr-c2.c2` | 512 Kio chacune | Plans 0/1 puis 2/3 des tuiles 16 × 16. C1 occupe les adresses paires du bus graphique et C2 les impaires. Padding 0x00. |
| `pr-s1.s1` | 128 Kio | Tuiles FIX 8 × 8, deux pixels par octet. Padding transparent. |
| `pr-m1.m1` | 128 Kio | Programme Z80. Le pilote du kit tient dans la fenêtre fixe 0x0000–0x7FFF. Padding 0xFF. |
| `pr-v1.v1` | 512 Kio | Banque d’échantillons ADPCM-A. La démo synthétise ses effets avec le SSG et livre cette banque remplie de zéros. |

Le 68000 trouve sa table de vecteurs au début de P1, `NEO-GEO` à 0x100 et l’entrée `USER` à 0x122. Le programme et ses données initiales doivent tenir dans le premier Mio. Le manifeste `cartridge.json` indique la version du profil et le SHA-256 de chaque puce.

Le profil possède une seule puce P1 fixe. Une écriture aux sélecteurs 0x2FFFF0–0x2FFFFF est hors profil. `pixelronin check --hardware` signale l’instruction qui l’a demandée. Pour écrire une couleur différente sur chaque moitié d’une entrée de palette, construisez le mot 16 bits et écrivez-le en une fois. Une écriture d’un seul octet sur ce bus duplique sa valeur dans les deux moitiés.

```sh
pixelronin export --target mvs-linear-v1 --out puces.zip
pixelronin export --target neosd --out ronin.neo
pixelronin export --target mame --out verification.zip
```

Le format NeoSD v1 commence par un en-tête de 4 096 octets suivi de P, S, M, V1 et C entrelacée. La taille V2 est zéro. Pour une cartouche flash, utilisez un modèle correspondant à votre console AES ou MVS et suivez les consignes de son fabricant. Recopiez le `.neo` et relevez le SHA-256 affiché par le CLI. Le rapport `pixelronin docs show validation` indique les essais effectivement réalisés.
