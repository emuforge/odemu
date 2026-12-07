; The names that both banks of odemu's BIOS use: build.rs puts this before bios.s (the first
; bank, the 8048's ROM) and before bios_ext.s (the second bank).

; The cartridge's addresses (Dan Boris, 6.1; seen at the boundary).
CART_RESET      equ $400
CART_IRQ        equ $402
CART_TIMER      equ $404
CART_VBLANK     equ $406
CART_START      equ $408
CART_NOTE       equ $40A

; The 8244's registers.
VDC_CONTROL     equ $A0
VDC_STATUS      equ $A1
VDC_COLLIDE     equ $A2
VDC_COLOUR      equ $A3
VDC_SOUND       equ $A7
VDC_SOUND_CTRL  equ $AA

; The CPU's RAM that the BIOS keeps.
COLLIDED        equ $3D     ; the collision register, read in each V-blank
FRAMES          equ $3E     ; counted up once a frame
FLAGS           equ $3F     ; bit 6: a tune plays; bit 7: set by $134

; The second bank: MOVD P5,A inside the BIOS switches to it, and MOVD P4,A back to the first,
; and the next instruction comes from the bank switched to, at the next address. A routine of the
; second bank goes back through one of these: at each, the second bank has MOVD P4,A and the first
; bank, one byte on, what comes next.
BACK            equ $00F    ; then RET
BACK_IRQ        equ $013    ; then the end of an interrupt ($014)

; Calls from the second bank into the first: at each, the second bank has MOVD P4,A, the first
; bank one byte on a CALL of the routine and then MOVD P5,A, and the second bank RET after it.
KEYS_FAR        equ $02B    ; $0B0, the keyboard
CHARPTR_FAR     equ $1B0    ; $14B, a character's pointer
