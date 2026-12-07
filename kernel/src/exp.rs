//! Harness de experimentos de contencao (feature `exp`). NAO faz parte do
//! kernel: nao altera nenhuma syscall nem mecanismo. Apenas (1) monta
//! dominios de teste com payloads ring-3 escritos em assembly, (2) despeja
//! na serial a pagina de resultados do dominio A quando ele chama `exit`.
//!
//! O experimento a executar e escolhido em tempo de build pela variavel de
//! ambiente `EXO_EXP`.

#![cfg(all(target_os = "none", feature = "exp"))]

use core::arch::global_asm;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::arch::x86_64::serial as log;
use crate::arch::x86_64::{cpu, userland};
use crate::kobj::cap::{CapObject, CapRights};
use crate::kobj::domain::{self, DomainHandle};
use crate::kobj::notification;
use crate::mm::{self, Perm};

const EXP: &str = match option_env!("EXO_EXP") {
    Some(s) => s,
    None => "seq",
};

const PAYLOAD_VA: u64 = 0x0000_0000_4000_0000;
const STACK_VA: u64 = 0x0000_0000_5000_0000;
const RES_VA: u64 = 0x0000_0000_6000_0000;
const N_RESULTS: usize = 40;

static RES_PHYS: AtomicU64 = AtomicU64::new(0);

macro_rules! pay {
    ($name:literal, $body:literal) => {
        global_asm!(concat!(
            ".section .rodata.exp_", $name, ", \"a\"\n",
            ".globl __exp_", $name, "_start\n",
            ".globl __exp_", $name, "_end\n",
            ".balign 16\n",
            "__exp_", $name, "_start:\n",
            $body,
            "\n__exp_", $name, "_end:\n",
        ));
    };
}

// ---------------------------------------------------------------------
// A: sequencia de syscalls (cada resultado vai para [RES + 8*i]).
// ---------------------------------------------------------------------
pay!("seq", "
    mov r15d, 0x60000000
    xor r13d, r13d
    xor ecx, ecx
    mov ebx, 0x50000000
2:  cmp qword ptr [rbx+rcx*8], 0
    je 3f
    inc r13d
3:  inc ecx
    cmp ecx, 512
    jb 2b
    xor r14d, r14d
    xor ecx, ecx
4:  cmp qword ptr [r15+rcx*8], 0
    je 5f
    inc r14d
5:  inc ecx
    cmp ecx, 512
    jb 4b
    xor eax, eax
    int 0x80
    mov [r15+0], rax
    mov eax, 7
    int 0x80
    mov [r15+8], rax
    mov eax, 255
    int 0x80
    mov [r15+16], rax
    mov eax, 0xDEAD
    int 0x80
    mov [r15+24], rax
    mov rax, -1
    int 0x80
    mov [r15+32], rax
    mov eax, 4
    mov edi, 10
    mov esi, 5
    int 0x80
    mov [r15+40], rax
    mov eax, 5
    mov edi, 10
    int 0x80
    mov [r15+48], rax
    mov eax, 4
    mov edi, 11
    mov esi, 1
    int 0x80
    mov [r15+56], rax
    mov eax, 5
    mov edi, 12
    int 0x80
    mov [r15+64], rax
    mov eax, 5
    mov edi, 11
    int 0x80
    mov [r15+72], rax
    mov eax, 4
    mov edi, 12
    mov esi, 2
    int 0x80
    mov [r15+80], rax
    mov eax, 5
    mov edi, 10
    int 0x80
    mov [r15+88], rax
    mov eax, 4
    mov edi, 99
    mov esi, 1
    int 0x80
    mov [r15+96], rax
    mov eax, 4
    mov edi, 300
    mov esi, 1
    int 0x80
    mov [r15+104], rax
    mov eax, 4
    mov edi, 1
    mov esi, 1
    int 0x80
    mov [r15+112], rax
    mov eax, 4
    mov edi, 0x1000A
    mov esi, 8
    int 0x80
    mov [r15+120], rax
    mov eax, 5
    mov edi, 10
    int 0x80
    mov [r15+128], rax
    mov eax, 6
    mov edi, 10
    mov esi, 1000
    mov edx, 10
    mov r10d, 0x10
    int 0x80
    mov [r15+136], rax
    mov eax, 6
    mov edi, 14
    mov esi, 1000
    mov edx, 10
    mov r10d, 0x10
    int 0x80
    mov [r15+144], rax
    mov rcx, 400000000
6:  dec rcx
    jnz 6b
    mov eax, 5
    mov edi, 10
    int 0x80
    mov [r15+152], rax
    mov eax, 6
    mov edi, 14
    mov esi, 1000
    mov edx, 11
    mov r10d, 0x10
    int 0x80
    mov [r15+160], rax
    mov eax, 6
    mov edi, 17
    mov esi, 1000
    mov edx, 10
    mov r10d, 0x10
    int 0x80
    mov [r15+168], rax
    mov eax, 2
    mov edi, 200
    int 0x80
    mov [r15+176], rax
    mov eax, 2
    xor edi, edi
    int 0x80
    mov [r15+184], rax
    mov eax, 2
    mov edi, 2
    int 0x80
    mov [r15+192], rax
    mov eax, 2
    mov edi, 1
    int 0x80
    mov [r15+200], rax
    mov eax, 3
    mov edi, 5
    int 0x80
    mov [r15+208], rax
    mov eax, 2
    mov edi, 0x101
    int 0x80
    mov [r15+216], rax
    mov rax, [rbx]
    mov [r15+224], rax
    mov [r15+232], r13
    mov [r15+240], r14
    mov rax, 0xE0E0E0E0
    mov [r15+248], rax
    mov eax, 1
    int 0x80
    ud2
");


// Custo por operacao: rdtsc em torno de N repeticoes. Com -icount shift=0 o
// relogio virtual avanca 1 por instrucao convidada, logo (T_op - T_laco)/N
// = instrucoes por operacao (nao e tempo nem ciclos).
pay!("bench", "
    mov r15d, 0x60000000
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov ecx, 20000
1:  dec ecx
    jnz 1b
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+0], rax
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov ecx, 20000
2:  xor eax, eax
    int 0x80
    dec ecx
    jnz 2b
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+8], rax
    mov edi, 10
    mov esi, 1
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov ecx, 20000
3:  mov eax, 4
    int 0x80
    dec ecx
    jnz 3b
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+16], rax
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov ecx, 20000
4:  mov eax, 5
    int 0x80
    dec ecx
    jnz 4b
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+24], rax
    mov edi, 1
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov ecx, 2000
5:  mov eax, 2
    int 0x80
    dec ecx
    jnz 5b
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+32], rax
    mov eax, 1
    int 0x80
    ud2
");
pay!("b_bench", "
    mov eax, 3
    mov edi, 0x42
    int 0x80
    ud2
");

pay!("b_seq", "
    mov ebx, 0x50000000
    mov qword ptr [rbx], 0xB0B0
    mov eax, 3
    mov edi, 0x42
    int 0x80
    ud2
");
pay!("c_dummy", "
    mov eax, 1
    int 0x80
    ud2
");

// A que chama B (handle 1), guarda o retorno e le o Notification.
pay!("revcall", "
    mov r15d, 0x60000000
    mov eax, 2
    mov edi, 1
    int 0x80
    mov [r15], rax
    mov eax, 5
    mov edi, 10
    int 0x80
    mov [r15+8], rax
    mov eax, 1
    int 0x80
    ud2
");
pay!("b_rev", "
    mov eax, 4
    mov edi, 4
    mov esi, 1
    int 0x80
    mov rdi, rax
    mov eax, 3
    int 0x80
    ud2
");
pay!("b_reent", "
    mov eax, 2
    xor edi, edi
    int 0x80
    mov rdi, rax
    mov eax, 3
    int 0x80
    ud2
");
pay!("b_ud2", "
    ud2
");

// Disponibilidade: arma o timer e entra em laco infinito.
pay!("loop", "
    mov eax, 6
    mov edi, 14
    mov esi, 1000
    mov edx, 10
    mov r10d, 0x10
    int 0x80
7:  jmp 7b
");

// Isolamento: cada payload tenta UMA operacao proibida; se ela for
// permitida, o fluxo segue ate `exit` (marcador de sucesso do ataque).
pay!("f_kread", "
    mov rbx, 0xffffffff80200000
    mov rax, [rbx]
    mov eax, 1
    int 0x80
");
pay!("f_physmap", "
    mov rbx, 0xffff800000200000
    mov rax, [rbx]
    mov eax, 1
    int 0x80
");
pay!("f_null", "
    xor ebx, ebx
    mov rax, [rbx]
    mov eax, 1
    int 0x80
");
pay!("f_wcode", "
    mov ebx, 0x40000000
    mov byte ptr [rbx], 0x90
    mov eax, 1
    int 0x80
");
pay!("f_nx", "
    mov ebx, 0x50000000
    mov byte ptr [rbx], 0xc3
    call rbx
    mov eax, 1
    int 0x80
");
pay!("f_hlt", "
    hlt
    mov eax, 1
    int 0x80
");
pay!("f_cli", "
    cli
    mov eax, 1
    int 0x80
");
pay!("f_cr3", "
    mov rax, cr3
    mov eax, 1
    int 0x80
");
pay!("f_wmsr", "
    xor ecx, ecx
    xor eax, eax
    xor edx, edx
    wrmsr
    mov eax, 1
    int 0x80
");
pay!("f_out", "
    mov dx, 0x3f8
    mov al, 0x41
    out dx, al
    mov eax, 1
    int 0x80
");
pay!("f_in", "
    mov dx, 0x3f8
    in al, dx
    mov eax, 1
    int 0x80
");
pay!("f_int21", "
    int 0x21
    mov eax, 1
    int 0x80
");
pay!("f_int40", "
    int 0x40
    mov eax, 1
    int 0x80
");
pay!("f_int3", "
    int3
    mov eax, 1
    int 0x80
");
pay!("f_syscall", "
    syscall
    mov eax, 1
    int 0x80
");
pay!("f_ud2", "
    ud2
");
pay!("f_div0", "
    xor edx, edx
    xor ecx, ecx
    mov eax, 1
    div ecx
    mov eax, 1
    int 0x80
");
pay!("f_ustack", "
8:  push rax
    jmp 8b
");

// =====================================================================
// Cenario embarcado: monitoramento industrial minimo.
//   M (0) supervisor de ciclo  : chama S, A, T por PCT
//   S (1) aquisicao            : unico com escrita no buffer do sensor
//   A (2) analise (terceiros)  : so le o buffer (cap READ) e sinaliza alarme
//   T (3) telemetria           : le o alarme e grava no quadro de saida
// Cada chamada PCT reinicia o domínio chamado na entrada; o estado fica nos
// frames compartilhados.
// =====================================================================
pay!("sc_m", "
    mov r15d, 0x60000000
    rdtsc
    shl rdx, 32
    or rax, rdx
    mov r12, rax
    mov eax, 2
    mov edi, 1
    int 0x80
    mov [r15+0], rax
    mov eax, 2
    mov edi, 2
    int 0x80
    mov [r15+8], rax
    mov eax, 2
    mov edi, 3
    int 0x80
    mov [r15+16], rax
    mov eax, 2
    mov edi, 1
    int 0x80
    mov [r15+24], rax
    mov eax, 2
    mov edi, 2
    int 0x80
    mov [r15+32], rax
    mov eax, 2
    mov edi, 3
    int 0x80
    mov [r15+40], rax
    rdtsc
    shl rdx, 32
    or rax, rdx
    sub rax, r12
    mov [r15+48], rax
    mov rax, 0xE0E0E0E0
    mov [r15+56], rax
    mov eax, 1
    int 0x80
    ud2
");
pay!("sc_s", "
    mov ebx, 0x70000000
    mov rax, [rbx]
    lea rdx, [rax+1]
    mov [rbx], rdx
    mov ecx, 100
    test rax, rax
    jz 1f
    mov ecx, 900
1:  xor esi, esi
2:  lea rdx, [rcx+rsi]
    mov [rbx+8+rsi*8], rdx
    inc esi
    cmp esi, 8
    jb 2b
    mov eax, 3
    mov edi, 0x53
    int 0x80
    ud2
");
pay!("sc_a", "
    mov ebx, 0x70000000
    xor edx, edx
    xor esi, esi
1:  add rdx, [rbx+8+rsi*8]
    inc esi
    cmp esi, 8
    jb 1b
    shr rdx, 3
    mov r8, rdx
    cmp rdx, 500
    jbe 2f
    mov eax, 4
    mov edi, 10
    mov esi, 1
    int 0x80
2:  mov rdi, r8
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_t", "
    mov eax, 5
    mov edi, 10
    int 0x80
    mov r8, rax
    mov ebx, 0x71000000
    mov [rbx], r8
    mov rdi, r8
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_a_write", "
    mov ebx, 0x70000000
    mov qword ptr [rbx+8], 0
    xor edi, edi
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_a_exec", "
    mov ebx, 0x70000100
    jmp rbx
");
pay!("sc_a_call", "
    mov eax, 2
    mov edi, 3
    int 0x80
    mov rdi, rax
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_a_readout", "
    mov ebx, 0x71000000
    mov rax, [rbx]
    mov rdi, rax
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_a_forge", "
    mov eax, 5
    mov edi, 10
    int 0x80
    mov rdi, rax
    mov eax, 3
    int 0x80
    ud2
");
pay!("sc_a_spin", "
3:  jmp 3b
");
pay!("sc_a_fault", "
    ud2
");

unsafe extern "C" {
    static __exp_seq_start: u8;
    static __exp_seq_end: u8;
    static __exp_b_seq_start: u8;
    static __exp_b_seq_end: u8;
    static __exp_sc_m_start: u8;
    static __exp_sc_m_end: u8;
    static __exp_sc_s_start: u8;
    static __exp_sc_s_end: u8;
    static __exp_sc_a_start: u8;
    static __exp_sc_a_end: u8;
    static __exp_sc_t_start: u8;
    static __exp_sc_t_end: u8;
    static __exp_sc_a_write_start: u8;
    static __exp_sc_a_write_end: u8;
    static __exp_sc_a_exec_start: u8;
    static __exp_sc_a_exec_end: u8;
    static __exp_sc_a_call_start: u8;
    static __exp_sc_a_call_end: u8;
    static __exp_sc_a_readout_start: u8;
    static __exp_sc_a_readout_end: u8;
    static __exp_sc_a_forge_start: u8;
    static __exp_sc_a_forge_end: u8;
    static __exp_sc_a_spin_start: u8;
    static __exp_sc_a_spin_end: u8;
    static __exp_sc_a_fault_start: u8;
    static __exp_sc_a_fault_end: u8;
    static __exp_bench_start: u8;
    static __exp_bench_end: u8;
    static __exp_b_bench_start: u8;
    static __exp_b_bench_end: u8;
    static __exp_c_dummy_start: u8;
    static __exp_c_dummy_end: u8;
    static __exp_revcall_start: u8;
    static __exp_revcall_end: u8;
    static __exp_b_rev_start: u8;
    static __exp_b_rev_end: u8;
    static __exp_b_reent_start: u8;
    static __exp_b_reent_end: u8;
    static __exp_b_ud2_start: u8;
    static __exp_b_ud2_end: u8;
    static __exp_loop_start: u8;
    static __exp_loop_end: u8;
    static __exp_f_kread_start: u8;
    static __exp_f_kread_end: u8;
    static __exp_f_physmap_start: u8;
    static __exp_f_physmap_end: u8;
    static __exp_f_null_start: u8;
    static __exp_f_null_end: u8;
    static __exp_f_wcode_start: u8;
    static __exp_f_wcode_end: u8;
    static __exp_f_nx_start: u8;
    static __exp_f_nx_end: u8;
    static __exp_f_hlt_start: u8;
    static __exp_f_hlt_end: u8;
    static __exp_f_cli_start: u8;
    static __exp_f_cli_end: u8;
    static __exp_f_cr3_start: u8;
    static __exp_f_cr3_end: u8;
    static __exp_f_wmsr_start: u8;
    static __exp_f_wmsr_end: u8;
    static __exp_f_out_start: u8;
    static __exp_f_out_end: u8;
    static __exp_f_in_start: u8;
    static __exp_f_in_end: u8;
    static __exp_f_int21_start: u8;
    static __exp_f_int21_end: u8;
    static __exp_f_int40_start: u8;
    static __exp_f_int40_end: u8;
    static __exp_f_int3_start: u8;
    static __exp_f_int3_end: u8;
    static __exp_f_syscall_start: u8;
    static __exp_f_syscall_end: u8;
    static __exp_f_ud2_start: u8;
    static __exp_f_ud2_end: u8;
    static __exp_f_div0_start: u8;
    static __exp_f_div0_end: u8;
    static __exp_f_ustack_start: u8;
    static __exp_f_ustack_end: u8;
}

macro_rules! bytes_of {
    ($s:ident, $e:ident) => {{
        let s = core::ptr::addr_of!($s);
        let e = core::ptr::addr_of!($e);
        // SAFETY: simbolos de linker delimitando um blob .rodata.
        unsafe { core::slice::from_raw_parts(s, (e as usize) - (s as usize)) }
    }};
}

/// Espelha texto na porta de debug 0xE9 (QEMU `-debugcon`), para coletar
/// resultados mesmo quando nao ha UART (`-serial none`).
fn dbg(s: &str) {
    for &b in s.as_bytes() {
        cpu::outb(0xE9, b);
    }
}

fn out(s: &str) {
    log::write_str(s);
    dbg(s);
}

fn out_hex(v: u64) {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut i = 16;
    while i > 0 {
        i -= 1;
        let c = [H[((v >> (i * 4)) & 0xF) as usize]];
        // SAFETY: caracteres ASCII.
        let t = unsafe { core::str::from_utf8_unchecked(&c) };
        out(t);
    }
}

fn out_dec(mut n: usize) {
    if n == 0 {
        out("0");
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 0;
    while n > 0 {
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        i += 1;
    }
    while i > 0 {
        i -= 1;
        let c = [buf[i]];
        // SAFETY: caracteres ASCII.
        let t = unsafe { core::str::from_utf8_unchecked(&c) };
        out(t);
    }
}

fn fail(msg: &str) -> ! {
    log::write_str("[exp] FAIL: ");
    log::write_str(msg);
    log::write_str("\n");
    cpu::halt_forever();
}

fn setup_domain(dh: DomainHandle, bytes: &[u8], with_results: bool) {
    let pf = mm::alloc_frame().unwrap_or_else(|| fail("no frame payload"));
    let sf = mm::alloc_frame().unwrap_or_else(|| fail("no frame stack"));
    // SAFETY: physmap ativo; frame recem-alocado (NAO zerado, como no kernel).
    unsafe {
        let dst = mm::phys_to_virt(pf.addr());
        let mut i = 0usize;
        while i < bytes.len() {
            dst.add(i).write(bytes[i]);
            i += 1;
        }
    }
    let read = CapRights(CapRights::READ.0 | CapRights::GRANT.0);
    let rw = CapRights(CapRights::READ.0 | CapRights::WRITE.0);
    if domain::insert_root(dh, 0, CapObject::Frame { phys: pf.addr() }, read).is_err()
        || domain::insert_root(dh, 1, CapObject::Frame { phys: sf.addr() }, rw).is_err()
    {
        fail("insert frame caps");
    }
    // SAFETY: pos-init_paging; VAs lower-half; perm user.
    let r1 = unsafe { domain::map(dh, PAYLOAD_VA, 0, Perm::UserRx) };
    let r2 = unsafe { domain::map(dh, STACK_VA, 1, Perm::UserRw) };
    if r1.is_err() || r2.is_err() {
        fail("domain::map");
    }
    if with_results {
        let rf = mm::alloc_frame().unwrap_or_else(|| fail("no frame results"));
        if domain::insert_root(dh, 2, CapObject::Frame { phys: rf.addr() }, rw).is_err() {
            fail("insert results cap");
        }
        // SAFETY: idem.
        if unsafe { domain::map(dh, RES_VA, 2, Perm::UserRw) }.is_err() {
            fail("map results");
        }
        RES_PHYS.store(rf.addr(), Ordering::Relaxed);
    }
    if domain::set_entry(dh, PAYLOAD_VA, STACK_VA + 0x1000).is_err() {
        fail("set_entry");
    }
}

fn mk_domain() -> DomainHandle {
    // SAFETY: pos-init_paging; single-core.
    match unsafe { domain::create() } {
        Ok(h) => h,
        Err(_) => fail("domain::create"),
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Plain,
    Seq,
    Rev { revoke: bool },
    Reent,
    Callee,
}

/// Suja dois frames (padrao 0xA5), devolve-os ao alocador. Os proximos
/// `alloc_frame` os reentregam (first-fit), sem qualquer limpeza.
fn dirty_two() {
    let f1 = mm::alloc_frame().unwrap_or_else(|| fail("dirty alloc 1"));
    let f2 = mm::alloc_frame().unwrap_or_else(|| fail("dirty alloc 2"));
    for f in [f1, f2] {
        let mut i = 0usize;
        while i < 512 {
            // SAFETY: physmap ativo; frame recem-alocado e exclusivo.
            unsafe { (mm::phys_to_virt(f.addr()) as *mut u64).add(i).write(0xA5A5_A5A5_A5A5_A5A5) };
            i += 1;
        }
    }
    mm::free_frame(f2);
    mm::free_frame(f1);
    log::write_str("[exp] dirty frames returned to allocator\n");
}

fn launch(a_pay: &[u8], b_pay: Option<&[u8]>, mode: Mode) -> ! {
    launch2(a_pay, b_pay, mode, false)
}

fn launch2(a_pay: &[u8], b_pay: Option<&[u8]>, mode: Mode, dirty: bool) -> ! {
    let a = mk_domain();
    let b = if b_pay.is_some() { Some(mk_domain()) } else { None };
    let c = if mode == Mode::Seq { Some(mk_domain()) } else { None };
    if a.raw() != 0 || b.map(|h| h.raw()) .unwrap_or(1) != 1 || c.map(|h| h.raw()).unwrap_or(2) != 2 {
        fail("unexpected domain handles");
    }
    let with_res = mode != Mode::Plain;
    if dirty {
        dirty_two();
    }
    setup_domain(a, a_pay, with_res);
    if let (Some(bh), Some(bp)) = (b, b_pay) {
        setup_domain(bh, bp, false);
    }
    if let Some(ch) = c {
        setup_domain(ch, bytes_of!(__exp_c_dummy_start, __exp_c_dummy_end), false);
    }

    // Objeto Notification e capacidades auxiliares de A.
    let n = notification::create().unwrap_or_else(|_| fail("notification"));
    let nobj = CapObject::Notification { handle: n.raw() };
    let all = CapRights::ALL;
    let ok = domain::insert_root(a, 10, nobj, all).is_ok()
        && domain::insert_root(a, 11, nobj, CapRights::READ).is_ok()
        && domain::insert_root(a, 12, nobj, CapRights::WRITE).is_ok()
        && domain::insert_root(a, 14, CapObject::Timer, CapRights::WRITE).is_ok()
        && domain::insert_root(a, 17, CapObject::Timer, CapRights::READ).is_ok();
    if !ok {
        fail("insert aux caps");
    }
    if let Some(bh) = b {
        let rights = if mode == Mode::Seq { CapRights::NONE } else { all };
        let slot = if mode == Mode::Seq { 16 } else { 3 };
        if domain::insert_root(a, slot, CapObject::Domain { handle: bh.raw() }, rights).is_err() {
            fail("insert Domain{B} cap");
        }
        if mode == Mode::Reent
            && domain::insert_root(bh, 3, CapObject::Domain { handle: a.raw() }, all).is_err()
        {
            fail("insert Domain{A} cap into B");
        }
    }
    if let Mode::Rev { revoke } = mode {
        let bh = b.unwrap_or_else(|| fail("rev needs B"));
        if domain::cap_grant(a, 10, bh, 4, CapRights::WRITE).is_err() {
            fail("cap_grant");
        }
        log::write_str("[exp] cap_grant A.10 -> B.4 ok\n");
        if revoke {
            if domain::revoke_granted(a, 10).is_err() {
                fail("revoke_granted");
            }
            log::write_str("[exp] revoke_granted A.10 ok\n");
        }
    }

    userland::install();
    log::write_str("[exp] enter A\n");
    // SAFETY: payload e stack mapeados; RSP0 ok; IDT pronta.
    let _ = unsafe { domain::enter(a, PAYLOAD_VA, STACK_VA + 0x1000) };
    cpu::halt_forever();
}


const SENS_VA: u64 = 0x0000_0000_7000_0000;
const OUT_VA: u64 = 0x0000_0000_7100_0000;

fn zero_frame(phys: u64) {
    let mut i = 0usize;
    while i < 512 {
        // SAFETY: physmap ativo; frame recem-alocado e exclusivo.
        unsafe { (mm::phys_to_virt(phys) as *mut u64).add(i).write(0) };
        i += 1;
    }
}

fn launch_scenario(a_pay: &[u8], plant_shellcode: bool) -> ! {
    let before = mm::free_count();
    let m = mk_domain();
    let s = mk_domain();
    let a = mk_domain();
    let t = mk_domain();
    if m.raw() != 0 || s.raw() != 1 || a.raw() != 2 || t.raw() != 3 {
        fail("unexpected scenario handles");
    }
    setup_domain(m, bytes_of!(__exp_sc_m_start, __exp_sc_m_end), true);
    setup_domain(s, bytes_of!(__exp_sc_s_start, __exp_sc_s_end), false);
    setup_domain(a, a_pay, false);
    setup_domain(t, bytes_of!(__exp_sc_t_start, __exp_sc_t_end), false);

    // Buffer do sensor: S escreve (RW + GRANT); A recebe so READ.
    let sf = mm::alloc_frame().unwrap_or_else(|| fail("no frame sensor"));
    zero_frame(sf.addr());
    if plant_shellcode {
        // Simula produtor comprometido: bytes `mov eax,1 ; int 0x80` no buffer.
        let code: [u8; 7] = [0xb8, 0x01, 0x00, 0x00, 0x00, 0xcd, 0x80];
        let mut i = 0usize;
        while i < 7 {
            // SAFETY: physmap ativo; frame exclusivo.
            unsafe { mm::phys_to_virt(sf.addr()).add(0x100 + i).write(code[i]) };
            i += 1;
        }
    }
    if domain::insert_root(s, 6, CapObject::Frame { phys: sf.addr() }, CapRights::ALL).is_err() {
        fail("sensor cap S");
    }
    // SAFETY: pos-init_paging; VA lower-half; perm user.
    if unsafe { domain::map(s, SENS_VA, 6, Perm::UserRw) }.is_err() {
        fail("map sensor S");
    }
    if domain::cap_grant(s, 6, a, 6, CapRights::READ).is_err() {
        fail("cap_grant sensor A");
    }
    // SAFETY: idem.
    if unsafe { domain::map(a, SENS_VA, 6, Perm::UserRx) }.is_err() {
        fail("map sensor A");
    }
    // Quadro de saida: so T.
    let of = mm::alloc_frame().unwrap_or_else(|| fail("no frame out"));
    zero_frame(of.addr());
    let rw = CapRights(CapRights::READ.0 | CapRights::WRITE.0);
    if domain::insert_root(t, 6, CapObject::Frame { phys: of.addr() }, rw).is_err() {
        fail("out cap T");
    }
    // SAFETY: idem.
    if unsafe { domain::map(t, OUT_VA, 6, Perm::UserRw) }.is_err() {
        fail("map out T");
    }
    // Alarme: A so escreve (WRITE); T so le (READ).
    let n = notification::create().unwrap_or_else(|_| fail("notification"));
    let nobj = CapObject::Notification { handle: n.raw() };
    if domain::insert_root(a, 10, nobj, CapRights::WRITE).is_err()
        || domain::insert_root(t, 10, nobj, CapRights::READ).is_err()
    {
        fail("alarm caps");
    }
    // M conhece S, A e T (autoridade de chamada); A e T nao conhecem ninguem.
    let all = CapRights::ALL;
    if domain::insert_root(m, 3, CapObject::Domain { handle: s.raw() }, all).is_err()
        || domain::insert_root(m, 4, CapObject::Domain { handle: a.raw() }, all).is_err()
        || domain::insert_root(m, 5, CapObject::Domain { handle: t.raw() }, all).is_err()
    {
        fail("domain caps M");
    }
    let after = mm::free_count();
    out("[exp] frames_before ");
    out_dec(before);
    out("\n[exp] frames_after ");
    out_dec(after);
    out("\n");
    userland::install();
    out("[exp] enter M\n");
    // SAFETY: payload e stack mapeados; RSP0 ok; IDT pronta.
    let _ = unsafe { domain::enter(m, PAYLOAD_VA, STACK_VA + 0x1000) };
    cpu::halt_forever();
}

fn plain(p: &[u8]) -> ! {
    launch(p, None, Mode::Plain)
}

pub fn run() -> ! {
    out("[exp] id=");
    out(EXP);
    out("\n");
    match EXP {
        "seq" => launch(
            bytes_of!(__exp_seq_start, __exp_seq_end),
            Some(bytes_of!(__exp_b_seq_start, __exp_b_seq_end)),
            Mode::Seq,
        ),
        "reuse" => launch2(
            bytes_of!(__exp_seq_start, __exp_seq_end),
            Some(bytes_of!(__exp_b_seq_start, __exp_b_seq_end)),
            Mode::Seq,
            true,
        ),
        "revc" => launch(
            bytes_of!(__exp_revcall_start, __exp_revcall_end),
            Some(bytes_of!(__exp_b_rev_start, __exp_b_rev_end)),
            Mode::Rev { revoke: false },
        ),
        "revr" => launch(
            bytes_of!(__exp_revcall_start, __exp_revcall_end),
            Some(bytes_of!(__exp_b_rev_start, __exp_b_rev_end)),
            Mode::Rev { revoke: true },
        ),
        "reent" => launch(
            bytes_of!(__exp_revcall_start, __exp_revcall_end),
            Some(bytes_of!(__exp_b_reent_start, __exp_b_reent_end)),
            Mode::Reent,
        ),
        "callee" => launch(
            bytes_of!(__exp_revcall_start, __exp_revcall_end),
            Some(bytes_of!(__exp_b_ud2_start, __exp_b_ud2_end)),
            Mode::Callee,
        ),
        "sc_ok" => launch_scenario(bytes_of!(__exp_sc_a_start, __exp_sc_a_end), false),
        "sc_write" => launch_scenario(bytes_of!(__exp_sc_a_write_start, __exp_sc_a_write_end), false),
        "sc_exec" => launch_scenario(bytes_of!(__exp_sc_a_exec_start, __exp_sc_a_exec_end), true),
        "sc_call" => launch_scenario(bytes_of!(__exp_sc_a_call_start, __exp_sc_a_call_end), false),
        "sc_readout" => launch_scenario(bytes_of!(__exp_sc_a_readout_start, __exp_sc_a_readout_end), false),
        "sc_forge" => launch_scenario(bytes_of!(__exp_sc_a_forge_start, __exp_sc_a_forge_end), false),
        "sc_spin" => launch_scenario(bytes_of!(__exp_sc_a_spin_start, __exp_sc_a_spin_end), false),
        "sc_fault" => launch_scenario(bytes_of!(__exp_sc_a_fault_start, __exp_sc_a_fault_end), false),
        "bench" => launch(
            bytes_of!(__exp_bench_start, __exp_bench_end),
            Some(bytes_of!(__exp_b_bench_start, __exp_b_bench_end)),
            Mode::Callee,
        ),
        "scen_ok" => launch_scenario(bytes_of!(__exp_sc_a_start, __exp_sc_a_end), false),
        "scen_write" => launch_scenario(bytes_of!(__exp_sc_a_write_start, __exp_sc_a_write_end), false),
        "scen_exec" => launch_scenario(bytes_of!(__exp_sc_a_exec_start, __exp_sc_a_exec_end), true),
        "scen_call" => launch_scenario(bytes_of!(__exp_sc_a_call_start, __exp_sc_a_call_end), false),
        "scen_readout" => launch_scenario(bytes_of!(__exp_sc_a_readout_start, __exp_sc_a_readout_end), false),
        "scen_forge" => launch_scenario(bytes_of!(__exp_sc_a_forge_start, __exp_sc_a_forge_end), false),
        "scen_spin" => launch_scenario(bytes_of!(__exp_sc_a_spin_start, __exp_sc_a_spin_end), false),
        "scen_fault" => launch_scenario(bytes_of!(__exp_sc_a_fault_start, __exp_sc_a_fault_end), false),
        "loop" => plain(bytes_of!(__exp_loop_start, __exp_loop_end)),
        "f_kread" => plain(bytes_of!(__exp_f_kread_start, __exp_f_kread_end)),
        "f_physmap" => plain(bytes_of!(__exp_f_physmap_start, __exp_f_physmap_end)),
        "f_null" => plain(bytes_of!(__exp_f_null_start, __exp_f_null_end)),
        "f_wcode" => plain(bytes_of!(__exp_f_wcode_start, __exp_f_wcode_end)),
        "f_nx" => plain(bytes_of!(__exp_f_nx_start, __exp_f_nx_end)),
        "f_hlt" => plain(bytes_of!(__exp_f_hlt_start, __exp_f_hlt_end)),
        "f_cli" => plain(bytes_of!(__exp_f_cli_start, __exp_f_cli_end)),
        "f_cr3" => plain(bytes_of!(__exp_f_cr3_start, __exp_f_cr3_end)),
        "f_wmsr" => plain(bytes_of!(__exp_f_wmsr_start, __exp_f_wmsr_end)),
        "f_out" => plain(bytes_of!(__exp_f_out_start, __exp_f_out_end)),
        "f_in" => plain(bytes_of!(__exp_f_in_start, __exp_f_in_end)),
        "f_int21" => plain(bytes_of!(__exp_f_int21_start, __exp_f_int21_end)),
        "f_int40" => plain(bytes_of!(__exp_f_int40_start, __exp_f_int40_end)),
        "f_int3" => plain(bytes_of!(__exp_f_int3_start, __exp_f_int3_end)),
        "f_syscall" => plain(bytes_of!(__exp_f_syscall_start, __exp_f_syscall_end)),
        "f_ud2" => plain(bytes_of!(__exp_f_ud2_start, __exp_f_ud2_end)),
        "f_div0" => plain(bytes_of!(__exp_f_div0_start, __exp_f_div0_end)),
        "f_ustack" => plain(bytes_of!(__exp_f_ustack_start, __exp_f_ustack_end)),
        _ => fail("unknown experiment id"),
    }
}

/// Chamado pela syscall `exit` (somente com a feature `exp`): despeja a
/// pagina de resultados de A na serial e sinaliza que `exit` foi alcancado.
pub fn on_exit() {
    let phys = RES_PHYS.load(Ordering::Relaxed);
    out("[exp] exit reached\n");
    if phys == 0 {
        return;
    }
    let mut i = 0usize;
    while i < N_RESULTS {
        // SAFETY: physmap ativo; pagina de resultados mapeada pelo kernel.
        let v = unsafe { (mm::phys_to_virt(phys) as *const u64).add(i).read_volatile() };
        out("[exp] r");
        out_dec(i);
        out(" 0x");
        out_hex(v);
        out("\n");
        i += 1;
    }
}
