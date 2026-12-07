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
