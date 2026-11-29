# Compose music and edit sound effects

The Audio view edits a two-voice square-wave pattern and three sound effects for the Neo Geo YM2610. The project stores the score in `assets/audio.json`. The compiler builds a Z80 sequencer and note tables into the M1 sound ROM. Studio, the CLI player and exported cartridges use the same sound program.

## Write and hear a pattern

1. Open **Audio → Music**. Set **Tempo (BPM)** and **Steps**. Each step lasts one sixteenth note. At 120 BPM, eight steps last one second.
2. Select a step on **Voice B · Lead** or **Voice C · Bass**. Choose a note, a piano key or **Rest**. A rest silences that voice for the step. Each voice has an independent volume from 0 to 15.
3. Choose **Audition** to hear the pattern while composing. Set **Play music on boot** to start it when the cartridge boots. **Loop** restarts it after the last step. With looping off, the driver silences both music voices at the end.
4. Select **Build & Play** to hear the compiled cartridge. The editor audition uses Web Audio and a hardware-period approximation. Cartridge playback uses the Z80 program and emulated YM2610.

The shipped Ronin Dodge WDoc starts with its original sound-effect driver. Opening the Audio view or auditioning the starter pattern leaves that project intact. Editing a music setting or note for the first time writes the score and enables music on boot. You can turn that checkbox off and start the music from C.

## Trigger sound from C

Voice A handles one sound effect at a time. In **Audio → Sound effects**, select Start, Point or Hit, choose a pitch and volume, and set a decay time. The last received effect starts on voice A while the music continues.

```c
pr_sound(PR_SFX_START);
pr_sound(PR_SFX_POINT);
pr_sound(PR_SFX_HIT);
```

Projects with an `assets/audio.json` score can control playback explicitly. `PR_MUSIC_START` restarts the sequence at step 1 and `PR_MUSIC_STOP` silences the two music voices.

```c
pr_sound(PR_MUSIC_START);
/* Later, when the scene ends */
pr_sound(PR_MUSIC_STOP);
```

## Edit the score from the CLI

In a CLI checkout, edit `assets/audio.json` and run `pixelronin build`. Use `pixelronin play` to hear it. This complete one-beat example plays A4, a rest, C5 and E5 above A2.

```json
{
  "schema": 1,
  "bpm": 120,
  "music_enabled": true,
  "looped": true,
  "voices": [
    { "volume": 10, "steps": [69, null, 72, 76] },
    { "volume": 8, "steps": [45, 45, 45, 45] }
  ],
  "effects": [
    { "note": 74, "volume": 14, "duration_ms": 105 },
    { "note": 83, "volume": 14, "duration_ms": 135 },
    { "note": 58, "volume": 15, "duration_ms": 230 }
  ]
}
```

Set the tempo from 40 to 300 BPM. Both voices need the same length, from 1 to 64 steps. `null` is a rest and integer MIDI pitches run from 24 (C1) to 96 (C7). Pitch 69 is A4. Effect decay accepts 20–960 milliseconds and the driver rounds it to hardware timer ticks. The effects array follows the order Start, Point, Hit. The V1 sample ROM retains the cartridge profile's padding. [Cartridge format](cartridge.md)
