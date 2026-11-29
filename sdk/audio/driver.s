; Original M1 driver. Commands 20h..22h play short SSG envelopes on channel A.
; The fixed Z80 window is 0000h..7fffh and local RAM is f800h..ffffh.
.module pixelsound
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
    ld (0xf800),a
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
    ld (0xf800),a
    out (0x08),a
main:
    ld a,(0xf800)
    or a
    jr z,main
    ld b,a
    xor a
    ld (0xf800),a
    ld a,b
    cp #0x20
    jr z,start_note
    cp #0x21
    jr z,point_note
    cp #0x22
    jr nz,main
    ld de,#0x0220
    jr tone
start_note:
    ld de,#0x00d0
    jr tone
point_note:
    ld de,#0x0080
tone:
    ld b,#0
    ld c,e
    call write_ym
    ld b,#1
    ld c,d
    call write_ym
    ld bc,#0x073e
    call write_ym
    ld bc,#0x0810
    call write_ym
    ld bc,#0x0b00
    call write_ym
    ld bc,#0x0c01
    call write_ym
    ld bc,#0x0d00
    call write_ym
    jr main
restart_driver:
    ; The system SM1 may be spinning in RAM. Resume at our reset entry
    ; even when the PC before the NMI did not belong to the cartridge.
    ld sp,#0xfff0
    ld hl,#boot
    push hl
    ld a,#3
    out (0x0c),a
    retn
prepare_slot:
    ; Execute JR -2 from RAM across a cartridge ROM switch.
    ld bc,#0x0800
    call write_ym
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
