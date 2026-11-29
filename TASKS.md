# Backlog SDK

Les cases P0 suivent la première livraison. P1 regroupe la suite immédiate et P2 les travaux après le MVP. Le [rapport de validation](docs/rapport-validation.md) indique les cibles testées, les mesures et les étapes à reproduire.

## P0 — fondations et preuve native
- [x] 01. Inventorier WDoc, licences, toolchains m68k/Z80, émulateurs candidats; ADR et matrice de compatibilité.
- [x] 02. Workspace Cargo, rustfmt, clippy, CI macOS arm64 et compilation wasm; tests natifs et navigateur headless. Verrouiller versions et dépendances. Workflow fourni et contrôles exécutés localement. CI hébergée • NOT TESTED.
- [x] 03. Spike ROM originale minimale : démarrage, VBlank, entrée manette, sprite, boucle native. Tester avec émulateur indépendant et définir le profil cartouche exact (mapping, tailles, banques, interleave, padding, headers).
- [x] 04. Définir contrat portable Machine/Runner, horloge déterministe, framebuffer, inputs, audio et diagnostics; isoler accès OS.
- [x] 05. Intégrer un coeur d'émulation licencié ou développer les composants nécessaires; valider CPU, interruptions, mémoire, vidéo, contrôleurs, BIOS et audio requis par la démo. Pas de réécriture complète obligatoire.
- [x] 06. SDK C : init, VBlank, input, sprites, palettes, FIX, animation, collision AABB, RNG, score et scène. Allocation bornée et API documentée.
- [x] 07. Pipeline PNG : tiles 16x16, transparence, quantification 15 couleurs visibles, palettes, flips/déduplication si compatibles, packing C/S et manifest. Diagnostics avec localisation des erreurs.
- [x] 08. Build reproductible : compilation C, link, symboles/map, ROM audio minimale, package P/C/S/M/V selon profil, hashes et rapport tailles. Cache par contenu; erreurs explicites.
- [x] 09. WDoc : adapter stockage, création/ouverture/enregistrement, révisions, assets binaires ou références selon capacités réelles; tests roundtrip, migration et conflits. Bloquant pour la persistance finale.
- [x] 10. CLI : new, build, play, render, inspect, check, export, docs; sortie JSON versionnée, codes de retour, mode non interactif, chemins sûrs.
- [x] 11. Runner macOS : fenêtre, pixels nets, clavier/manette, pause/reset, audio, chargement build; packaging CLI et runner.
- [x] 12. Runner WASM : Canvas, inputs, audio WebAudio après geste utilisateur, pause/reset, import build, export ZIP; Web Worker si utile. Tester navigateur Safari et Chromium, gérer restrictions audio et stockage.
- [x] 13. Démo Ronin Dodge : écran titre, déplacement, obstacles, collisions, score, game over, restart, sprites originaux et au moins un effet sonore. Jeu court complet; mêmes sources et ROM pour les deux runners.
- [x] 14. Diagnostics : RAM, taille ROM, palettes, colonnes sprites globales/par ligne, timing CPU/VBlank lorsque mesurable; distinguer warning et erreur, fournir frame et coordonnées.
- [x] 15. Validation du replay, des captures golden, des parcours longs et de l’export NeoSD. Comparaison indépendante dans MAME AES et MVS. Le rapport consigne les résultats par cible. Consoles AES/MVS et flashcart physiques • NOT TESTED.
- [x] 16. Livraison du kit Apple Silicon, du lecteur WASM, de Ronin Dodge, des treize guides Markdown embarqués, des licences et des sources des outils. L’extraction hors ligne, la reconstruction, les limites et le protocole d’essai physique sont documentés. Workflow de CI vérifié localement. CI hébergée • NOT TESTED.

## P1 — productivité
- [ ] Connect local Rust : watch, sync WDoc, authentification, conflits et mode offline; pas de serveur local ouvert sans contrôle.
- [ ] Hot reload assets en émulateur; rebuild code et restauration checkpoint logique si compatible.
- [ ] Save states versionnés par hash ROM; input replay, lancement direct de scène.
- [ ] Tiled JSON/TMX : couches, objets, collisions, streaming en colonnes sprites; budget par scanline.
- [ ] Audio : driver Z80/YM2610, import WAV/ADPCM, priorités SFX, étudier Furnace.
- [ ] Templates : plateforme/run & gun, shooter, top-down, combat, super scaler (sans Mode 7).
- [ ] My Projects minimal avec WDoc, statut, révisions, preview; documentation CLI atomique et exemples exécutables.

## P2 — expansion
- [ ] Linux et Windows : CI, packaging, chemins, manettes et audio.
- [ ] Publication/fork, visibilité et licences explicites, modération et isolation des builds non fiables.
- [ ] Déploiement physique automatisé via flashcart compatible; étude cartouche Wi-Fi séparée.
- [ ] Profiler avancé, éditeurs hitbox/animation, optimiseur palettes, SDK Rust natif expérimental.

## Matrice minimale de tests
| Domaine | Tests requis |
|---|---|
| Assets | transparence, limites palette, packing, roundtrip, entrées invalides, déduplication |
| SDK C | collision, input, animation, allocation, score, transitions; tests host et tests ROM |
| Emulation | reset, endian, interruptions, mémoire, rendu, timing, input, audio requis; fixtures originales |
| ROM | tailles, mapping, headers, hashes, interleave, export reproductible, rejet profils inconnus |
| WDoc | roundtrip, binaires, révisions, conflits, corruption, migration selon contrat réel |
| CLI | erreurs, JSON, chemins, build et export de bout en bout |
| WASM | chargement, rendu, input, pause/reset, export, replay et parité macOS |
| Régression | golden frames, replay score, comparaison oracle indépendant, test longue durée |

Critère final : tests automatisés verts sur cibles supportées; aucune validation matérielle inventée. Le MVP n'est pleinement validé sur console qu'après essai réel documenté.
