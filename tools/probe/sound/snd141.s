; snd141: F0 CC AA; $4F (off) for 31 frames, then $CF: the register goes round while off.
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
        mov a,#$4F
        movx @r0,a
        mov r3,#31
.f:     call frame
        djnz r3,.f
        mov r0,#$AA
        mov a,#$CF
        movx @r0,a
.e:     jmp .e
frame:  mov r0,#$A1
.w:     movx a,@r0
        anl a,#$08
        jz .w
        ret
