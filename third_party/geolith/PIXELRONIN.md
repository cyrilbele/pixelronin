# Adaptation du cœur Geolith

Le kit utilise le cœur cartouche du commit `138ce218fd8ce43c39473f6495a0b4c0a6b61b6e`. Les sources C, les avis de chaque auteur, la ROM de zoom libre et le code du BIOS de remplacement sont disponibles dans le kit et les sources de distribution. [Révision Geolith](https://github.com/libretro/geolith-libretro/tree/138ce218fd8ce43c39473f6495a0b4c0a6b61b6e)

PixelRonin construit les modules listés dans `crates/wasm/build.rs`. Le wrapper `crates/wasm/native/board.c` branche les régions P/C/S/M/V validées en mémoire, les entrées actives à zéro, la sortie PCM stéréo et le framebuffer. Le loader de fichiers, le frontend libretro et les services du système hôte sont absents de ce module. Chaque mise sous tension crée une instance WASM neuve.

Les modifications locales concernent l’initialisation depuis la mémoire, le calendrier déterministe, le chemin de faute de bus inutilisé sur le 68000 de cette carte, les limites de lecture des ROM, les compteurs du watchdog, les cycles du 68000 hors STOP et les colonnes de sprites avant la limite matérielle. Les interfaces vidéo et son restent celles des processeurs émulés. Les octets de ROM sont ceux du build exporté pour MAME.

La sonde 68000 `tests/fixtures/memory.c` compare les lectures de ROM et de RAM, leurs miroirs et les deux banques de palette avec MAME. Une écriture de palette sur huit bits répète l’octet sur les deux voies et met à jour le convertisseur de couleur avec le mot complet. Une sélection de banque programme sur le profil P1 fixe laisse la carte dans son état courant et fournit l’adresse et le PC au diagnostic du CLI.

Geolith porte une licence BSD à trois clauses. Les fichiers de Musashi portent l’avis MIT de Karl Stenerud, le moteur Z80 son avis MIT et YMFM les avis BSD à trois clauses d’Aaron Giles et de Rupert Carmichael.
