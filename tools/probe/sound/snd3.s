; snd3: F0 CC AA, $AA = $8F: bit 6 clear (MAME repeats the register all the same).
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
loop:   jmp loop
