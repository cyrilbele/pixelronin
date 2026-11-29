# Compose music and sound effects

Open a project in PixelRonin Studio and choose **Audio** (⌘3). **Music** opens the song library. **Sound effects** opens the layer editor. Press **Play** to hear the selected item through the cartridge’s Z80 driver and emulated YM2610. **Pause** holds the playhead and **Stop** returns to the beginning. Save with ⌘S.

## Arrange a song

1. Choose **+ New** and name the song. Each song keeps its own tempo, meter, loop setting, instruments and arrangement. **Duplicate** copies a complete song. **Rename** preserves its game command.
2. Choose **+ Track**, give it a name and select an available hardware voice. Click a colored clip to select a track and a block. **Blocks… → New block** asks for a name and a length in measures. **Reuse** places another occurrence of the same block. Editing its notes updates every occurrence. Use the same menu to rename a block, move it left or right, or remove an occurrence.
3. In the **piano roll**, choose **Draw** and click an empty cell for a note. Drag across empty cells to set its length. Drag an existing note to move it, or drag its right edge to change its duration. **Select** picks a note without creating one. The inspector exposes its pitch, start, length and velocity. The arrow keys move a selected note and Delete removes it. The velocity lane below edits the nearest note’s velocity. For long blocks, use **Measures in view** above the keys to move through four measures at a time.
4. Choose an ADPCM-A track to open the **drum grid**. Each row belongs to a physical sample voice. Click a step in Draw mode to toggle a hit. **Waveform** opens its sample editor. For ADPCM-B, the piano roll transposes the sample around its root MIDI note.
5. Use the inspector to audition presets, adjust volume and choose output. **Advanced FM** exposes the eight algorithms, feedback, and each operator’s frequency multiple and level attenuation. SSG instruments can use square waves, noise or both. The three SSG voices share one noise generator and period.
6. **M** mutes a track and **S** solos it during editor audition. **Track and song → Play on game startup** selects the cartridge’s startup song. **Play song in game** saves, builds and sends the selected song command to your running game. On smaller windows, **Inspector** opens the controls beside the editor.

The grid uses sixteenth-note steps, quarter-note meters from 1/4 to 12/4, and tempos from 40 to 300 BPM. One physical track plays one note at a time. Put simultaneous chord notes on separate FM or SSG voices.

## Import MIDI or WAV

Choose **Music → Import → MIDI song**. Studio reads Standard MIDI format 0 or 1, shows the source channels and their peak polyphony, and proposes voice assignments. Tick the chip voices an input channel may use. A three-note chord needs three available voices. Clearing every destination for an input channel omits it. An oversubscribed channel identifies the first conflicting step before the song is added.

MIDI import reads note pitch, velocity and duration, rounds timing to the nearest sixteenth, and imports a single tempo and meter. Choose an FM preset and WAV instrument for each source channel. The inspector can change those instruments later. Split tempo or meter changes across separate songs. MIDI controller automation, sustain-pedal events, pitch bends and program changes during playback are outside this importer’s note model.

Choose **Import → WAV sample** for recorded audio. Studio accepts mono or stereo PCM WAV at 4–192 kHz, including 8/16/24/32-bit integers and 32-bit floating point. The WDoc keeps the source WAV. Studio displays its waveform and folds stereo input to mono for sample ROM encoding. Importing from **Sound effects** creates a sampled effect when a compatible voice is reserved.

## Layer and edit an effect

Choose **Sound effects → + New**, then **+ Layer**. Give each layer a name and a reserved voice. Click a colored clip to select it. Drag it horizontally or set the exact **Offset** in milliseconds. **Length** sets its gate. Layers can overlap, use separate volumes and have independent stereo outputs on FM and ADPCM.

For a sample, drag either gold trim handle or enter **Start** and **End** in milliseconds. Set **Fade in**, **Fade out** and **Normalize**. These settings apply when encoding a layer or instrument and preserve the original WAV. ADPCM-B can repeat the selected sample region in hardware until its gate closes. ADPCM-A is a fixed-pitch one-shot.

For FM and SSG layers, select **Pitch** or **Volume** above the envelope. Click to add a point and drag to change its timing and value. The endpoints stay at 0% and 100% of the layer. **Envelope points** offers numeric edits and removes interior points. The driver updates these curves about every 16 ms. Note and layer timing uses the YM2610’s 4.032 ms timer tick.

**Listen with music** plays the effect over the chosen song in the editor. **Test in game** saves the WDoc, builds your actual game and sends both commands to its sound latch. The Game view remains playable, so you can hear additional effects triggered by game logic.

## Allocate the YM2610 voices

| Source | Voices | What to compose |
|---|---:|---|
| FM1–FM4 | 4 | Four operators per voice, eight algorithms, feedback and stereo routing. Try basses, leads and bells. |
| SSG1–SSG3 | 3 | Three square-wave generators and a shared noise source with mono output. Try arpeggios or short noise bursts. |
| A1–A6 | 6 | Independent ADPCM-A samples at approximately 18.5 kHz. Use one-shot percussion, impacts and speech fragments. |
| B1 | 1 | Variable-rate ADPCM-B sample with hardware repeat. Use pitched samples, sustained instruments or voices. |

These are the original Neo Geo YM2610 voice counts. The sample address registers use 256-byte units. Studio resamples and packs the edited waveforms into the profile’s 512 KiB V1 bank. ADPCM-B transposition is bounded by the chip’s maximum playback rate of approximately 55.5 kHz. [Yamaha YM2610 application manual](https://www.ajworld.net/neogeodev/ym2610am_en.html) · [SNK Neo Geo hardware specification](https://db.hfsplay.fr/files/2019/07/05/Neo-Geo_Development_Manual_uuts5xr.pdf)

Click **voices reserved for SFX** in the footer. A music track can use any unreserved voice. Move a track or layer to release its assigned voice before changing that reservation. **Max instances** requires a distinct set of compatible voices per simultaneous instance. The driver tries a free set first. If all sets are busy, an incoming effect can take a voice from an effect of equal or lower priority. A higher-priority owner protects the whole incoming layer group from partial playback. The music voices keep playing.

## Call a song or effect from C

Include the generated header. The first visual library edit stores the named commands in the project. Each new item receives a stable byte command and a C identifier based on its initial name. Renaming and reordering items preserves their identifiers. The starter library includes these names.

```c
#include "pr_audio.h"

void enter_stage(void) { pr_song_play(PR_SONG_CARAVAN_ROAD); }
void on_impact(void) { pr_effect_play(PR_EFFECT_HIT); }
void leave_stage(void) { pr_song_stop(); pr_effects_stop(); }
```

Sound commands go through the 68000-to-Z80 sound latch. The named C helpers wait for a bounded Z80 acknowledgment, including when sending the same effect twice. The original Start, Point and Hit command bytes also address the corresponding starter effects.

## Use the audio CLI

Run these in a CLI project checkout, or pass `--project "My Game.wdoc"` before `audio`. Every command accepts the global `--json` option. Audition writes PCM stereo at 55,556 Hz from the same emulated board as Studio.

```sh
pixelronin audio list
pixelronin audio new-song "Boss room" --bpm 144
pixelronin audio duplicate song boss_room "Final boss"
pixelronin audio rename song boss_room "Boss encounter"
pixelronin audio import-wav kick.wav --name "Kick"
pixelronin audio midi-info theme.mid
pixelronin audio import-midi theme.mid --name "Stage theme" --map '{"1":[0,1],"10":[7]}' --sample kick
pixelronin audio import-midi boss.mid --name "Boss" --map '{"1":[0,1]}' --instruments '{"1":{"preset":"Glass bell"}}'
pixelronin audio new-effect "Gate opens"
pixelronin audio audition --song caravan_road --effect hit --effect-at-ms 400 --duration-ms 2000 --out mix.wav
```

For precise arrangement, drum, envelope and sample edits, run `pixelronin audio get --out library.json`. Edit the JSON and run `pixelronin audio set library.json`. The CLI validates the entire model and writes one WDoc revision. An automated editor can pass `--if-version VERSION` from its earlier `--json audio list` to detect another writer. Voice numbers in the JSON are zero-based in the table order above. Song `order` contains pattern IDs. Each pattern note has a `voice`, zero-based `step`, `length` in sixteenths, MIDI `pitch` and `velocity`. Layer offsets, gates, fades and trims use milliseconds. Envelopes use percentage time, semitone offsets and percentage volume.

The archive stores `assets/audio-library.json` and `assets/samples/<id>.wav`. Music and effects share up to 32 KiB of fixed Z80 program and sequence space. Repeated arrangement blocks share compiled pattern data. Builds report a size error if the cartridge capacity is exceeded.

## Open an earlier tracker score

Projects containing only `assets/audio.json` open in the song library with their original pitches, step count, volumes, tempo, loop and startup setting. The three legacy effects keep their sound commands. Opening the library and auditioning are read-only. The first saved library edit makes the new library authoritative. **Classic tracker** is available before that migration. Projects with no saved score offer the original Caravan Road and Title Theme example arrangements in the editor.

The classic `music_enabled` field controls startup and `looped` controls repetition. Each of the two `voices` holds a volume from 0 to 15 and the same number of sixteenth-note `steps` (1–64). A MIDI number from 24 to 96 selects the pitch and `null` is a rest. The three `effects` entries follow Start, Point and Hit, each with `note`, `volume` and `duration_ms` (20–960). Games using the classic score can call `pr_sound(PR_MUSIC_START)` and `pr_sound(PR_MUSIC_STOP)`. The classic Web Audio audition approximates the square waves. Build & Play runs its original cartridge sequencer.
