; PixelRonin YM2610 library player. Fourteen cursors address fourteen physical voices.
; Each cursor is position(2), wait(1), pattern return(2), priority, owner, voice.
.module ronin_library
STATES = 0xf800
READ = 0xf870
WRITE = 0xf871
REQUEST = 0xf872
PRIORITY = 0xf873
TABLE = 0xf874
VARIANTS = 0xf876
ACK = 0xf879
MIXER = 0xf878
MODE = 0xf877
QUEUE = 0xf880
.area ROM (ABS)
.org 0
    jp boot
.org 0x38
    reti
.org 0x66
    push af
    push hl
    in a,(0)
    cp #1
    jp z,slot
    cp #3
    jp z,restart
    push af
    ld a,(WRITE)
    ld l,a
    ld h,#0
    push de
    ld de,#QUEUE
    add hl,de
    pop de
    pop af
    ld (hl),a
    ld a,(WRITE)
    inc a
    and #15
    ld (WRITE),a
    xor a
    out (0),a
    pop hl
    pop af
    retn
.org 0x100
boot:
    di
    ld sp,#0xfff0
    xor a
    ld hl,#STATES
    ld de,#STATES+1
    ld bc,#0x8f
    ld (hl),a
    ldir
    ld ix,#STATES
    ld de,#8
    ld b,#14
init_states:
    ld 7(ix),a
    inc a
    add ix,de
    djnz init_states
    out (0x08),a
    ld a,#0x38
    ld (MIXER),a
    ld bc,#0x0600+NOISE_PERIOD
    call porta
    ld bc,#0x0738
    call porta
    ld bc,#0x013f
    call portb
    ld bc,#0x26f2
    call porta
    ld bc,#0x272a
    call porta
    ld a,#AUTO_COMMAND
    or a
    call nz,command
poll:
    ld a,(READ)
    ld c,a
    ld a,(WRITE)
    cp c
    jr z,timer
    ld b,#0
    ld hl,#QUEUE
    add hl,bc
    ld a,c
    inc a
    and #15
    ld (READ),a
    ld a,(hl)
    call command
    ; Acknowledge after dispatch so consecutive calls from the 68000 have backpressure.
    ld a,(ACK)
    xor #0x80
    ld (ACK),a
    or #0x40
    out (0x0c),a
timer:
    in a,(4)
    bit 1,a
    jr z,poll
    ld bc,#0x272a
    call porta
    ld ix,#STATES
    ld b,#14
tick_loop:
    push bc
    call tick
    ld de,#8
    add ix,de
    pop bc
    djnz tick_loop
    jr poll
tick:
    ld l,0(ix)
    ld h,1(ix)
    ld a,h
    or l
    ret z
    ld a,2(ix)
    or a
    jr z,execute
    dec 2(ix)
    ret nz
execute:
    ld a,(hl)
    inc hl
    or a
    jr z,finish
    dec a
    jr z,delay
    dec a
    jr z,jump
    dec a
    jr z,pattern
    dec a
    jr z,return_pattern
    dec a
    ld b,(hl)
    inc hl
    ld c,(hl)
    inc hl
    jr z,write_a
    dec a
    jr z,write_b
    ld a,(MIXER)
    and b
    or c
    ld (MIXER),a
    ld c,a
    ld b,#7
write_a:
    call porta
    jr execute
write_b:
    call portb
    jr execute
delay:
    ld a,(hl)
    inc hl
    ld 2(ix),a
    ld 0(ix),l
    ld 1(ix),h
    ret
pattern:
    ld e,(hl)
    inc hl
    ld d,(hl)
    inc hl
    ld 3(ix),l
    ld 4(ix),h
    ex de,hl
    jr execute
jump:
    ld a,(hl)
    inc hl
    ld h,(hl)
    ld l,a
    jr execute
return_pattern:
    ld l,3(ix)
    ld h,4(ix)
    jr execute
finish:
    xor a
    ld 0(ix),a
    ld 1(ix),a
    ld 5(ix),a
    ld 6(ix),a
    ret
; Register writes honor BUSY and preserve HL, DE, IX.
porta:
    in a,(4)
    rlca
    jr c,porta
    ld a,b
    out (4),a
    nop
    nop
    ld a,c
    out (5),a
    ret
portb:
    in a,(4)
    rlca
    jr c,portb
    ld a,b
    out (6),a
    nop
    nop
    ld a,c
    out (7),a
    ret
; Look up precompiled immediate silence writes for the physical voice.
silence:
    ld a,7(ix)
    add a,a
    ld e,a
    ld d,#0
    ld hl,#off_table
    add hl,de
    ld e,(hl)
    inc hl
    ld d,(hl)
    ex de,hl
silence_next:
    ld a,(hl)
    inc hl
    or a
    jr z,finish
    cp #5
    ld b,(hl)
    inc hl
    ld c,(hl)
    inc hl
    jr nz,silence_b
    call porta
    jr silence_next
silence_b:
    call portb
    jr silence_next
command:
    cp #0x20
    ret c
    cp #0x23
    jr nc,transport
    add a,#0x60
transport:
    cp #0x31
    jp z,stop_music
    cp #0x32
    jp z,stop_effects
    cp #0x30
    jr nz,lookup
    ld a,#FIRST_SONG
lookup:
    cp #64
    ret c
    cp #224
    ret nc
    ld (REQUEST),a
    sub #64
    ld l,a
    ld h,#0
    add hl,hl
    ld de,#commands
    add hl,de
    ld e,(hl)
    inc hl
    ld d,(hl)
    ld a,d
    or e
    ret z
    ex de,hl
    ld a,(hl)
    ld (PRIORITY),a
    or a
    jr nz,effect_command
    push hl
    call stop_music
    pop hl
effect_command:
    inc hl
    ld a,(hl)
    ld (VARIANTS),a
    inc hl
    ld (TABLE),hl
    xor a
    ld (MODE),a
try_variants:
    ld hl,(TABLE)
    ld a,(VARIANTS)
    ld b,a
try_variant:
    ld e,(hl)
    inc hl
    ld d,(hl)
    inc hl
    push bc
    push hl
    push de
    ex de,hl
check_member:
    ld a,(hl)
    inc hl
    cp #255
    jr z,accept_variant
    call index_voice
    inc hl
    inc hl
    ld a,1(ix)
    or 0(ix)
    jr z,check_member
    ld a,(MODE)
    or a
    jr z,reject_variant
    ld a,(PRIORITY)
    cp 5(ix)
    jr nc,check_member
reject_variant:
    pop de
    pop hl
    pop bc
    djnz try_variant
    ld a,(MODE)
    or a
    ret nz
    inc a
    ld (MODE),a
    jr try_variants
accept_variant:
    pop de
    pop hl
    pop bc
    ex de,hl
install:
    ld a,(hl)
    inc hl
    cp #255
    ret z
    call index_voice
    push hl
    call silence
    pop hl
    ld a,(hl)
    inc hl
    ld 0(ix),a
    ld a,(hl)
    inc hl
    ld 1(ix),a
    ld 2(ix),#0
    ld a,(PRIORITY)
    ld 5(ix),a
    ld a,(REQUEST)
    ld 6(ix),a
    jr install
index_voice:
    add a,a
    add a,a
    add a,a
    ld e,a
    ld d,#0
    ld ix,#STATES
    add ix,de
    ret
stop_music:
    ld c,#0
    jr stop_group
stop_effects:
    ld c,#1
stop_group:
    ld ix,#STATES
    ld b,#14
stop_one:
    ld a,1(ix)
    or 0(ix)
    jr z,stop_next
    ld a,5(ix)
    or a
    jr z,music_voice
    ld a,#1
music_voice:
    cp c
    jr nz,stop_next
    push bc
    call silence
    pop bc
stop_next:
    ld de,#8
    add ix,de
    djnz stop_one
    ret
restart:
    ld sp,#0xfff0
    ld hl,#boot
    push hl
    ld a,#3
    out (0x0c),a
    retn
slot:
    call stop_music
    call stop_effects
    ld hl,#0xfe18
    ld (0xf8a0),hl
    ld sp,#0xfff0
    ld hl,#0xf8a0
    push hl
    xor a
    out (0),a
    inc a
    out (0x0c),a
    retn
