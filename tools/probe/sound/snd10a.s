; snd10a: FF FF FF; $CF for 60 frames, then $DF: noise after a tone starts from the register.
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
        movx @r0,a
        inc r0
        movx @r0,a
        inc r0
        mov a,#$CF
        movx @r0,a
        mov r3,#60
.f:     call frame
        djnz r3,.f
        mov r0,#$AA
        mov a,#$DF
        movx @r0,a
.e:     jmp .e
frame:  mov r0,#$A1
.w:     movx a,@r0
        anl a,#$08
        jz .w
        ret
