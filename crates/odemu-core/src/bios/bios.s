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

; The names that both banks use are in common.s, which the build puts before this file.

; Port 1 (Dan Boris, 1.1): bit 2 the keyboard, 3 the 8244, 4 the RAM (each on when low), 6 copy.

        org 0
        jmp CART_RESET
        org 3
        jmp CART_IRQ
        org 7
        jmp CART_TIMER

; The way back from the second bank (common.s): after its MOVD P4,A at BACK comes RET here.
        org BACK + 1
        ret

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

; ---- $01A: the V-blank work: counts the frame (0 to 59), and plays the tune. In the original's
; order and time (seen with odemu-dev taps: $A2 read 7 cycles after $01A): the count, the collision
; register into $3D, the count's wrap.
        org $01A
vblank: mov r0,#FRAMES
; ---- $01C: the same, with R0 already at the frame counter.
        org $01C
vblank_count:
        inc @r0
        ; F1 tells the program that a frame has passed (seen: set by the V-blank work).
        clr f1
        mov r1,#VDC_COLLIDE
        movx a,@r1
        mov r1,#COLLIDED
        mov @r1,a
        ; The frame counter's low 6 bits go from 0 to 59 and round again, its bits 7 and 6 kept
        ; (seen: $3B to 0, $7B to $40, $BB to $80).
        mov a,@r0
        anl a,#$3F
        xrl a,#$3C
        jnz .counted
        mov a,@r0
        anl a,#$C0
        mov @r0,a
.counted:
        inc r0
        jmp vblank_2

; ---- $032: the tune's frames, for a game that runs its own interrupt: while a tune plays (bit 6
; of the flags), R3 (bank 0) counts down, and at 0 the cartridge's $40A gets the flags,
; complemented, as from the V-blank work; otherwise it returns.
        org $032
tick:   jmp tick_2

; ---- $03A: tune countdown and interrupt return (Robot City calls this directly from its own
; interrupt: when $3F bit 6 is set, R3 counts down and at 0 jumps to $40A with ~$3F in A;
; otherwise restores P1/A and returns from interrupt; seen with notes --only 03A).
        org $03A
tick_irq:
        movd p5,a
        org $03E
        jmp CART_NOTE
        org $041
        mov a,r1
        jmp CART_START

; ---- $0B0's held-key mark (5 bytes, jumps to keys_end; 389 cycles total).
        org $034
keys_held:
        mov a,r1
        orl a,#$C0
        jmp keys_end

; ---- $044: the tune's next command, at R4 (bank 0) in the page of sounds and tunes ($300): its
; first byte to R1 and the second to R2, R4 on by one; then as $04B.
        org $044
note:   mov a,r4
        movp3 a,@a
        mov r1,a
        inc r4
        mov a,r4
        movp3 a,@a
; ---- $04A: as $04B, with R2 = A.
        org $04A
note_a: mov r2,a
; ---- $04B: plays a command: R1 is it, R2 its place or value (the commands are in
; docs/hw/bios.md). R3 gets its frames, R4 goes on by one more when it has a second byte, and it
; ends the interrupt.
        org $04B
; Each command in the original's time and with its registers (seen with odemu-dev notes --only 04B
; --set R1=..: 0x 23 cycles, 1x 13, 2x 27, 4x 22, 8x 62; Alpine Skiing).
play:   mov a,r1
        jb7 sound_2
        jb6 .control
        jb5 .rest
        jb4 .jump
        ; 0x: the tune ends (bit 6 of the flags, with R1); the sound goes on as it is.
        mov r1,#FLAGS
        mov a,@r1
        anl a,#$BF
        mov @r1,a
        jmp irq_end
        ; 1x: the tune goes on at R2 at once: R4 and A = R2, and the cartridge's $40A, which plays
        ; the command there in the same interrupt.
.jump:  mov a,r2
        mov r4,a
        jmp CART_NOTE
        ; 2x: a rest: the sound off, R2 = 0.
.rest:  anl a,#$1F
        mov r3,a
        mov r2,#0
        jmp .control_2
        ; 4x: $AA = R2.
.control:
        anl a,#$3F
        mov r3,a
        inc r4
.control_2:
        mov a,r2
        mov r0,#VDC_SOUND_CTRL
        movx @r0,a
        jmp irq_end

; ---- $0B0: reads the keyboard. Rows 0 to 5 through port 2 (F0 + the row), with the keyboard on
; and the RAM off; port 2's bit 4 is low when a key of the row is held, and bits 5 to 7 are its
; column. With a key, port 2 is read again for as long as the original takes, and bank 0's R1 is its
; code (row * 8 + 7 - column), R0 its column's bits and its row, and A and R7 the code, with bits 7
; and 6 set when R7 already had the same code (still held). With none, A and R7 are FF and R0 is
; F6. R2 is 0, R6 port 1 as it was, which it gets back; port 2 stays at the last row read.
; Interrupts off while scanning, enabled on return; bank 1 at the end (385 cycles new key, 389
; held, 89 none; seen with odemu-dev notes --only 0B0 --keys --set IE=0, and taps).
        org $0B0
keys:   sel rb0
        dis i
        in a,p1
        mov r6,a
        orl p1,#$18
        anl p1,#$FB
        jmp keys_scan

; ---- $089: the update queue written now, from its top: R0 = $7F, then as $08B, which writes it
; from R0 down (display off, copy mode, records of count/address/bytes until 0), then falls into
; $098 (port 1 for the 8244 and the display on). Inline in bank 0 so every path matches the
; original's cycle count (32 cycles empty from $089; seen with odemu-dev taps and compare).
        org $089
flush_top:
        mov r0,#$7F
        org $08B
flush_now:
        mov r1,#VDC_CONTROL
        movx a,@r1
        anl a,#$D7
        movx @r1,a
        orl p1,#$58
        anl p1,#$E7
flush_check:
        movx a,@r0
        jnz flush_loop
        org $098
show:   orl p1,#$58
        anl p1,#$B7
        mov r1,#VDC_CONTROL
        movx a,@r1
        orl a,#$28
        movx @r1,a
        ret
flush_loop:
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
        jmp flush_check

; ---- $0E7: port 1 for the 8244 (bits 3 and 4 set first, as the original's).
        org $0E7
vdc_on: orl p1,#$18
        anl p1,#$B7
        ret

; ---- $0EC: port 1 for the RAM (bits 3 and 4 set first, as the original's).
        org $0EC
ram_on: orl p1,#$18
        anl p1,#$AF
        ret

; ---- $0F1, $0FE, $102 and $106: clear the RAMs and the 8244, as the original's in what they write
; and in their time (2368, 2231, 1709 and 1199 cycles; seen with odemu-dev taps and notes: The
; Blobbers, Q-Bert, Buraco Negro, Robot City, Frogger). $106: port 1 for the 8244, display off,
; $FF-$80 = 0 and $7F-$00 = $F8 from the top down, interrupts on, display on. $102: the RAM's
; $7F-$00 = A with port 1 as it is, then $106. $0FE: port 1 for the RAM, $FF-$00 = A, then $106.
; $0F1: port 1 for the 8244, the CPU's RAM $20-$3F = 0, then $0FE (so with A = 0). Port 1 is set
; with bits 3 and 4 high first. $0FE, $102 and $106 are in the second bank (bios_ext.s).
        org $0F1
clear:  orl p1,#$18
        anl p1,#$B7
        clr a
        mov r0,#$3F
        mov r1,#$20
.byte:  mov @r0,a
        dec r0
        djnz r1,.byte
        ; and on as $0FE.
        org $0FE
clear_all:
        movd p5,a
        org $102
clear_low:
        movd p5,a
        org $106
clear_vdc:
        movd p5,a

; ---- $11C: display off: bits 5 and 3 of $A0 cleared, with bank 0's R0; back in bank 1. $A0 read
; and written at the original's cycles, and 14 cycles in all.
        org $11C
display_off:
        sel rb0
        nop
        mov r0,#VDC_CONTROL
        movx a,@r0
        anl a,#$D7
        movx @r0,a
        nop
        sel rb1
        ret

; ---- $127: display on: interrupts on, bits 5 and 3 of $A0 set, with bank 0's R0; back in bank 1
; (14 cycles; seen with odemu-dev notes --only 127 --set IE=0: Atlantis, War of Nerves).
        org $127
display_on:
        sel rb0
        en i
        mov r0,#VDC_CONTROL
        movx a,@r0
        orl a,#$28
        movx @r0,a
        nop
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

; ---- $14B: a character's pointer for the 8244: R5 (its number) shifted left 3 times through the
; carry (so a number from $40 on leaves its bits 7 and 6 in bits 1 and 0), less R4 (its Y) / 2 by
; adding its complement: the low 8 bits in R5, the ninth (the number's bit 5, turned over when
; something is borrowed, and when Y / 2 is 0, as the add then gives no carry) in bit 0 of R6 (its
; colour). The flags are the add's; A is R5 when nothing was borrowed, else R6. 24 cycles from
; the call, or 33 when something is borrowed, as the original's. (Seen with odemu-dev notes --only 14B --vary R5 --set R4=..
; --regs: Billiard Americain.)
        org $14B
char_pointer:
        jmp char_pointer_2

; ---- $16B: the 8244's characters ($10 to $3F) to $F8, or what port 1 chooses: A = $F8, then as
; $16D. $16D: R0 = $10, then as $16F. $16F: R2 = 48, then as $171. $171: A into R2 bytes from R0,
; 5 cycles each; R0 ends after them, R2 at 0. (Seen with odemu-dev notes --regs and taps: Super
; Bee's $16B gives back R0 = $40 and A = $F8, Pocket Billiards's $16F writes 48 bytes of RAM from
; its R0, The Mousing Cat's $171 R2 bytes.)
        org $16B
fill_chars:
        mov a,#$F8
        mov r0,#$10
fill_48:
        mov r2,#48
fill:   movx @r0,a
        inc r0
        djnz r2,fill
        ret

; ---- $15D: the next random number: A added to R5; when that carries, A is the sum (6 cycles);
; otherwise R6's bit 0 turns over and A is R6 (15 cycles). The flags are the add's.
; (Seen with odemu-dev notes --only 15D --regs: Invaders from Hyperspace.)
        org $15D
random: add a,r5
        mov r5,a
        jc .sum
        nop
        nop
        nop
        nop
        nop
        mov a,r6
        xrl a,#1
        mov r6,a
.sum:   ret

; ---- $3CF's body: R4 the quotient, R5 and A the remainder, R6 = -R3; the flags of adding R3
; back to the last subtraction. 15 cycles and 4 more for each step of the quotient in the original.
; (Seen with odemu-dev notes --only 3CF --returns --vary R2 --set R3=..: Bombardeio Submarino.)
        org $252
divide_2:
        mov a,r3
        cpl a
        inc a
        mov r6,a
        mov r4,#$FF
        mov a,r2
.step:  inc r4
        add a,r6
        jc .step
        add a,r3
        mov r5,a
        ret

; ---- $3DD's body: A = R2 times R3 (the low 8 bits), R2 ending at 0, with the last add's flags;
; when R2 or R3 is 0, A = 0 and nothing else changes. 9 cycles and 3 for each add in the original.
; (Labyrinth Game.)
        org $18B
multiply_2:
        mov a,r2
        jz .done
        mov a,r3
        jz .done
        clr a
.add:   add a,r3
        djnz r2,.add
.done:  ret

; ---- $176: waits for the next frame's interrupt to have been served, with interrupts on (seen:
; a game that calls it with them off gets them on, and one V-blank already waiting is the frame).
; A and the registers stay.
; The loop in place, as the original's (seen: an interrupt there comes back to $178 or $17A).
        org $176
wait_frame:
        clr f1
        en i
.wait:  jf1 page1_ret
        jmp .wait

; ---- $1A2: starts the tune at A: bank 0's R4 is the tune, R3 1 frame; bit 6 of the flags, with
; bank 0's R1 at them; interrupts on; bank 1. As long as the original's (15 cycles; the original
; leaves bank 0's R0 alone and R1 at the flags).
        org $1A2
tune:   sel rb0
        mov r4,a
        mov r3,#1
        mov r1,#FLAGS
        mov a,@r1
        orl a,#$40
        mov @r1,a
        en i
        nop
        sel rb1
        ret

; ---- $1B0: the clock, in the second bank (bios_ext.s).
        org $1B0
clock:  movd p5,a

; ---- $2C3: game select: the RAMs and the 8244 cleared as $0F1 does, then $2C8. $2C8: the
; prompt, a key, and the cartridge's $408 with the key in A and bank 1's R1: row * 8 + 7 - column
; of the keyboard's matrix (seen with odemu-dev taps: Alien Invaders - Plus, Catch the Ball).
        org $2C3
select: call clear
        nop
        nop
        nop
        org $2C8
        jmp select_prompt

; ---- $37F, $383, $387 and $38B: the cartridge's bank (port 1's bits 1 and 0) changed, then the
; cartridge's $408, in 4 cycles as the original's (seen with odemu-dev taps: Atlantis $B7 to $B6,
; Killer Bees $AF to $AD and $AF to $AC, Atlantis $AE to $AF).
        org $37F
bank_door:
        anl p1,#$FE
        jmp CART_START
        anl p1,#$FD
        jmp CART_START
        anl p1,#$FC
        jmp CART_START
        orl p1,#$03
        jmp CART_START

; ---- $38F: reads a joystick. R1 (0 or 1) chooses it. Gives R1 its bits as read (0 when held),
; R2 its X (-1 left, 1 right), R3 its Y (-1 up, 1 down), F0 its button; port 1 as it was, and in
; A and R0.
        org $38F
joystick:
        jmp joystick_2

; ---- $3CF: R2 divided by R3, and $3DD: R2 times R3; their bodies are in the first bank's free
; places, so that the page of sounds keeps its bytes (2 cycles more than the original's each).
        org $3CF
divide: jmp divide_2
        org $3DD
multiply:
        jmp multiply_2

; ---- $3EA: puts a character: R0 its place in the 8244, R3 X, R4 Y, R5 its number, R6 its colour.
        org $3EA
put_char:
        jmp put_char_2

; ---------------------------------------------------------------------------------------------
; The bodies, where there is room.

        org $107
; As long as the original's: 21 cycles from $009 to the cartridge's $406 when $A1 bit 3 is set
; (V-blank), or 24 cycles restoring P1/A and RETR when bit 3 is clear (H-blank / non-V-blank;
; seen with odemu-dev compare: Blockout + Breakdown, Le Mur Magique, Laser War).
irq_2:  orl p1,#$18
        anl p1,#$B7
        nop
        nop
        mov r0,#VDC_STATUS
        movx a,@r0
        jb3 .vblank
        mov a,r6
        outl p1,a
        mov a,r5
        retr
.vblank:
        jmp CART_VBLANK

        org $265
; In the original's time by path, from $01A to the end (seen with odemu-dev taps, over games): 31
; cycles with no tune, 33 while a tune counts down, 33 to the cartridge's $40A for a note, 4 more
; when the frame counter goes round, 40 with the update queue.
vblank_2:
        cpl f1
        mov a,@r0
        jb7 .flush
        nop
.flags: jb6 .playing
        ; As $014, in place, in the original's time.
        nop
        mov a,r6
        outl p1,a
        mov a,r5
        retr
.playing:
        djnz r3,.wait
        ; The cartridge's $40A gets the flags, complemented (seen: $BF while a tune plays).
        cpl a
        jmp CART_NOTE
        ; As $014, in place, in the original's time.
.wait:  nop
        mov a,r6
        outl p1,a
        mov a,r5
        retr
        ; The update queue, as $089 writes it: display off, copy mode, records down from $7F (a
        ; count, an address and the data under them, last first) until a count of 0, then the
        ; display on (as the original does, whatever it was) and bit 7 of the flags cleared.
.flush: anl a,#$7F
        mov @r0,a
        nop
        mov r0,#$7F
        mov r1,#VDC_CONTROL
        movx a,@r1
        anl a,#$D7
        movx @r1,a
        orl p1,#$58
        anl p1,#$E7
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
        orl p1,#$58
        anl p1,#$B7
        mov r1,#VDC_CONTROL
        movx a,@r1
        orl a,#$28
        movx @r1,a
        mov r1,#FLAGS
        mov a,@r1
        jmp .flags


        org $0CF
        ; 8x: the sound at place R2: $A7, $A8, $A9 and $AA from the page of sounds, the sound
        ; off meanwhile.
sound_2:
        anl a,#$7F
        mov r3,a
        mov r0,#VDC_SOUND_CTRL
        clr a
        movx @r0,a
        ; $A7, $A8 and $A9 9 cycles apart, then $AA 16 cycles after, and the interrupt's end 5
        ; after that, as the original's (seen with odemu-dev taps: Frogger).
        mov r0,#VDC_SOUND
        mov r1,#3
.byte:  mov a,r2
        movp3 a,@a
        movx @r0,a
        inc r0
        inc r2
        djnz r1,.byte
        mov a,r2
        movp3 a,@a
        jmp sound_3


        org $07E
; The end of $04B's 8x: R0 at $AA, R1 at 0 and R2 with what $AA got (seen after the original's
; notes); the MOVPs only take time.
sound_3:
        mov r2,a
        movp a,@a
        mov a,r2
        inc r4
        movx @r0,a
        movp a,@a
        mov a,r6
        outl p1,a
        mov a,r5
        retr

        org $072
tick_2: mov r1,#FLAGS
        mov a,@r1
        jb6 .playing
        ret
.playing:
        djnz r3,.wait
        cpl a
        jmp CART_NOTE
.wait:  ret

        org $2AE
keys_scan:
        mov r0,#$F0
        mov r2,#6
; Each row in 10 cycles, as the original's.
keys_row:
        mov a,r0
        outl p2,a
        in a,p2
        jb4 .next
        jmp keys_found
.next:  inc r0
        djnz r2,keys_row
        nop
        mov a,#$FF
        jmp keys_end

        org $14D
keys_found:
        ; 48 reads more, 7 cycles each, as the original's.
        mov r2,#48
.again: in a,p2
        anl a,#$E7
        mov r0,a
        djnz r2,.again
        ; The code: the row times 8, and 7 less the column.
        swap a
        rr a
        xrl a,#7
        mov r1,a
        jmp keys_mark

        org $0BC
        ; New key falls straight into keys_end (385 cycles); held key branches to keys_held (389).
keys_mark:
        mov a,r7
        xrl a,r1
        anl a,#$3F
        jz keys_held
        mov a,r1
keys_end:
        mov r7,a
        mov a,r6
        outl p1,a
        en i
        mov a,r7
        sel rb1
        ret



        org $198
new_key_2:
        call wait_frame
        call keys
        jb7 new_key_2
; A RET in page 1, for $176's JF1.
page1_ret:
        ret

        org $1B4
char_pointer_2:
        mov a,r5
        clr c
        rlc a
        rlc a
        rlc a
        mov r5,a
        ; The carry (the ninth bit) into R6's bit 0: its bit 0 round to bit 7, then back through
        ; the carry.
        mov a,r6
        rr a
        rlc a
        mov r6,a
        mov a,r4
        clr c
        rrc a
        cpl a
        inc a
        add a,r5
        mov r5,a
        nop
        jc .done
        mov a,r6
        xrl a,#1
        mov r6,a
        ; As long as the original's when something is borrowed (33 cycles; 24 when not).
        nop
        nop
        nop
        nop
        nop
.done:  ret

        org $200
put_char_2:
        mov a,r4
        movx @r0,a
        inc r0
        ; X, and X moves on by 8: for a single character, and in a quad only at its first
        ; character, as the 4 share their X (seen: the original skips the others' X).
        mov a,r0
        add a,#$C0
        jnc .x
        mov a,r0
        anl a,#$0F
        xrl a,#1
        jz .x
        inc r0
        jmp .pointer
.x:     mov a,r3
        movx @r0,a
        inc r0
        add a,#8
        mov r3,a
        ; The pointer and colour last, so that the flags are $14B's, as the original leaves them.
.pointer:
        call char_pointer
        mov a,r5
        movx @r0,a
        inc r0
        mov a,r6
        movx @r0,a
        inc r0
        ret

        org $2CA
joystick_2:
        ; In the original's order (seen with odemu-dev taps: Football Electronique): port 1 kept,
        ; its bits 3 and 4 set, then bits 5 and 2 cleared (keyboard and joysticks on, the 8244 and
        ; the RAM off); port 2 = $F0 + R1 (the stick, 0 or 1); the bus; then port 1 back.
        ; Dispatches all 16 direction states via JMPP @A to match the original's exact timing
        ; (34 cycles neutral, +1 per held direction/fire; notes --only 38F: Freedom Fighters).
        in a,p1
        mov r0,a
        orl p1,#$18
        anl p1,#$DB
        mov a,r1
        orl a,#$F0
        outl p2,a
        clr a
        mov r2,a
        mov r3,a
        clr f0
        ins a,bus
        mov r1,a
        jb4 .no_fire
        cpl f0
.no_fire:
        orl a,#$F0
        jmpp @a
joystick_end:
        mov a,r0
        outl p1,a
        ret
j_0_2:  nop
        nop
        jmp joystick_end
j_ur:   dec r3
        inc r2
        jmp joystick_end
j_dl:   inc r3
        dec r2
        jmp joystick_end
        org $2F0
        db low(j_0_2), low(j_rdl), low(j_udl), low(j_dl)
        db low(j_url), low(j_0_2), low(j_ul),  low(j_l)
        db low(j_urd), low(j_dr),  low(j_0_2), low(j_d)
        db low(j_ur),  low(j_r),   low(j_u),   low(j_0)

        org $221
j_url:  nop
        nop
j_u:    dec r3
        jmp joystick_end
j_urd:  nop
        nop
j_r:    inc r2
        jmp joystick_end

        org $22F
j_rdl:  nop
        nop
j_d:    inc r3
        jmp joystick_end
j_udl:  nop
        nop
j_l:    dec r2
        jmp joystick_end

        org $23B
j_ul:   dec r3
        dec r2
        jmp joystick_end

        org $2AA
j_dr:   inc r3
        inc r2
        jmp joystick_end

        org $2C1
j_0:    jmp joystick_end

; $2C8: display off, then the prompt as the original shows it: SELECT GAME in single characters
; from the 8244's $10, at Y = $70 and X from $28, 8 dots apart, each letter in the next colour (the
; colour byte $04, $06, ... $18); bank 1's R3 to R6 are left as the original leaves them for the
; cartridge ($80, $70, $58, $1A), from the same loop.
        org $183
select_prompt:
        call display_off
        movd p5,a
        org $189
        jmp select_keys

; ---- $0BA: $0B0's scan from the row in R0 (port 2 gets it), without $0B0's start (seen with
; odemu-dev taps: 4 in 1 Row, R0 = 0: port 2 = 0, a key read there, A = R7 = bank 0's R1 = 7,
; port 1 = R6).
        org $0BA
keys_from_row:
        jmp keys_row

        org $1E8
; Waits for a key once a frame with $0B0, as the original is seen to: its code (without the bits
; of a key still held) in bank 1's R1. $0B0 leaves it in bank 0's R7 too.
select_keys:
        call display_on
        mov a,#$4A
        call tune
        sel rb0
        mov r7,#$FF
        sel rb1
        ; A new key (bit 7 clear): the original waits for the next frame with $0B0's A as it is
        ; (an interrupt then keeps it in bank 0's R5).
.wait:  call wait_frame
        call keys
        jb7 .wait
        mov r1,a
        jmp select_go

        org $13F
; The end of game select, in the second bank (bios_ext.s), then $041 -> the cartridge's $408
; with the key in A and bank 1's R1 (R0 = $40, R2 = 0).
select_go:
        movd p5,a

; ---------------------------------------------------------------------------------------------
; Entries that games use and ours has no routine for yet: each returns at once. They are written
; here so that the assembler refuses a body that runs into one.
; ---- $13D: waits for a new key: each frame (as $176, with interrupts on) $0B0, until a key
; that was not held before (bit 7 clear); A, bank 0's R1 and R7 its code, as $0B0 leaves them.
; (Seen with odemu-dev taps: Speedway, Computer Programmer: the frame's interrupt, then $0B0.)
        org $13D
new_key:
        jmp new_key_2

; ---- $197: a character into a queue, $22B: char pointer for A then $22E, $22E: two bytes into
; one, $261: a character's pointer with $14B and then as $263: its pointer and colour into the 8244
; (in the second bank).
        org $197
queue_char:
        movd p5,a
        org $22B
char_push_two:
        movd p5,a
        org $22E
push_two:
        movd p5,a
        org $261
put_char_pointer:
        call char_pointer
put_pointer:
        movd p5,a

; The way from the second bank to $14B (common.s).
        org CHARPTR_FAR + 1
        call char_pointer
        movd p5,a

; ---- $145: starts the tune at A (as $1A2) and leaves A = 1, in 22 cycles (seen with odemu-dev
; notes --only 145: Chat et Souris).
        org $145
        call tune
        mov a,#1
        nop
        ret
; ---- $17C: two digits through the update queue from $7F, in the second bank (bios_ext.s).
; ---- $181: same from the caller's R0 with R2 already set and P1 for RAM (Mission Impossible).
        org $17C
digits: movd p5,a
        org $181
digits_at_r0:
        movd p5,a
; ---- $1FC: the clock's digits shown, in the second bank (bios_ext.s).
        org $1FC
clock_digits:
        movd p5,a
; ---- $23A: the clock's frame, in the second bank (bios_ext.s).
        org $23A
clock_frame:
        movd p5,a
; ---- $3B1: R2 and R3's low 4 bits are y and x (F is -1): R0 = y * 16 + x. When (x, y) is one of
; 7 steps, R1 is its number and A is 0: (+1, +1) 7, (+1, 0) 6, (+1, -1) 5, (0, -1) 4, (-1, -1) 3,
; (-1, 0) 2, (-1, +1) 1, tried from 7 down, 10 cycles each, as the original's; otherwise R1 is 0
; and A is R0 xor $1F, which the last try leaves (step 1 is $1F). Carry and auxiliary carry clear:
; the table's place keeps the tries' ADD from setting them. Nothing else changes. 22 cycles for
; step 7 to 84 for none in the original; ours 2 more, for the jump out of the page of sounds.
; (Seen with odemu-dev notes --only 3B1 --vary R2 --set R3=... --regs: Clay Pigeon and Frogger.)
        org $3B1
pos:    jmp pos_2
        org $1D2
pos_2:  mov a,r2
        anl a,#$0F
        swap a
        mov r0,a
        mov a,r3
        anl a,#$0F
        orl a,r0
        mov r0,a
        mov r1,#7
        ; Step 7 ($11) checked inline: saves 2 cycles on every path so all 8 outcomes match the
        ; original's 22..84 cycles despite the jump out of page 3.
        mov a,#$11
        xrl a,r0
        jz .done7
        dec r1
        jmp pos_loop
.done7: nop
        ret
        org $242
pos_loop:
        mov a,r1
        add a,#low(steps) - 1
        movp a,@a
        xrl a,r0
        jz .done
        djnz r1,pos_loop
.done:  ret
; R0 of each step, from 1 to 6 (step 7 = $11 is checked inline above).
steps:  db $1F, $0F, $FF, $F0, $F1, $01

; ---- $300-$3FF: the sounds and tunes, from tools/sound-area.py (docs/hw/bios.md). A sound is
; four bytes, $A7 $A8 $A9 $AA, from its place on; a tune is commands, from its place on.
        org $300
        db $00     ; $00 sound $00: tone 24 bits 111111111111000000000000 slow, volume 15; tune: end
        db $0F
        db $FF
        db $CF
        db $03     ; $04 sound $04: tone 12 bits 111111000000             slow, volume 15
        db $F0
        db $3F
        db $CF
        db $0F     ; $08 sound $08: tone  8 bits 11110000                 slow, volume 15
        db $0F
        db $0F
        db $CF
        db $1C     ; $0C sound $0C: tone  6 bits 111000                   slow, volume 15
        db $71
        db $C7
        db $CF     ; $0F sound $0F: silent
        db $33     ; $10 sound $10: tone  4 bits 1100                     slow, volume 15
        db $33
        db $33
        db $CF
        db $03     ; $14 sound $14: tone 12 bits 111111000000             fast, volume 15
        db $F0
        db $3F
        db $EF
        db $0F     ; $18 sound $18: tone  8 bits 11110000                 fast, volume 15
        db $0F
        db $0F
        db $EF
        db $1C     ; $1C sound $1C: tone  6 bits 111000                   fast, volume 15
        db $71
        db $C7
        db $EF
        db $33     ; $20 sound $20: tone  4 bits 1100                     fast, volume 15
        db $33     ; $21 sound $21: silent
        db $33
        db $EF
        db $55     ; $24 sound $24: tone  2 bits 10                       fast, volume 15
        db $55     ; $25 sound $25: silent
        db $55
        db $EF
        db $90     ; $28 sound $28: silent
        db $00
        db $00
        db $00
        db $21     ; $2C tune: rest for 1 frames
        db $00     ; $2D tune: end
        db $56     ; $2E sound $2E: noise from 1100101011111011         slow, volume 13; tune: $AA = $9F for 22 frames
        db $DF
        db $53     ; $30 tune: $AA = $9D for 19 frames
        db $DD
        db $50     ; $32 sound $32: noise from 1011001001011011         slow, volume  8; tune: $AA = $9A for 16 frames
        db $DA
        db $4D     ; $34 tune: $AA = $98 for 13 frames
        db $D8
        db $4A     ; $36 tune: $AA = $95 for 10 frames
        db $D5
        db $47     ; $38 sound $38: silent; tune: $AA = $92 for 7 frames
        db $D2
        db $21     ; $3A tune: rest for 1 frames
        db $00     ; $3B tune: end
        db $92     ; $3C tune: sound $20 for 18 frames
        db $20
        db $4A     ; $3E sound $3E: tone 24 bits 010010101011001101010010 fast, volume 11; tune: $AA = $8D for 10 frames
        db $CD
        db $52     ; $40 tune: $AA = $AB for 18 frames
        db $EB     ; $41 sound $41: silent
        db $4A     ; $42 sound $42: tone 24 bits 010010101001001101010010 fast, volume  7; tune: $AA = $89 for 10 frames
        db $C9     ; $43 sound $43: silent
        db $52     ; $44 sound $44: tone 24 bits 010100101110011101001010 slow, volume  5; tune: $AA = $A7 for 18 frames
        db $E7
        db $4A     ; $46 tune: $AA = $85 for 10 frames
        db $C5
        db $21     ; $48 sound $48: silent; tune: rest for 1 frames
        db $00     ; $49 tune: end
        db $85     ; $4A tune: sound $04 for 5 frames
        db $04
        db $85     ; $4C tune: sound $0C for 5 frames
        db $0C
        db $85     ; $4E tune: sound $14 for 5 frames
        db $14     ; $4F sound $4F: tone 24 bits 001110001010000100101000 slow, volume  5
        db $85     ; $50 sound $50: silent; tune: sound $1C for 5 frames
        db $1C
        db $85     ; $52 tune: sound $24 for 5 frames
        db $24
        db $21     ; $54 tune: rest for 1 frames
        db $00     ; $55 tune: end
        db $82     ; $56 tune: sound $1C for 2 frames
        db $1C
        db $21     ; $58 sound $58: silent; tune: rest for 1 frames
        db $00     ; $59 tune: end
        db $8A     ; $5A sound $5A: silent; tune: sound $00 for 10 frames
        db $00
        db $21     ; $5C tune: rest for 1 frames
        db $00     ; $5D tune: end
        db $85     ; $5E tune: sound $24 for 5 frames
        db $24
        db $85     ; $60 tune: sound $1C for 5 frames
        db $1C
        db $85     ; $62 tune: sound $14 for 5 frames
        db $14
        db $85     ; $64 tune: sound $0C for 5 frames
        db $0C
        db $85     ; $66 tune: sound $04 for 5 frames
        db $04
        db $21     ; $68 tune: rest for 1 frames
        db $00     ; $69 tune: end
        db $44     ; $6A sound $6A: noise from 1011001011111111         slow, volume 13; tune: $AA = $BF for 4 frames
        db $FF
        db $4D     ; $6C sound $6C: noise from 0001001010111011         slow, volume 10; tune: $AA = $9D for 13 frames
        db $DD
        db $48     ; $6E tune: $AA = $9A for 8 frames
        db $DA
        db $44     ; $70 tune: $AA = $95 for 4 frames
        db $D5
        db $42     ; $72 tune: $AA = $93 for 2 frames
        db $D3
        db $21     ; $74 tune: rest for 1 frames
        db $00     ; $75 tune: end
        db $00
        db $00
        db $00
        db $00
        db $00
        db $00     ; $7B sound $7B: silent
        db $00
        db $00
        db $20
        org $391
        db $89     ; $91 sound $91: noise from 1001100100111101         slow, volume 11
        db $BC
        db $99
        db $9B     ; $94 sound $94: silent
        db $00
        db $43     ; $96 sound $96: tone 24 bits 010111000000111111000010 slow, volume  5
        db $F0
        db $3A     ; $98 sound $98: tone 24 bits 111001001010000101011100 fast, volume 10
        db $85
        db $27     ; $9A sound $9A: silent
        db $AA
        db $00     ; $9C sound $9C: silent
        db $08
        db $A9     ; $9E sound $9E: tone 24 bits 010001010100100010010101 slow, volume 11
        db $12     ; $9F sound $9F: silent
        db $A2     ; $A0 sound $A0: tone 24 bits 010011001101001101000101 fast, volume  5
        db $CB
        db $32
        db $A5
        db $00
        db $00     ; $A5 sound $A5: silent
        db $A8     ; $A6 sound $A6: tone 24 bits 010011101101100000010101 fast, volume 11
        db $1B
        db $72     ; $A8 sound $A8: noise from 0101001111010101         slow, volume  2
        db $AB
        db $CA     ; $AA sound $AA: noise from 0111010101001001         slow, volume  5
        db $92
        db $AE     ; $AC sound $AC: silent
        db $95
        db $00
        db $39     ; $AF sound $AF: silent
        db $00
        org $3B3
        db $0F
        db $A8     ; $B4 sound $B4: silent
        db $FA
        db $00     ; $B6 sound $B6: silent
        db $0F
        db $00     ; $B8 sound $B8: noise from 0001010100010010         fast, volume  9
        db $48     ; $B9 sound $B9: silent
        db $A8     ; $BA sound $BA: silent
        db $B9     ; $BB sound $BB: tone 24 bits 110001001110000010011101 slow, volume  7
        db $07     ; $BC sound $BC: silent
        db $23
        db $C7
        db $69
        db $00
        db $00
        db $00     ; $C2 sound $C2: noise from 1001011101100011         fast, volume 13
        db $C6     ; $C3 sound $C3: tone 24 bits 101111011001011101100011 slow, volume  3
        db $E9     ; $C4 sound $C4: silent
        db $BD     ; $C5 sound $C5: silent
        db $83     ; $C6 sound $C6: silent
        db $10
        db $1F     ; $C8 sound $C8: silent
        db $0F
        db $00     ; $CA sound $CA: silent
        db $F0
        db $00     ; $CC sound $CC: noise from 1000100010000000         fast, volume 12
        db $01
        db $11
        org $3D1
        db $FB     ; $D1 sound $D1: tone 24 bits 111010001110110011011111 fast, volume 14
        db $37     ; $D2 sound $D2: noise from 0111010111101000         fast, volume 10
        db $17     ; $D3 sound $D3: silent
        db $AE     ; $D4 sound $D4: silent
        db $FA     ; $D5 sound $D5: noise from 0011100001110110         fast, volume  6
        db $6E     ; $D6 sound $D6: noise from 0110111100111000         slow, volume  6
        db $1C     ; $D7 sound $D7: silent
        db $F6     ; $D8 sound $D8: tone 24 bits 110101100110101101101111 fast, volume 13
        db $D6     ; $D9 sound $D9: tone 24 bits 101101011101011001101011 slow, volume  3
        db $6B     ; $DA sound $DA: noise from 1100000110110101         fast, volume 10
        db $AD
        db $83     ; $DC sound $DC: tone 24 bits 011010010101111111000001 fast, volume  1
        org $3DF
        db $E1     ; $DF sound $DF: noise from 1101111111000001         slow, volume  6
        db $83
        db $FB     ; $E1 sound $E1: tone 24 bits 101001110110100111011111 slow, volume  3
        db $96     ; $E2 sound $E2: silent
        db $E5     ; $E3 sound $E3: silent
        db $83     ; $E4 sound $E4: tone 24 bits 110101101110010011000001 fast, volume 10
        db $27     ; $E5 sound $E5: tone 24 bits 010101111101011011100100 fast, volume  6
        db $6B     ; $E6 sound $E6: tone 24 bits 011001110101011111010110 slow, volume  3
        db $EA     ; $E7 sound $E7: noise from 1100000101100111         fast, volume 12
        db $E6     ; $E8 sound $E8: silent
        db $83
        org $3EC
        db $18     ; $EC sound $EC: noise from 0100101100011111         fast, volume  9
        db $F8
        db $D2
        db $F9     ; $EF sound $EF: silent
        db $00
        db $90     ; $F1 sound $F1: tone 24 bits 000100001100000000001001 fast, volume 11
        db $03     ; $F2 sound $F2: silent
        db $08     ; $F3 sound $F3: silent
        db $AB     ; $F4 sound $F4: silent
        db $18     ; $F5 sound $F5: tone 24 bits 100001100010101000011000 slow, volume  3
        db $54     ; $F6 sound $F6: silent
        db $61     ; $F7 sound $F7: silent
        db $83     ; $F8 sound $F8: silent
        db $53     ; $F9 sound $F9: tone 24 bits 111000001111000011001010 slow, volume  6
        db $0F     ; $FA sound $FA: silent
        db $07     ; $FB sound $FB: silent
        db $C6     ; $FC sound $FC: noise from 0010011000001111         fast, volume  5
        db $F0     ; $FD sound $FD: silent
        db $64     ; $FE sound $FE: silent
        db $F5     ; $FF sound $FF: noise from 1111000000000000         fast, volume 15
