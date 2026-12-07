; snd8c: F0 CC AA, $AA = $8F, $A0 = $04, $A9 written again when the flag is seen; reads $A1 in a loop and writes its bit 2 to $00 when it changes: the service flag.
        org $400
        jmp start
        org $402
        retr
        nop
        retr
        org $410
start:  dis i
        dis tcnti
        mov a,#$B4
        outl p1,a
        mov r0,#$A7
        mov a,#$F0
        movx @r0,a
        inc r0
        mov a,#$CC
        movx @r0,a
        inc r0
        mov a,#$AA
        movx @r0,a
        inc r0
        mov a,#$8F
        movx @r0,a
        mov r0,#$A0
        mov a,#$04
        movx @r0,a
        mov r0,#$A1
        mov r1,#$00
        mov r2,#$00
loop:   movx a,@r0
        anl a,#$04
        xrl a,r2
        jz loop
        xrl a,r2
        mov r2,a
        movx @r1,a
        call refill
        jmp loop
refill: jz .r
        mov r0,#$A9
        mov a,#$AA
        movx @r0,a
        mov r0,#$A1
.r:     ret
