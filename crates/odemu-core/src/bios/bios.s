; odemu's own BIOS: the program in the 8048's 1 KB of ROM, which every cartridge relies on.
;
; It is written from what games are seen to do, and from watching a dump of a developer's own
; console where it meets the game (docs/hw/bios.md, and the harness's guides/firmware.md). It is
; never written from the original's code: nobody here has disassembled it or read a listing.
;
; Built by build.rs with forge-mcs48's assembler.

; What the CPU's interrupts do, and where the cartridge takes over (Dan Boris, 6.1).
CART_RESET      equ $400
CART_IRQ        equ $402
CART_TIMER      equ $404

        org 0
        jmp reset
        org 3
        jmp CART_IRQ
        org 7
        jmp CART_TIMER

reset:  dis i
        dis tcnti
        ; The 8244 on, the RAM off, the keyboard off.
        mov a,#$B4
        outl p1,a
        jmp CART_RESET
