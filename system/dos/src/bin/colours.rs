//! A DOS program that draws: moving colours in the classic 320 by 200 picture mode.
//! Any key closes it.
#![no_std]
#![no_main]
core::arch::global_asm!(r#"
.section .com,"awx"
.code16
# the assembler would make 32-bit calls, which the first PCs don't have
.macro near_call to
    .byte 0xE8
    .short \to - . - 2
.endm
.globl _start
_start:
    mov ax, 0x13
    int 0x10
    mov ax, 0xA000
    mov es, ax
    # our own colours: a smooth loop through blue, violet and gold
    mov dx, 0x3C8
    xor al, al
    out dx, al
    inc dx
    xor cx, cx
1:  mov al, cl
    near_call wave
    out dx, al
    mov al, cl
    add al, 160
    near_call wave
    shr al, 1
    out dx, al
    mov al, cl
    add al, 90
    near_call wave
    out dx, al
    inc cl
    jnz 1b
frame:
    xor di, di
    xor dx, dx
row:
    xor cx, cx
dot:
    # rings around the middle, bent by the frame number
    mov ax, cx
    sub ax, 160
    imul ax, ax
    mov bx, ax
    mov ax, dx
    sub ax, 100
    imul ax, ax
    add ax, bx
    shr ax, 6
    add al, cl
    add al, [step]
    stosb
    inc cx
    cmp cx, 320
    jb dot
    inc dx
    cmp dx, 200
    jb row
    add byte ptr [step], 3
    # wait for the next clock tick, then look for a key
    xor ax, ax
    int 0x1A
    mov [tick], dx
2:  xor ax, ax
    int 0x1A
    cmp dx, [tick]
    je 2b
    mov ah, 1
    int 0x16
    jz frame
    xor ax, ax
    int 0x16
    mov ax, 3
    int 0x10
    mov ax, 0x4C00
    int 0x21
wave:                       # 0..255 to a triangle 0..63
    test al, al
    jns 3f
    not al
3:  shr al, 1
    .byte 0xC3              # return
step: .byte 0
tick: .word 0
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
