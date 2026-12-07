; n6: 00 00 01, $AA = $DF; after 30 frames $A8 = 00 and $A9 = 01 again, $AA not written: does the noise start again from the register?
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
        movx @r0,a
        inc r0
        mov a,#$01
        movx @r0,a
        inc r0
        mov a,#$DF
        movx @r0,a
        mov r3,#30
.f:     call frame
        djnz r3,.f
        mov r0,#$A8
        clr a
        movx @r0,a
        inc r0
        mov a,#$01
        movx @r0,a
.e:     jmp .e
frame:  mov r0,#$A1
.w:     movx a,@r0
        anl a,#$08
        jz .w
        ret
