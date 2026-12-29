//! Uses the PC's speaker in the ways DOS programs do. For the tests: `tones WHAT`, a letter.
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
.macro case letter, to
    cmp al, \letter
    jne 77f
    jmp \to
77:
.endm
.globl _start
_start:
    mov al, byte ptr ds:[0x82]
    case 's', scale
    case 'c', by_clock
    case 'z', zero
    case 'm', many
    case 'q', quick
    jmp ports

# eight notes, each waited for with the BIOS, which sleeps meanwhile
scale:
    mov si, offset notes
    near_call on
30: lodsw
    or ax, ax
    jz 2f
    near_call tone
    near_call tenth
    jmp 30b
2:  near_call off
    jmp done
notes: .word 2280, 2032, 1810, 1708, 1522, 1356, 1208, 1140, 0

# 600 Hz for nine ticks of the clock at 40:6C, then as long without, then once more
by_clock:
    mov ax, 1989
    near_call tone
    mov bp, 2
    near_call tick
3:  near_call on
    mov cx, 9
4:  near_call tick
    loop 4b
    near_call off
    mov cx, 9
5:  near_call tick
    loop 5b
    dec bp
    jnz 3b
    jmp done

# 0 counts as 65536: 18 Hz. The speaker is left on at the end
zero:
    xor ax, ax
    near_call tone
    near_call on
    mov cx, 5
6:  push cx
    near_call tenth
    pop cx
    loop 6b
    jmp done

# more notes than anyone keeps, and then a plain one
many:
    near_call on
    mov cx, 16
7:  push cx
    xor cx, cx
8:  mov al, cl
    out 0x42, al
    loop 8b
    pop cx
    loop 7b
    mov ax, 1193
    near_call tone
    near_call tenth
    near_call tenth
    near_call off
    jmp done

# 20 ms and then the end, at once
quick:
    mov ax, 1193
    near_call tone
    near_call on
    xor cx, cx
    mov dx, 20000
    mov ah, 0x86
    int 0x15
    near_call off
    jmp done

# what was written to port 61 comes back, bit 4 turns over, and bit 5 follows the timer
ports:
    mov ax, 11932
    near_call tone
    near_call on
    in al, 0x61
    and al, 3
    cmp al, 3
    jne wrong
    near_call off
    in al, 0x61
    test al, 3
    jnz wrong
    in al, 0x61
    mov ah, al
    in al, 0x61
    xor al, ah
    test al, 0x10
    jz wrong
    # with only bit 0 the timer runs and nothing is heard
    in al, 0x61
    or al, 1
    and al, 0xFD
    out 0x61, al
    mov cx, 20
9:  in al, 0x61
    test al, 0x20
    jz 9b
32: in al, 0x61
    test al, 0x20
    jnz 32b
    loop 9b
    mov dx, offset good
    jmp say
wrong:
    mov dx, offset bad
say:
    mov ah, 9
    int 0x21
done:
    mov ax, 0x4C00
    int 0x21

# ax: the divisor. al, bx, cx and dx may change in all of these
tone:
    push ax
    mov al, 0xB6
    out 0x43, al
    pop ax
    out 0x42, al
    mov al, ah
    out 0x42, al
    .byte 0xC3
on:
    in al, 0x61
    or al, 3
    out 0x61, al
    .byte 0xC3
off:
    in al, 0x61
    and al, 0xFC
    out 0x61, al
    .byte 0xC3
tenth:
    mov cx, 1
    mov dx, 34464
    mov ah, 0x86
    int 0x15
    .byte 0xC3
# waits until the clock moves
tick:
    push ds
    mov ax, 0x40
    mov ds, ax
    mov bx, word ptr ds:[0x6C]
33: cmp bx, word ptr ds:[0x6C]
    je 33b
    pop ds
    .byte 0xC3
good: .ascii "the ports answer\r\n$"
bad: .ascii "the ports don't answer\r\n$"
"#);
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }
