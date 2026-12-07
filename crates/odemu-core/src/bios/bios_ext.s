; odemu's BIOS, its second bank: routines that do not fit in the 8048's 1 KB. A game cannot see
; it: an entry in the first bank switches here with MOVD P5,A, and the routine goes on at the next
; address in this bank, and comes back through BACK or BACK_IRQ (common.s).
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
        org $200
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
; seconds in $02, in BCD. Port 1's bit 4 up, then:
; - while the frame counter is not $3B, port 1 for the 8244, R0 = $3E and A = the counter xor $3B;
; - at $3B, port 1 for the RAM: one second less (00 seconds are 59 and one minute less), then the
;   four digits through the update queue, a record of 2 bytes (pointer and colour) each, for the
;   8244's $42 (minutes' tens), $52, $56 and $4A (seconds' units), at Y = R4 in colour R6, then 0;
;   port 1 for the 8244, bit 7 of the flags in A, R0 = $3F, R1 = 2, R2 = $99, R5 and R6 the last
;   pointer and colour;
; - at 00:00, bit 7 of the frame counter (the clock stops) in A, R1 = 1, R2 = $99.
; (Seen with odemu-dev notes --only 1B0 --regs, --set 3E=..., --set ram:01=..: Football, Catch
; the Ball.)
        org $1B1
        jmp clock
        org $280
clock:  orl p1,#$10
        mov r0,#FRAMES
        mov a,@r0
        xrl a,#$3B
        jz .tick
        anl p1,#$B7
        jmp BACK
.tick:  anl p1,#$AF
        mov r2,#$99
        mov r1,#2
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
