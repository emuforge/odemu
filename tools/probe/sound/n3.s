; n3: 00 01 00, $AA = $DF: noise from bit 8.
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
        mov a,#$01
        movx @r0,a
        inc r0
        mov a,#$00
        movx @r0,a
        inc r0
        mov a,#$DF
        movx @r0,a
loop:   jmp loop
