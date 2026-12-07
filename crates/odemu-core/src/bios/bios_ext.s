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
        mov a,r4
        clr c
        rrc a
        cpl a
        inc a
        add a,r5
        mov r5,a
        movx @r0,a
        dec r0
        ; The ninth bit: the character times 8 is under $80, so the result is under 0 (borrow)
        ; when Y / 2 is larger: then 1.
        mov a,r6
        anl a,#$FE
        jc .ninth
        orl a,#1
.ninth: mov r6,a
        movx @r0,a
        dec r0
        ret
