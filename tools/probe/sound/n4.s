; n4: 00 00 03, $AA = $DF: noise from bits 0 and 1.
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
        mov a,#$03
        movx @r0,a
        inc r0
        mov a,#$DF
        movx @r0,a
loop:   jmp loop
