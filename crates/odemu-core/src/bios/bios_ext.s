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

; ---- $17C (its entry in the first bank switches here): A as two digits, its high 4 bits and its
; low 4 bits (characters 0 to 15), at R3 (X) and R3 + 8, R4 (Y), in colour R6, for the 8244's
; objects from R1, through the update queue: a record at the RAM's $7F of 8 bytes (Y, X, pointer
; and colour of each), then 0. Port 1 for the RAM while it writes, then for the 8244 again, and
; bit 7 of the flags (as $0EC and $134). Gives back A and $3F as the flags, R0 = $3F, R2 = A, R3 +
; 16, R5 and R6 the second character's pointer and colour. (Seen with odemu-dev notes --only 17C
; --vary A --regs and taps: Armored Encounter, Dynasty.)
        org $03B
        jmp tick_irq_ext
        org $03D
        movd p4,a

        org $040
        movd p4,a

        org $140
        jmp select_go_ext

        org $182
        jmp digits_at_r0
        org $186
        jmp select_text_ext
        org $188
        movd p4,a


        org $042
select_text_ext:
        mov r0,#$10
        mov r3,#$28
        mov r4,#$70
        mov r6,#$04
        mov r1,#0
.loop:  mov a,r1
        add a,#low(prompt_ext)
        movp a,@a
        mov r5,a
        ; Put single character at R0 (Y=R4, X=R3, char=R5, col=R6), X += 8, R0 += 4.
        mov a,r4
        movx @r0,a
        inc r0
        mov a,r3
        movx @r0,a
        inc r0
        add a,#8
        mov r3,a
        call char_ptr_quick
        mov a,r5
        movx @r0,a
        inc r0
        mov a,r6
        movx @r0,a
        inc r0
        inc r6
        inc r6
        inc r1
        mov a,r1
        xrl a,#11
        jnz .loop
        ; Match the original's $2C8 -> $176 timing (3197 on Catch the Ball, 3186 on Chess; R2 ends 0).
        mov r2,#37
.pad:   djnz r2,.pad
        jmp $188

        org $080
prompt_ext:
        db $19, $12, $0E, $12, $23, $14, $0C, $1C, $20, $26, $12

        org $090
tick_irq_ext:
        mov r1,#FLAGS
        mov a,@r1
        jb6 .play
        jmp BACK_IRQ
.play:  djnz r3,.done
        cpl a
        jmp $03D
.done:  jmp BACK_IRQ

        org $109
select_go_ext:
        ; Game select's beep (tune $56), display off, clear chars ($10-$3F to $F8), display on,
        ; then return via $040 -> bios.s $041 (mov a,r1; jmp CART_START).
        mov r0,#FLAGS
        mov @r0,#$40
        sel rb0
        mov r3,#1
        mov r4,#$56
        sel rb1
        ; Delay matching the original's handoff cycle to $408 (590768 on Catch the Ball).
        mov r0,#7
.wait:  djnz r0,.wait
        ; Display off.
        sel rb0
        nop
        mov r0,#VDC_CONTROL
        movx a,@r0
        anl a,#$D7
        movx @r0,a
        nop
        sel rb1
        ; Clear chars $10..$3F to $F8.
        mov r0,#$10
        mov a,#$F8
        mov r2,#48
.clear: movx @r0,a
        inc r0
        djnz r2,.clear
        ; Display on.
        sel rb0
        en i
        mov r0,#VDC_CONTROL
        movx a,@r0
        orl a,#$28
        movx @r0,a
        nop
        sel rb1
        jmp $040

        org $17D
        jmp digits
        org $1C0
digits: mov r2,a
        orl p1,#$18
        anl p1,#$AF
        mov r0,#$7F
digits_at_r0:
        mov a,#8
        movx @r0,a
        dec r0
        mov a,r1
        movx @r0,a
        dec r0
        mov a,r2
        swap a
        call digit
        mov a,r2
        call digit
        nop
        nop
        clr a
        movx @r0,a
        ; Bit 7 of the flags, then port 1 for the 8244, in the original's order (seen with
        ; odemu-dev taps: Out of This World).
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$80
        mov @r0,a
        orl p1,#$18
        anl p1,#$B7
        jmp BACK

; One character of the record, down from R0: Y, X (then R3 + 8), its pointer and colour, for the
; digit in A's low 4 bits: the 8244's pointer is the character times 8 less Y / 2, in 9 bits, the
; ninth in the colour's bit 0. R5 and R6 get the pointer's low 8 bits and the colour; the flags are
; those of its subtraction, as the original leaves them.
digit:  anl a,#$0F
        mov r5,a
        mov a,r4
        movx @r0,a
        dec r0
        mov a,r3
        movx @r0,a
        dec r0
        add a,#8
        mov r3,a
        jmp pointer

        org $214
; The 8244's pointer and colour of a digit (A's low 4 bits; in R5 when it comes from digit) at
; Y = R4, down from R0, through char_ptr as the original's take its $14B. R5 and R6 get them.
digit_pointer:
        anl a,#$0F
        mov r5,a
pointer:
        call char_ptr
        mov a,r5
        movx @r0,a
        dec r0
        mov a,r6
        movx @r0,a
        dec r0
        ret

        org $33C
; $14B of the first bank, here, in the same time (24 cycles from its entry, 33 when something is
; borrowed): R5 the character, R4 Y, R6 the colour; R5 and A the pointer, R6's bit 0 its ninth bit.
char_ptr:
        nop
        nop
; The same without the first 2 cycles, for $23A, which is that much quicker in the original.
char_ptr_quick:
        mov a,r5
        clr c
        rlc a
        rlc a
        rlc a
        mov r5,a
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
        nop
        nop
        nop
        nop
        nop
.done:  ret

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
; ---- $1FC (its entry in the first bank switches here): the clock's four digits through the update
; queue as $1B0 writes them, without a tick, with port 1 as it is; then port 1 for the 8244 and bit
; 7 of the flags in A (seen with odemu-dev taps: Catch the Ball).
        org $1FD
        jmp clock_show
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
        jb6 clock_count_up
        mov r2,#$99
        movx a,@r1
        jz .borrow
        add a,r2
        da a
        movx @r1,a
        jmp clock_show
.borrow:
        dec r1
        movx a,@r1
        jz clock_stop
        add a,r2
        da a
        movx @r1,a
        inc r1
        mov a,#$59
        movx @r1,a
clock_show:
        mov r0,#$7F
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
        ; Bit 7 of the flags, then port 1 for the 8244, in the original's order (seen with
        ; odemu-dev taps: Out of This World).
        mov r0,#FLAGS
        mov a,@r0
        orl a,#$80
        mov @r0,a
        orl p1,#$18
        anl p1,#$B7
        jmp BACK
clock_stop:
        ; As long as the original's (54 cycles from $1B0).
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        nop
        mov a,@r0
        orl a,#$80
        mov @r0,a
        jmp BACK
        ; Up (bit 6 of the frame counter): one second more; 60 seconds are 00 and one minute more,
        ; and 60 minutes are 00 (BCD, so 99 goes to 00 by itself).
clock_count_up:
        mov r2,#1
        movx a,@r1
        add a,r2
        da a
        xrl a,#$60
        jz .minute
        xrl a,#$60
        movx @r1,a
        jmp clock_show
.minute:
        movx @r1,a
        dec r1
        movx a,@r1
        add a,r2
        da a
        xrl a,#$60
        jz .wrap
        xrl a,#$60
.wrap:  movx @r1,a
        jmp clock_show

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
        mov a,#$0A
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
        mov a,#$0C
; A character's pointer and colour up from R0 (the character in A, at Y = R4), through char_ptr;
; R5 and R6 get them, and R0 ends after them.
char_up:
        mov r5,a
        call char_ptr_quick
        mov a,r5
        movx @r0,a
        inc r0
        mov a,r6
        movx @r0,a
        inc r0
        ret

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
        org $22C
        jmp char_push_two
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
char_push_two:
        mov r5,a
        call char_ptr_quick
        mov a,r5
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

; ---- $0FE, $102 and $106 (their entries in the first bank switch here; bios.s says what they do).
; Each takes the original's whole time: ours waits where its bank switches and jumps take less
; than the original's own code there.
        org $0FF
        jmp ram_all
        org $103
        jmp ram_low
        org $107
        jmp vdc_all
        org $33C + 40
ram_all:
        orl p1,#$18
        anl p1,#$AF
        mov r0,#$FF
.byte:  movx @r0,a
        djnz r0,.byte
        movx @r0,a
        mov r1,#2
.wait:  djnz r1,.wait
        nop
        nop
        nop
        jmp vdc
ram_low:
        mov r0,#$7F
.byte:  movx @r0,a
        djnz r0,.byte
        movx @r0,a
        nop
        nop
        nop
        jmp vdc
vdc_all:
        mov r1,#1
.wait:  djnz r1,.wait
        nop
        jmp vdc
vdc:    orl p1,#$18
        anl p1,#$B7
        sel rb0
        mov r0,#VDC_CONTROL
        movx a,@r0
        anl a,#$D7
        movx @r0,a
        sel rb1
        en i
        clr a
        mov r0,#$FF
        mov r1,#$80
.high:  movx @r0,a
        dec r0
        djnz r1,.high
        mov a,#$F8
.low:   movx @r0,a
        djnz r0,.low
        movx @r0,a
        sel rb0
        mov r0,#VDC_CONTROL
        movx a,@r0
        orl a,#$28
        movx @r0,a
        sel rb1
        jmp BACK
