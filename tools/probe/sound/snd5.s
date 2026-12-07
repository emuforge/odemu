; snd5: FF FF FF, $AA = $D8: noise; its bits give the generator (x^16 + x^5 + 1).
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
        mov a,#$FF
        movx @r0,a
        inc r0
        mov a,#$FF
        movx @r0,a
        inc r0
        mov a,#$FF
        movx @r0,a
        inc r0
        mov a,#$D8
        movx @r0,a
loop:   jmp loop
