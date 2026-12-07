; odemu's BIOS, its second bank: routines that do not fit in the 8048's 1 KB. A game cannot see
; it: an entry in the first bank switches here with MOVD P5,A, and the routine goes on at the next
; address in this bank, and comes back through BACK or BACK_IRQ (common.s). The address after each
; entry ($08C, $099, $13E, $17D, $1B1, $23B, $3B2) and the ways back and across (common.s) hold
; their own bytes, so the routines' bodies keep clear of them.
;
; Built by build.rs with forge-mcs48's assembler, after common.s. What no line writes is RET.

        org BACK
        movd p4,a
        org BACK_IRQ
        movd p4,a

; ---- $3B1 (its entry in the first bank switches here): R2 and R3's low 4 bits are y and x
; (F is -1): R0 = y * 16 + x. When (x, y) is one of 7 steps, R1 is its number and A is 0:
; (+1, +1) 7, (+1, 0) 6, (+1, -1) 5, (0, -1) 4, (-1, -1) 3, (-1, 0) 2, (-1, +1) 1, tried from 7
; down, 10 cycles each, as the original takes; otherwise R1 is 0 and A is R0 xor $1F. Carry and
; auxiliary carry clear; nothing else changes. (Seen with odemu-dev notes --only 3B1 --vary R2
; --set R3=... --regs: Clay Pigeon and Frogger.)
        org $3B2
        jmp pos
        org $100
pos:    mov a,r2
        anl a,#$0F
        swap a
        mov r0,a
        mov a,r3
        anl a,#$0F
        orl a,r0
        mov r0,a
        mov r1,#7
.next:  mov a,r1
        add a,#low(steps) - 1
        movp a,@a
        xrl a,r0
        jz .done
        djnz r1,.next
        mov a,r0
        xrl a,#$1F
.done:  add a,#0
        jmp BACK
; R0 of each step, from 1 to 7.
steps:  db $1F, $0F, $FF, $F0, $F1, $01, $11

; ---- $17C (its entry in the first bank switches here): A as two digits, its high 4 bits and its
; low 4 bits (characters 0 to 15), at R3 (X) and R3 + 8, R4 (Y), in colour R6, for the 8244's
; objects from R1, through the update queue: a record at the RAM's $7F of 8 bytes (Y, X, pointer
; and colour of each), then 0. Port 1 for the RAM while it writes, then for the 8244 again, and
; bit 7 of the flags (as $0EC and $134). Gives back A and $3F as the flags, R0 = $3F, R2 = A, R3 +
; 16, R5 and R6 the second character's pointer and colour. (Seen with odemu-dev notes --only 17C
; --vary A --regs and taps: Armored Encounter, Dynasty.)
        org $17D
        jmp digits
        org $1C0
digits: mov r2,a
        orl p1,#$08
        anl p1,#$AF
        mov r0,#$7F
        mov a,#8
        movx @r0,a
        dec r0
        mov a,r1
        movx @r0,a
        dec r0
        mov a,r2
        swap a
        call digit
        mov a,r3
        add a,#8
        mov r3,a
        mov a,r2
        call digit
        clr a
        movx @r0,a
        mov a,r3
        add a,#8
        mov r3,a
        orl p1,#$10
        anl p1,#$B7
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$80
        mov @r0,a
        jmp BACK

; One character of the record, down from R0: Y, X, its pointer and colour, for the digit in A's
; low 4 bits: the 8244's pointer is the character times 8 less Y / 2, in 9 bits, the ninth in the
; colour's bit 0. R5 and R6 get the pointer's low 8 bits and the colour.
digit:  anl a,#$0F
        rl a
        rl a
        rl a
        mov r5,a
        mov a,r4
        movx @r0,a
        dec r0
        mov a,r3
        movx @r0,a
        dec r0
        mov a,r5
        jmp pointer

; The 8244's pointer and colour of a digit (A's low 4 bits, times 8 in R5 when it comes from digit)
; at Y = R4, down from R0: the digit times 8 less Y / 2, the ninth bit in the colour's bit 0. R5 and
; R6 get them.
digit_pointer:
        anl a,#$0F
        rl a
        rl a
        rl a
pointer:
        mov r5,a
        mov a,r4
        clr c
        rrc a
        cpl a
        inc a
        add a,r5
        mov r5,a
        movx @r0,a
        dec r0
        ; The ninth bit: the digit times 8 is under $80, so the result is under 0 (borrow)
        ; when Y / 2 is larger: then 1. Y / 2 of 0 gives no carry either, as the original's.
        mov a,r6
        anl a,#$FE
        jc .ninth
        orl a,#1
.ninth: mov r6,a
        movx @r0,a
        dec r0
        ret

; ---- $1B0 (its entry in the first bank switches here): the clock: minutes in the RAM's $01 and
; seconds in $02, in BCD. Port 1's bits 3 and 4 up (seen: $B7 and $AF both become $BF), then:
; - while the frame counter's low 6 bits are not $3B, port 1 for the 8244, R0 = $3E and A = them
;   xor $3B (seen: Catch the Ball keeps bit 6 set there);
; - at $3B, port 1 for the RAM: one second less (00 seconds are 59 and one minute less), then the
;   four digits through the update queue, a record of 2 bytes (pointer and colour) each, for the
;   8244's $42 (minutes' tens), $52, $56 and $4A (seconds' units), at Y = R4 in colour R6, then 0;
;   port 1 for the 8244, bit 7 of the flags in A, R0 = $3F, R1 = 2, R2 = $99, R5 and R6 the last
;   pointer and colour;
; - at 00:00, bit 7 of the frame counter (the clock stops) in A, R1 = 1, R2 = $99;
; - with bit 6 of the frame counter set, the clock counts up instead: one second more, 60 seconds
;   are 00 and one minute more, 60 minutes 00; R2 = 1 (seen: Catch the Ball, Chinese Logic).
; (Seen with odemu-dev notes --only 1B0 --regs, --set 3E=..., --set ram:01=..: Football, Catch
; the Ball.)
        org $1B1
        jmp clock
        org $266
clock:  orl p1,#$18
        mov r0,#FRAMES
        mov a,@r0
        anl a,#$3F
        xrl a,#$3B
        jz .tick
        anl p1,#$B7
        jmp BACK
.tick:  anl p1,#$AF
        mov r1,#2
        mov a,@r0
        jb6 .up
        mov r2,#$99
        movx a,@r1
        jz .borrow
        add a,r2
        da a
        movx @r1,a
        jmp .show
.borrow:
        dec r1
        movx a,@r1
        jz .stop
        add a,r2
        da a
        movx @r1,a
        inc r1
        mov a,#$59
        movx @r1,a
.show:  mov r0,#$7F
        mov r1,#1
        mov a,#$42
        call clock_record
        swap a
        call digit_pointer
        mov a,#$52
        call clock_record
        call digit_pointer
        inc r1
        mov a,#$56
        call clock_record
        swap a
        call digit_pointer
        mov a,#$4A
        call clock_record
        call digit_pointer
        clr a
        movx @r0,a
        orl p1,#$10
        anl p1,#$B7
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$80
        mov @r0,a
        jmp BACK
.stop:  mov a,@r0
        orl a,#$80
        mov @r0,a
        jmp BACK
        ; Up (bit 6 of the frame counter): one second more; 60 seconds are 00 and one minute more,
        ; and 60 minutes are 00 (BCD, so 99 goes to 00 by itself).
.up:    mov r2,#1
        movx a,@r1
        add a,r2
        da a
        xrl a,#$60
        jz .minute
        xrl a,#$60
        movx @r1,a
        jmp .show
.minute:
        movx @r1,a
        dec r1
        movx a,@r1
        call clock_up
        jmp .show

; One more in BCD for the RAM's byte at R1 (in A), 60 being 0; A is the new value.
clock_up:
        add a,r2
        da a
        xrl a,#$60
        jz .wrap
        xrl a,#$60
.wrap:  movx @r1,a
        ret

; A record's head, down from R0: 2 bytes, for the 8244's address in A; then A is the RAM's byte at
; R1.
clock_record:
        mov r5,a
        mov a,#2
        movx @r0,a
        dec r0
        mov a,r5
        movx @r0,a
        dec r0
        movx a,@r1
        ret

; ---- $23A (its entry in the first bank switches here): the clock's frame, in the 8244: quads 0 and
; 1 at Y = R4, quad 0 at X = R3 and quad 1 at R3 + 8 (so that their characters take turns every 8
; dots), a colon (character $0A) in quad 0's second character and spaces ($0C) in quad 0's fourth
; and quad 1's third and fourth, in colour R6. The digits are $1B0's. Gives back R0 = $60, R1 =
; $51, R5 the last pointer, A the colour. (Seen with odemu-dev taps and compare: Bowling +
; Basketball, called once before its clock.)
        org $23B
        jmp clock_frame
        org $300
clock_frame:
        mov r0,#$40
        mov a,r4
        movx @r0,a
        mov r0,#$50
        movx @r0,a
        mov r0,#$41
        mov a,r3
        movx @r0,a
        mov r1,#$51
        add a,#8
        movx @r1,a
        mov r0,#$46
        mov a,#$0A * 8
        call char_up
        mov r0,#$4E
        call space_up
        mov r0,#$5A
        call space_up
        mov r0,#$5E
        call space_up
        mov a,r6
        jmp BACK

space_up:
        mov a,#$0C * 8
; A character's pointer and colour up from R0 (the character times 8 in A, at Y = R4, the ninth
; bit in the colour's bit 0); R5 and R6 get them, and R0 ends after them.
char_up:
        mov r5,a
        mov a,r4
        clr c
        rrc a
        cpl a
        inc a
        add a,r5
        mov r5,a
        movx @r0,a
        inc r0
        mov a,r6
        anl a,#$FE
        jc .ninth
        orl a,#1
.ninth: mov r6,a
        movx @r0,a
        inc r0
        ret

; The way to $0B0 in the first bank (common.s): call KEYS_FAR.
        org KEYS_FAR
        movd p4,a
        org KEYS_FAR + 4
        ret

; ---- $13D (its entry in the first bank switches here): waits for a new key. Port 1 for the 8244,
; then each frame (the status register's V-blank bit, read with bank 0's R0, and the collision
; register read after it, as interrupts may be off) $0B0, until it gives a key that was not held
; before (neither FF nor bits 7 and 6). A, bank 0's R1 and R7 are its code. (Seen with odemu-dev
; notes --only 13D --returns --keys, and taps: Computer Programmer, with interrupts off.)
        org $13E
        jmp new_key
        org $380
new_key:
        orl p1,#$10
        anl p1,#$B7
.frame: sel rb0
        mov r0,#VDC_STATUS
.wait:  movx a,@r0
        jb3 .vblank
        jmp .wait
.vblank:
        mov r0,#VDC_COLLIDE
        movx a,@r0
        call KEYS_FAR
        jb7 .frame
        jmp BACK

; ---- $08B (its entry in the first bank switches here; $089 sets R0 = $7F first): the update queue
; written now, from R0 down: display off, port 1 to copy mode ($FF, then $E7), each record (count,
; the 8244's address, the data, last first) until a count of 0, at which R0 stays; then as $098.
; $098: port 1 for the 8244 ($FF, then $B7) and the display on, with R1 = $A0. (Seen with
; odemu-dev taps: Billard Electrique, Baseball, Demon Attack.)
        org $08C
        jmp flush_now
        org $099
        jmp show
        org $3C0
flush_now:
        mov r1,#VDC_CONTROL
        movx a,@r1
        anl a,#$D7
        movx @r1,a
        orl p1,#$58
        anl p1,#$E7
.record:
        movx a,@r0
        jz show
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
show:   orl p1,#$58
        anl p1,#$B7
        mov r1,#VDC_CONTROL
        movx a,@r1
        orl a,#$28
        movx @r1,a
        jmp BACK

; The way to $14B in the first bank (common.s): call CHARPTR_FAR.
        org CHARPTR_FAR
        movd p4,a
        org CHARPTR_FAR + 4
        ret

; ---- $197 (its entry in the first bank switches here): a character into a queue, down from R0:
; Y (R4), X (R3), its pointer (R5's character) and colour (R6); X + 8, and A the colour. (Seen
; with odemu-dev taps and notes --vary R3/R4 --regs: Chat et Souris.)
; ---- $22E: A and R6 down from R0; A ends as R6. (Clay Pigeon.)
; ---- $263: R5 and R6 up from R0, into what port 1 chooses; A ends as R6. $261 is $14B first.
; (Clay Pigeon.)
        org $198
        jmp queue_char
        org $22F
        jmp push_two
        org $264
        jmp put_pointer
        org $0A0
queue_char:
        mov a,r4
        movx @r0,a
        dec r0
        mov a,r3
        movx @r0,a
        dec r0
        add a,#8
        mov r3,a
        ; The pointer: the character shifted left 3 times through the carry (its bit 5 the
        ; ninth, into the colour's bit 0; a character from $40 on leaves its bits 7 and 6 in the
        ; pointer's bits 1 and 0, as the original's do), less Y / 2 by adding its complement, the carry left as that gives it (seen: the
        ; flags follow Y, and Y / 2 of 0 leaves no carry and turns the ninth bit over).
        mov a,r5
        clr c
        rlc a
        rlc a
        rlc a
        mov r5,a
        clr a
        rlc a
        xch a,r6
        anl a,#$FE
        orl a,r6
        mov r6,a
        mov a,r4
        clr c
        rrc a
        cpl a
        inc a
        add a,r5
        mov r5,a
        movx @r0,a
        dec r0
        jc .no_borrow
        mov a,r6
        xrl a,#1
        mov r6,a
.no_borrow:
        mov a,r6
        movx @r0,a
        dec r0
        jmp BACK
push_two:
        movx @r0,a
        dec r0
        mov a,r6
        movx @r0,a
        dec r0
        jmp BACK
put_pointer:
        mov a,r5
        movx @r0,a
        inc r0
        mov a,r6
        movx @r0,a
        inc r0
        jmp BACK
