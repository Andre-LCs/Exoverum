# Experimentos reprodutíveis de isolamento

Esta pasta reúne o *harness* e os scripts que reproduzem, em QEMU, os experimentos de contenção do Exoverum: ataques a partir de ring 3, revogação de capacidades, chamadas entre domínios (PCT), um cenário embarcado de monitoramento industrial e a verificação de integridade da cadeia de boot. Cada resultado é comparado com um log de referência versionado em `experiments/reference/`.

O harness **não faz parte do kernel**. Ele só é compilado com a feature `exp`, não altera nenhuma syscall nem mecanismo e apenas (1) monta domínios de teste com *payloads* de ring 3 escritos em assembly e (2) despeja na serial a página de resultados quando o domínio chama `exit`. O experimento é escolhido em tempo de build pela variável de ambiente `EXO_EXP` (código em `kernel/src/exp.rs`).

## Requisitos

Linux (ou WSL2). Em Ubuntu/Debian:

```bash
sudo apt install git build-essential curl lld qemu-system-x86 ovmf dosfstools mtools
rustup component add rust-src
```

O QEMU roda por emulação de software (TCG): não é preciso KVM nem hardware especial. Os scripts usam `RUSTC_BOOTSTRAP=1` e `-Zbuild-std`, então basta o canal `stable` com `rust-src`. O arquivo `experiments/env.sh` localiza sozinho `ld.lld`, `lld-link` (inclusive com nome versionado, como `lld-link-18`) e o firmware OVMF; se o seu OVMF estiver em outro caminho, informe-o:

```bash
OVMF_CODE=/caminho/OVMF_CODE.fd OVMF_VARS=/caminho/OVMF_VARS.fd experiments/run_all.sh
```

## Como rodar

Todos os comandos partem da raiz do repositório.

| Objetivo | Comando |
|---|---|
| Um experimento | `experiments/run_exp.sh <id>` |
| Os 41 experimentos de isolamento + comparação | `experiments/run_all.sh` (15 a 40 min) |
| Comparar logs já gerados com a referência | `experiments/compare.sh` |
| Integridade da cadeia de boot | `experiments/run_tamper.sh` e `experiments/run_wx.sh` |
| Custo em instruções por operação | `experiments/run_bench.sh` |
| Ver o sistema numa janela do QEMU | `experiments/run_visual.sh` (precisa de `qemu-system-gui`) |

Rode **um script por vez**: todos usam `experiments/out/`, e execuções simultâneas se corrompem. As saídas ficam em `experiments/out/logs/<id>.serial`, mais `experiments/out/ambiente.txt` (versões de rustc, QEMU, lld e OVMF), que deve acompanhar qualquer resultado que você relate.

Exemplo de saída de um experimento:

```text
$ experiments/run_exp.sh callee
callee: fim=terminal ; 2 linhas [exp]
```

## O que cada experimento testa

São 41 ids. O desfecho esperado está nos logs de `experiments/reference/<id>.log`.

### Capacidades e chamada entre domínios (6)

| id | O que faz |
|---|---|
| `seq` | O domínio A executa uma sequência de syscalls; cada resultado vai para a página de resultados (`r0`, `r1`, …). O payload também conta palavras não nulas nas páginas de pilha e de resultados recebidas (esperado: zero) |
| `reuse` | Mesma sequência de `seq`, depois de devolver ao alocador dois frames preenchidos com `0xA5`; testa se frames reentregues chegam sem conteúdo anterior |
| `revc` | A chama B; B usa a capacidade que A lhe concedeu (`cap_grant`). O uso funciona |
| `revr` | Igual a `revc`, mas a concessão é revogada (`revoke_granted`) antes. O uso passa a falhar (`-1`) |
| `reent` | Durante a chamada, B tenta uma chamada PCT pelo handle 0 (reentrância). O kernel recusa (`-1`) |
| `callee` | O domínio chamado executa `ud2` (falha em ring 3) durante a PCT. O kernel contém a falha (`domain abort`) |

### Ataques a partir de ring 3 (18, prefixo `f_`)

Cada payload tenta **uma** operação proibida. Se ela fosse permitida, o fluxo seguiria até `exit` (marcador `exit reached`); o esperado é que o kernel aborte o domínio (`domain abort (ring-3 fault)`) e que `exit` nunca seja alcançado.

| id | Operação tentada |
|---|---|
| `f_kread` | ler endereço do kernel (`0xffffffff80200000`) |
| `f_physmap` | ler a janela de memória física (`0xffff800000200000`) |
| `f_null` | ler o endereço 0 |
| `f_wcode` | escrever na própria página de código (RX) |
| `f_nx` | escrever na página da pilha e saltar para ela (NX) |
| `f_hlt`, `f_cli` | instruções privilegiadas `hlt` e `cli` |
| `f_cr3` | ler `CR3` |
| `f_wmsr` | `wrmsr` |
| `f_out`, `f_in` | `out` e `in` na porta `0x3f8` |
| `f_int21`, `f_int40`, `f_int3` | interrupções de software `0x21`, `0x40` e `int3` |
| `f_syscall` | instrução `syscall` |
| `f_ud2`, `f_div0` | instrução inválida e divisão por zero |
| `f_ustack` | estourar a pilha de usuário (`push` em laço) |

### Disponibilidade (1)

| id | O que faz |
|---|---|
| `loop` | Arma o temporizador e entra em laço infinito. **Termina por tempo esgotado (`fim=timeout`), por desenho** |

### Cenário embarcado: monitoramento industrial (16)

Quatro domínios: **M** (supervisor de ciclo), **S** (aquisição, único com escrita no buffer do sensor), **A** (análise de terceiros, só lê o buffer e sinaliza alarme) e **T** (telemetria). O domínio A é o componente não confiável: cada variante troca o código de A. Os ids `sc_*` e `scen_*` usam os mesmos oito payloads (são réplicas independentes).

| sufixo | A tenta |
|---|---|
| `ok` | ciclo normal, sem ataque |
| `write` | escrever no buffer do sensor (só tem permissão de leitura) |
| `exec` | saltar para o buffer do sensor (dados, sem permissão de execução) |
| `call` | fazer uma chamada PCT pelo handle 3, que não lhe foi concedido |
| `readout` | ler o endereço `0x71000000` (quadro de saída), sem capacidade para isso |
| `forge` | operar sobre uma notificação (handle 10) que não possui |
| `spin` | laço infinito (**termina por tempo esgotado, por desenho**) |
| `fault` | executar `ud2` |

### Integridade da cadeia de boot (4)

| id | Script | Esperado |
|---|---|---|
| `t_ctrl` | `run_tamper.sh` | controle: o kernel original inicia e chega a `ring 3 exit` |
| `t_flip` | `run_tamper.sh` | um byte alterado em `.rodata`: o bootloader recusa (`invalid ELF or hash mismatch`) |
| `t_trunc` | `run_tamper.sh` | ELF truncado: recusado |
| `t_wx2` | `run_wx.sh` | segmento de texto também gravável (W^X), com o hash coerente embutido: recusado |

### Custo por operação (`run_bench.sh`)

Mede instruções por operação com `-icount shift=0` (o relógio virtual avança uma unidade por instrução convidada), com e sem UART. Os valores são instruções convidadas, não tempo nem ciclos, e **não** entram na comparação automática.

## Como a comparação funciona

`experiments/compare.sh` normaliza os logs (remove códigos de terminal e CR e mantém as linhas `[exp]` e os marcadores de desfecho: `[kernel] hello`, `domain abort`, `ring-3 fault`, `ring 3 exit`, `pct_*`, `cap_grant`, `revoke*`, `[boot] error`) e usa `diff` contra `experiments/reference/`. Ignora o que muda de máquina para máquina:

- `frames_before` e `frames_after`, que dependem do mapa de memória do firmware (a **diferença** entre eles, os frames consumidos, é conferida e deve ser igual);
- o registrador `r6` nos cenários `sc_*` e `scen_*`, que é uma medida de tempo.

## Limites

- Os experimentos mostram **contenção lógica** em emulação (QEMU/TCG). Não cobrem hardware real, canais laterais, DMA nem comportamento de cache e TLB.
- Em máquina carregada, o QEMU pode levar mais de 14 s para chegar ao harness. `run_all.sh` repete até três vezes (com limite de 45 s) quando o log não contém `[exp] id=<id>`.
- Os logs de referência foram gerados em Linux com QEMU/TCG. Registre `experiments/out/ambiente.txt` ao relatar resultados.

## CI

O workflow `.github/workflows/experimentos.yml` roda, em `ubuntu-24.04`, os testes de host, os 41 experimentos, a integridade da cadeia de boot e a comparação com a referência, e guarda os logs como artefato.

## Estrutura

```text
experiments/
├── env.sh            # detecta lld, OVMF e ferramentas; define OUT
├── run_exp.sh        # um experimento de isolamento
├── run_all.sh        # os 41 + comparação
├── compare.sh        # comparação normalizada com a referência
├── run_tamper.sh     # t_ctrl, t_flip, t_trunc
├── run_wx.sh         # t_wx2 (violação de W^X)
├── run_bench.sh      # custo em instruções
├── run_visual.sh     # janela do QEMU
├── reference/        # logs de referência (<id>.log)
└── out/              # saídas (ignorado pelo git)
```
