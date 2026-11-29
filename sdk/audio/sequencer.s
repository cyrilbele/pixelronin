; PixelRonin Studio SSG driver for the fixed Neo Geo Z80 ROM window.
; Voice A plays effects. Voices B and C play the compiled sixteenth-note sequence.
.module pixelmusic
MAILBOX = 0xf800
ACTIVE = 0xf801
REMAINING = 0xf802
POSITION = 0xf803
PHASE = 0xf805
FX_TICKS = 0xf807
FX_POSITION = 0xf808
.area ROM (ABS)
.org 0x0000
    jp boot
.org 0x0038
    reti
.org 0x0066
    push af
    in a,(0x00)
    cp #1
    jp z,prepare_slot
    cp #3
    jp z,restart_driver
    ld (MAILBOX),a
    out (0x0c),a
    xor a
    out (0x00),a
    pop af
    retn

.org 0x0100
boot:
    di
    ld sp,#0xfff0
    xor a
    ld (MAILBOX),a
    ld (ACTIVE),a
    ld (FX_TICKS),a
    out (0x08),a
    ld bc,#0x0738
    call write_ym
    ld bc,#0x0800
    call write_ym
    call stop_song
    ld bc,#0x26f2
    call write_ym
    ld bc,#0x272a
    call write_ym
    ld a,#AUTO_START
    or a
    call nz,start_song
poll:
    ld a,(MAILBOX)
    or a
    call nz,command
    in a,(0x04)
    bit 1,a
    jr z,poll
    ld bc,#0x272a
    call write_ym
    call fade_effect
    ld a,(ACTIVE)
    or a
    jr z,poll
    ld hl,(PHASE)
    ld de,#PHASE_INCREMENT
    add hl,de
    ld (PHASE),hl
    call c,next_step
    jr poll

command:
    ld d,a
    xor a
    ld (MAILBOX),a
    ld a,d
    cp #0x30
    jp z,start_song
    cp #0x31
    jp z,stop_song
    ld hl,#fx_0
    cp #0x20
    jr z,play_effect
    ld hl,#fx_1
    cp #0x21
    jr z,play_effect
    ld hl,#fx_2
    cp #0x22
    ret nz
play_effect:
    ld b,#0
    call tone_word
    ld a,(hl)
    inc hl
    ld (FX_TICKS),a
    ld b,#8
    call song_byte
    ld (FX_POSITION),hl
    ret
fade_effect:
    ld a,(FX_TICKS)
    or a
    ret z
    dec a
    ld (FX_TICKS),a
    ld hl,(FX_POSITION)
    ld b,#8
    call song_byte
    ld (FX_POSITION),hl
    ret

start_song:
    ld hl,#0
    ld (PHASE),hl
    ld a,#1
    ld (ACTIVE),a
rewind:
    ld hl,#song
    ld (POSITION),hl
    ld a,#STEP_COUNT
    ld (REMAINING),a
next_step:
    ld a,(REMAINING)
    or a
    jr nz,apply_step
    ld a,#LOOP_SONG
    or a
    jr nz,rewind
stop_song:
    xor a
    ld (ACTIVE),a
    ld bc,#0x0900
    call write_ym
    ld bc,#0x0a00
    jp write_ym
apply_step:
    dec a
    ld (REMAINING),a
    ld hl,(POSITION)
    ld b,#2
    call tone_word
    ld b,#9
    call song_byte
    ld b,#4
    call tone_word
    ld b,#10
    call song_byte
    ld (POSITION),hl
    ret
tone_word:
    call song_byte
    inc b
song_byte:
    ld c,(hl)
    inc hl
write_ym:
    in a,(0x04)
    rlca
    jr c,write_ym
    ld a,b
    out (0x04),a
    nop
    nop
    ld a,c
    out (0x05),a
    ret

restart_driver:
    ld sp,#0xfff0
    ld hl,#boot
    push hl
    ld a,#3
    out (0x0c),a
    retn
prepare_slot:
    ld bc,#0x0800
    call write_ym
    call stop_song
    ld hl,#0xfe18
    ld (0xf810),hl
    ld sp,#0xfff0
    ld hl,#0xf810
    push hl
    xor a
    out (0x00),a
    inc a
    out (0x0c),a
    retn
