; n5: A5 00 01; $DF for 60 frames, then $CF: what the register holds after noise.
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
        mov a,#$A5
        movx @r0,a
        inc r0
        mov a,#$00
        movx @r0,a
        inc r0
        mov a,#$01
        movx @r0,a
        inc r0
        mov a,#$DF
        movx @r0,a
        mov r3,#60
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
