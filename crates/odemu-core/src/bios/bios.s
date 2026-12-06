; odemu's own BIOS: the program in the 8048's 1 KB of ROM, which every cartridge relies on.
;
; It is written from what games are seen to do, and from watching a dump of a developer's own
; console where it meets the game (docs/hw/bios.md, and the harness's guides/firmware.md). It is
; never written from the original's code: nobody here has disassembled it or read a listing.
; Each routine sits at the address where games call it; what each does, and how that was found,
; is in docs/hw/bios.md.
;
; Built by build.rs with forge-mcs48's assembler. What no line writes is RET.
;
; Registers: games run in register bank 1. Bank 0 is the BIOS's own while an interrupt is
; served: R0 and R1 point into memory, R3 counts the frames of the note that plays, R4 is the
; place in the tune, R5 and R6 keep the interrupted A and port 1. R2 and R7 of bank 0 are ours
; outside the interrupt too.

; The cartridge's addresses (Dan Boris, 6.1; seen at the boundary).
CART_RESET      equ $400
CART_IRQ        equ $402
CART_TIMER      equ $404
CART_VBLANK     equ $406
CART_START      equ $408
CART_NOTE       equ $40A

; The 8244's registers.
VDC_CONTROL     equ $A0
VDC_STATUS      equ $A1
VDC_COLLIDE     equ $A2
VDC_COLOUR      equ $A3
VDC_SOUND       equ $A7
VDC_SOUND_CTRL  equ $AA

; The CPU's RAM that the BIOS keeps.
FRAMES          equ $3E     ; counted up once a frame
FLAGS           equ $3F     ; bit 6: a tune plays; bit 7: set by $134

; Port 1 (Dan Boris, 1.1): bit 2 the keyboard, 3 the 8244, 4 the RAM (each on when low), 6 copy.

        org 0
        jmp CART_RESET
        org 3
        jmp CART_IRQ
        org 7
        jmp CART_TIMER

; ---- $009: the interrupt's own work begins. Keeps A and port 1 in bank 0, turns the 8244 on,
; reads its status into A (which clears its interrupt), and goes to the cartridge's $406.
        org $009
irq:    sel rb0
        mov r5,a
        in a,p1
        mov r6,a
        jmp irq_2

; ---- $014: the end of an interrupt: port 1 and A as they were, and RETR.
        org $014
irq_end:
        mov a,r6
        outl p1,a
        mov a,r5
        retr

; ---- $01A: the V-blank work: counts the frame, and plays the tune.
        org $01A
vblank: mov r0,#FRAMES
; ---- $01C: the same, with R0 already at the frame counter.
        org $01C
vblank_count:
        inc @r0
        inc r0
        jmp vblank_2

; ---- $044: the next note of the tune, at R4 (bank 0).
        org $044
note:   jmp note_2

; ---- $0E7: port 1 for the 8244.
        org $0E7
vdc_on: orl p1,#$10
        anl p1,#$B7
        ret

; ---- $0EC: port 1 for the RAM.
        org $0EC
ram_on: orl p1,#$08
        anl p1,#$AF
        ret

; ---- $0F1: clears the 8244's objects and turns the display on, interrupts on, bank 1.
        org $0F1
clear:  call vdc_on
        call display_off
        call clear_objects
        en i
        sel rb1
        jmp display_on

; ---- $11C: display off: bits 5 and 3 of $A0 cleared, with bank 0's R0; back in bank 1.
        org $11C
display_off:
        sel rb0
        mov r0,#VDC_CONTROL
        movx a,@r0
        anl a,#$D7
        movx @r0,a
        sel rb1
        ret

; ---- $127: display on: bits 5 and 3 of $A0 set, with bank 0's R0; back in bank 1.
        org $127
display_on:
        sel rb0
        mov r0,#VDC_CONTROL
        movx a,@r0
        orl a,#$28
        movx @r0,a
        sel rb1
        ret

; ---- $134: port 1 for the 8244, and bit 7 of the flags.
        org $134
flag7:  call vdc_on
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$80
        mov @r0,a
        ret

; ---- $14B: a character's pointer for the 8244: R5 (its number) times 8, less R4 (its Y) / 2,
; in 9 bits: the low 8 in R5, the ninth in bit 0 of R6 (its colour). A is R6; carry and auxiliary
; carry are clear.
        org $14B
char_pointer:
        jmp char_pointer_2

; ---- $176: waits for the next frame's interrupt to have been served. A and the registers stay.
        org $176
wait_frame:
        jmp wait_frame_2

; ---- $1A2: starts the tune at A: bank 0's R4 is the tune, R3 1 frame; bit 6 of the flags;
; interrupts on. R0 (bank 0) is left at the flags, and A is them.
        org $1A2
tune:   jmp tune_2

; ---- $1B0: A is the frame counter.
        org $1B0
frames: mov r0,#FRAMES
        mov a,@r0
        ret

; ---- $2C3: game select. Shows our prompt, waits for a key, and starts the cartridge at $408 with
; the key in A and bank 1's R1: row * 8 + 7 - column of the keyboard's matrix.
        org $2C3
select: jmp select_2

; ---- $38F: reads a joystick. R1 (0 or 1) chooses it. Gives R1 its bits as read (0 when held),
; R2 its X (-1 left, 1 right), R3 its Y (-1 up, 1 down), F0 its button; port 1 as it was, and in
; A and R0.
        org $38F
joystick:
        jmp joystick_2

; ---- $3EA: puts a character: R0 its place in the 8244, R3 X, R4 Y, R5 its number, R6 its colour.
        org $3EA
put_char:
        jmp put_char_2

; ---------------------------------------------------------------------------------------------
; The bodies, where there is room.

        org $050
irq_2:  orl p1,#$10
        anl p1,#$B7
        mov r0,#VDC_STATUS
        movx a,@r0
        jmp CART_VBLANK

        org $265
vblank_2:
        ; F1 tells the program that a frame has passed (seen: set by the V-blank work).
        clr f1
        cpl f1
        mov a,@r0
        jb7 .flush
.tune:  mov r1,#FLAGS
        mov a,@r1
        jb6 .playing
        jmp irq_end
.playing:
        djnz r3,.wait
        ; The cartridge's $40A gets the flags, complemented (seen: $BF while a tune plays).
        cpl a
        jmp CART_NOTE
.wait:  jmp irq_end
        ; The update queue: records down from $7F, each a count, an address, and the data under
        ; them, last first; a count of 0 ends it. The objects are hidden while it is written, and
        ; the display's bits of $A0 wait in the flags' bits 5 and 3 meanwhile.
.flush: mov r1,#VDC_CONTROL
        movx a,@r1
        anl a,#$28
        orl a,@r0
        mov @r0,a
        movx a,@r1
        anl a,#$D7
        movx @r1,a
        ; Copy mode: reads from the RAM, writes to the 8244.
        anl p1,#$E7
        orl p1,#$40
        mov r0,#$7F
.record:
        movx a,@r0
        jz .flushed
        mov r2,a
        dec r0
        movx a,@r0
        mov r1,a
        dec r0
.byte:  movx a,@r0
        movx @r1,a
        inc r1
        dec r0
        djnz r2,.byte
        jmp .record
.flushed:
        anl p1,#$BF
        orl p1,#$10
        mov r1,#FLAGS
        mov a,@r1
        anl a,#$28
        mov r2,a
        mov a,@r1
        anl a,#$57
        mov @r1,a
        mov r1,#VDC_CONTROL
        movx a,@r1
        orl a,r2
        movx @r1,a
        jmp .tune

        org $070
; The tune: ours is silence for now, which ends at once.
note_2: mov r1,#FLAGS
        mov a,@r1
        anl a,#$BF
        mov @r1,a
        mov r0,#VDC_SOUND_CTRL
        clr a
        movx @r0,a
        jmp irq_end

tune_2: sel rb0
        mov r4,a
        mov r3,#1
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$40
        mov @r0,a
        en i
        sel rb1
        ret

        org $23C
wait_frame_2:
        clr f1
.wait:  jf1 .done
        jmp .wait
.done:  ret

        org $1B4
clear_objects:
        mov r0,#0
        mov a,#$F8
.next:  movx @r0,a
        inc r0
        mov r2,a
        mov a,r0
        jb7 .done
        mov a,r2
        jmp .next
.done:  ret

char_pointer_2:
        mov a,r6
        anl a,#$FE
        mov r6,a
        mov a,r5
        rl a
        rl a
        rl a
        mov r5,a
        anl a,#1
        orl a,r6
        mov r6,a
        mov a,r5
        anl a,#$F8
        mov r5,a
        mov a,r4
        clr c
        rrc a
        cpl a
        clr c
        cpl c
        addc a,r5
        mov r5,a
        jc .no_borrow
        mov a,r6
        xrl a,#1
        mov r6,a
.no_borrow:
        mov a,psw
        anl a,#$3F
        mov psw,a
        mov a,r6
        ret

        org $200
put_char_2:
        call char_pointer
        mov a,r4
        movx @r0,a
        inc r0
        mov a,r3
        movx @r0,a
        inc r0
        mov a,r5
        movx @r0,a
        inc r0
        mov a,r6
        movx @r0,a
        inc r0
        ; X moves on by 8, but not inside a quad, whose characters share their place.
        mov a,r0
        add a,#$C0
        jnc .single
        mov a,r0
        anl a,#$0F
        xrl a,#4
        jnz .done
.single:
        mov a,r3
        add a,#8
        mov r3,a
.done:  mov a,r6
        clr c
        ret

        org $2CA
joystick_2:
        in a,p1
        mov r0,a
        mov a,r1
        anl a,#7
        mov r2,a
        in a,p2
        anl a,#$F8
        orl a,r2
        outl p2,a
        ; Keyboard and joysticks on; the 8244 and the RAM off.
        orl p1,#$18
        anl p1,#$FB
        ins a,bus
        mov r1,a
        mov a,r0
        outl p1,a
        ; X: right is bit 1, left bit 3.
        mov r2,#0
        mov a,r1
        jb1 .not_right
        mov r2,#1
.not_right:
        jb3 .not_left
        mov r2,#$FF
.not_left:
        ; Y: up is bit 0, down bit 2.
        mov r3,#0
        jb2 .not_down
        mov r3,#1
.not_down:
        jb0 .not_up
        mov r3,#$FF
.not_up:
        clr f0
        jb4 .no_button
        cpl f0
.no_button:
        mov a,r0
        ret

        org $300
; Game select: our own prompt, "PICK A GAME", in white.
select_2:
        dis i
        mov a,#$B7
        outl p1,a
        call display_off
        call clear_objects
        mov r0,#VDC_SOUND_CTRL
        clr a
        movx @r0,a
        mov r0,#VDC_COLOUR
        movx @r0,a
        ; The prompt, as single characters from $10.
        sel rb1
        mov r0,#$10
        mov r3,#$2C
        mov r4,#$60
        mov r1,#0
.text:  mov a,r1
        add a,#low(prompt)
        movp a,@a
        mov r5,a
        mov r6,#$0E
        call put_char
        inc r1
        mov a,r1
        xrl a,#11
        jnz .text
        call display_on
        en i
        ; Wait for a key: rows 0 to 5 of port 2, with the keyboard on.
.scan:  anl p1,#$FB
        mov r2,#0
.row:   in a,p2
        anl a,#$F8
        orl a,r2
        outl p2,a
        in a,p2
        jb4 .next_row
        ; A key: row * 8 + 7 - column (column in bits 5 to 7).
        swap a
        rr a
        anl a,#7
        cpl a
        anl a,#7
        mov r1,a
        mov a,r2
        rl a
        rl a
        rl a
        orl a,r1
        mov r1,a
        jmp .got
.next_row:
        inc r2
        mov a,r2
        xrl a,#6
        jnz .row
        jmp .scan
.got:   orl p1,#$04
        call display_off
        call clear_objects
        call display_on
        mov r0,#FLAGS
        mov a,#$40
        mov @r0,a
        mov r0,#$40
        mov a,r1
        jmp CART_START

prompt: db 15, 22, 35, 31, 12, 32, 12, 28, 32, 38, 18

; ---------------------------------------------------------------------------------------------
; Entries that games use and ours has no routine for yet: each returns at once. They are written
; here so that the assembler refuses a body that runs into one.
        org $032
        ret
        org $04A
        ret
        org $04B
        ret
        org $089
        ret
        org $08B
        ret
        org $098
        ret
        org $0B0
        ret
        org $0BA
        ret
        org $102
        ret
        org $106
        ret
        org $13D
        ret
        org $145
        ret
        org $15D
        ret
        org $16B
        ret
        org $16F
        ret
        org $171
        ret
        org $17C
        ret
        org $197
        ret
        org $1FC
        ret
        org $22E
        ret
        org $23A
        ret
        org $261
        ret
        org $263
        ret
        org $2C8
        ret
        org $37F
        ret
        org $383
        ret
        org $387
        ret
        org $38B
        ret
        org $3B1
        ret
        org $3CF
        ret
        org $3DD
        ret
