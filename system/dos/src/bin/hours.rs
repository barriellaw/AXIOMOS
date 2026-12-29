//! Says what time it is as DOS and as the PC's own clock have it, waits until the hour changes, and says it again. For the tests.
#![no_std]
#![no_main]
core::arch::global_asm!(r#"
.section .com,"awx"
.code16
# the assembler would make 32-bit calls and returns, which the first PCs don't have
.macro near_call to
    .byte 0xE8
    .short \to - . - 2
.endm
.globl _start
_start:
    near_call told
    mov bl, ch
2:  mov ah, 0x2C
    int 0x21
    cmp ch, bl
    je 2b
    near_call told
    mov ax, 0x4C00
    int 0x21

# Hour and minute as DOS says them, and the upper half of the count at 40:6C: an hour has nearly 65536 ticks, so that is the hour, or the one before while it has just begun
told:
    mov ah, 0x2C
    int 0x21
    push cx
    mov al, ch
    mov di, offset text + 4
    near_call two
    pop cx
    push cx
    mov al, cl
    mov di, offset text + 7
    near_call two
    push es
    mov ax, 0x40
    mov es, ax
    mov al, byte ptr es:[0x6E]
    pop es
    mov di, offset text + 10
    near_call two
    mov dx, offset text
    mov ah, 9
    int 0x21
    pop cx
    .byte 0xC3
two:
    aam
    add ax, 0x3030
    xchg al, ah
    mov word ptr [di], ax
    .byte 0xC3
text: .ascii "dos 00:00 00\r\n$"
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
