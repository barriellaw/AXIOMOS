//! A real 16-bit DOS program, written in the processor's own language.
#![no_std]
#![no_main]
core::arch::global_asm!(r#"
.section .com,"awx"
.code16
.globl _start
_start:
    mov dx, offset hello
    mov ah, 9
    int 0x21
    mov dx, offset ask
    mov ah, 9
    int 0x21
    mov dx, offset buffer
    mov ah, 10
    int 0x21
    mov dx, offset nice
    mov ah, 9
    int 0x21
    # print what was typed
    mov bl, [buffer + 1]
    xor bh, bh
    mov byte ptr [bx + buffer + 2], '$'
    mov dx, offset buffer + 2
    mov ah, 9
    int 0x21
    mov dx, offset sums
    mov ah, 9
    int 0x21
    # 1 + 2 + ... + 100
    xor ax, ax
    mov cx, 100
1:  add ax, cx
    loop 1b
    # print AX in decimal
    mov bx, 10
    xor cx, cx
2:  xor dx, dx
    div bx
    push dx
    inc cx
    test ax, ax
    jnz 2b
3:  pop dx
    add dl, '0'
    mov ah, 2
    int 0x21
    loop 3b
    mov dx, offset bye
    mov ah, 9
    int 0x21
    mov ax, 0x4C03
    int 0x21
hello:  .ascii "Hello from a DOS program!\r\n$"
ask:    .ascii "What is your name? $"
nice:   .ascii "\r\nNice to meet you, $"
sums:   .ascii ".\r\nAdding up 1 to 100 gives $"
bye:    .ascii ".\r\n$"
buffer: .byte 40, 0
        .fill 42, 1, 0
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
