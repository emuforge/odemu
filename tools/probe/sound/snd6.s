; snd6: 00 00 00, $AA = $F8: fast noise with an empty register (silent).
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
        mov a,#$00
        movx @r0,a
        inc r0
        mov a,#$00
        movx @r0,a
        inc r0
        mov a,#$00
        movx @r0,a
        inc r0
        mov a,#$F8
        movx @r0,a
loop:   jmp loop
