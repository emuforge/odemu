; snd9: FF FF FF, slow, volume 0 to 15 for 16 frames each: the volume steps.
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
        mov r2,#$C0
.v:     mov r0,#$AA
        mov a,r2
        movx @r0,a
        mov r3,#16
.f:     call frame
        djnz r3,.f
        inc r2
        mov a,r2
        xrl a,#$D0
        jnz .v
.e:     jmp .e
frame:  mov r0,#$A1
.w:     movx a,@r0
        anl a,#$08
        jz .w
        ret
