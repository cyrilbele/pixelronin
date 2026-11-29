# Architecture proposée

```
pixelronin/
  crates/{core,assets,rom,runner,storage,cli,wasm,macos}/
  sdk/{include,src,audio,linker}/
  studio/                 # TypeScript minimal + WASM
  examples/ronin-dodge/
  tests/{fixtures,golden,integration}/
  docs/{notes,adr}/
  branding/
```
Les noms sont indicatifs. Ne pas fragmenter prématurément les crates. Core expose une API déterministe sans I/O implicites; les runners gèrent horloge réelle, entrées et sorties. Build et stockage derrière interfaces. WDoc reste la source de vérité; un dossier de travail local est une projection pour les outils externes, pas un second stockage concurrent. Définir le modèle de conflits après inspection de WDoc.

## Contraintes Neo Geo
68000 12 MHz, RAM principale 64 KiB, VRAM 68 KiB, affichage usuel 320x224, fréquence proche de 59,2 Hz (pas 60 exact), jusqu'à 381 colonnes de sprites et 96 par ligne selon règles matérielles; tiles sprites 16x16, 15 couleurs visibles par palette, couche FIX distincte. Réduction matérielle des sprites, pas de rotation ni agrandissement arbitraire ni Mode 7. YM2610 et Z80 séparés. Vérifier les détails de comptage, timing et profils ROM avec la documentation et l'oracle avant de les encoder. Ne pas confondre entrées de palette et couleurs simultanément visibles.

## Références à consulter
- https://wiki.neogeodev.org/
- https://github.com/dciabrin/ngdevkit
- https://github.com/mamedev/mame
- https://github.com/LioraLabs/ppu.toys (inspiration; licence à vérifier avant réutilisation)

## Critères de sécurité et portabilité
Pas de BIOS propriétaire embarqué. Builds de code utilisateur isolés si service distant, limites CPU/mémoire/temps, aucun secret exposé. Import ZIP borné et sans traversée de chemins. Pas de dépendance native non isolée dans core. Tester wasm avec navigateur réel/headless; vérifier packaging macOS. Linux/Windows restent des cibles futures.

## Implémentation livrée

`crates/core` définit le ZIP borné, le format ROM et les constantes de la machine. `crates/kit` contient la persistance WDoc, la compilation, la conversion PNG, les exports et les pages Markdown incluses au moment de construire le binaire. `crates/wasm` relie le cœur cartouche et la façade mémoire. `crates/cli` fournit le binaire public, l’hôte Wasmtime/SDL et la génération du lecteur autonome.

Le studio utilise du JavaScript sans dépendance livrée. Le build insère le module WASM, le ZIP, les styles, le script et les avis dans le HTML. Le SDK C, le BIOS de développement et la toolchain sont locaux. Les décisions et le contrat d’exécution figurent dans [l’ADR](docs/adr/0001-choix-du-sdk.md) et la [référence machine](docs/guide/machine.md).
