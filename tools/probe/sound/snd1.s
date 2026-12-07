; snd1: the register $A7:$A8:$A9 = F0 CC AA, $AA = $CF (on, bit 6, slow, volume 15): the order of the bits, the slow rate.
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
        mov a,#$CF
        movx @r0,a
loop:   jmp loop
