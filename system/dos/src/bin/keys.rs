//! Says which keys the BIOS gave until Escape: the key's number and its character, both in hexadecimal. With anything after its name
//! it asks for a window first. For the tests.
#![no_std]
#![no_main]
core::arch::global_asm!(r#"
.section .com,"awx"
.code16
.globl _start
_start:
    cmp byte ptr [0x80], 0
    je 1f
    mov ax, 0x13
    int 0x10
1:  mov di, offset heard
2:  xor ax, ax
    int 0x16
    cmp al, 27
    je 3f
    mov word ptr [di], ax
    add di, 2
    jmp 2b
3:  mov word ptr [last], di
    cmp byte ptr [0x80], 0
    je 4f
    mov ax, 3
    int 0x10
4:  mov si, offset heard
5:  cmp si, word ptr [last]
    je 8f
    mov bx, word ptr [si]
    add si, 2
    mov cx, 4
6:  rol bx, 1
    rol bx, 1
    rol bx, 1
    rol bx, 1
    mov dl, bl
    and dl, 15
    add dl, 48
    cmp dl, 58
    jb 7f
    add dl, 7
7:  mov ah, 2
    int 0x21
    loop 6b
    mov dl, 32
    int 0x21
    jmp 5b
8:  mov ax, 0x4C00
    int 0x21
last: .word 0
heard:
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
