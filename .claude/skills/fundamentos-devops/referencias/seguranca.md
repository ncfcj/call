# Segurança da esteira e da cadeia de fornecimento

A esteira tem código-fonte, segredos e permissão de publicar. Para um atacante, vale mais que o servidor: um pacote
adulterado na origem chega assinado a todos os usuários.

O específico do GitHub Actions está em [Segurança do Actions](actions-seguranca.md).

## Pensar como quem ataca

| Onde | Ataque | Defesa |
|---|---|---|
| Conta de quem desenvolve | Roubo de token ou senha | Chave de acesso física ou *passkey*, token curto e restrito |
| Código | PR que esconde algo | Revisão, branch protegida |
| Dependência | Nome parecido, pacote sequestrado | Lockfile, espera, menos dependências |
| Esteira | PR que muda o build, action trocada | Commit fixo, permissão mínima, sem segredo em PR de fora |
| Cache e artefato | Envenenar e esperar a release ler | Release sem cache compartilhado |
| Artefato | Trocar o arquivo publicado | Assinatura, atestado, release imutável |
| Deploy | Credencial larga demais | Um segredo por ambiente, vida curta |

**OWASP Top 10 de CI/CD** [norma]: fluxo sem controle (1), identidade e acesso (2), dependências (3), execução de esteira envenenada
(4), permissão da esteira (5), higiene de credenciais (6), configuração insegura (7), serviços de terceiros sem controle (8),
integridade de artefato (9) e falta de registro (10). Boa lista para revisar uma vez por semestre.

## Verificações e onde pôr

| Tipo | O que acha | Onde | No Rust |
|---|---|---|---|
| Segredo no código | Chave esquecida | Antes do push, e no servidor | Bloqueio de push do GitHub, `gitleaks` |
| SAST | Padrão inseguro no código | PR | CodeQL, `clippy` |
| SCA | Vulnerabilidade e licença de dependência | PR **e** todo dia | `cargo-deny`, `cargo-audit` |
| Imagem | Pacote vulnerável do sistema | Build e semanal | `trivy`, `grype` |
| Infraestrutura | Porta aberta, privilégio | PR | `trivy config`, `zizmor` para workflows |
| DAST | Falha no sistema rodando | Homologação | ZAP |

- Rode a SCA também **por agenda**: a vulnerabilidade aparece sem o seu código mudar.
- Achado precisa de dono e decisão: corrigir, aceitar com motivo e data para rever, ou não se aplica. Exceção sem motivo vira
  lixo permanente.
- Priorize pelo que é **alcançável e exposto**, não só pela nota CVSS. O catálogo KEV da CISA mostra o que já é explorado.
- A ferramenta de segurança também é dependência. Em março de 2026, 76 das 77 tags da action do Trivy foram apontadas
  para código malicioso. [oficial]

## Dependências

1. Precisa mesmo? Cada uma traz as dela.
2. Olhe manutenção, donos e código do que roda no build (`build.rs` e macro procedural executam na sua máquina).
3. Trave versões; use `--locked` no CI e na release.
4. Espere alguns dias antes de adotar a novidade. O Cargo tem isso de fábrica desde a 1.100 (`global-min-publish-age` em
   `[registry]`) e ignora o prazo para o que já está no `Cargo.lock`. [relato]
5. Restrinja origens: registro oficial e os repositórios listados.

## Provar a origem

- **SBOM:** a lista de ingredientes (formatos SPDX e CycloneDX). Responde "usamos a biblioteca X?" em minutos.
- **Procedência:** registro assinado de que commit, workflow e máquina geraram o arquivo.
- **Assinatura:** prova quem publicou, não que é bom.

**SLSA**, trilha de build: [norma]

| Nível | Exige | Protege de |
|---|---|---|
| 0 | Nada | Nada |
| 1 | Procedência existe | Engano |
| 2 | Plataforma hospedada gera e assina | Alteração depois do build |
| 3 | Build isolado; quem escreve o passo não alcança a chave | Alteração durante o build |

A versão 1.2 somou a trilha de código-fonte. No GitHub, `actions/attest` dá o nível 2, e o 3 com o build num workflow reutilizável
compartilhado. [oficial] Só vale se alguém **verificar**: ponha a verificação no instalador ou no deploy.

**SSDF** (NIST SP 800-218) organiza as práticas em quatro grupos: preparar a organização, proteger o software, produzir software
bem protegido e responder a vulnerabilidades. Útil como índice quando um cliente pede "processo seguro". [norma]

## Segredos na prática

- Um por uso e por ambiente. Assim dá para trocar um sem parar o resto.
- Somente leitura quando bastar (*deploy key* de leitura, token restrito).
- Nunca em argumento de comando (aparece na lista de processos), em log, em artefato nem em imagem.
- Mascarar em log é última linha: valor transformado (base64, JSON, partido em linhas) escapa.
- Chave de **assinatura** é a mais valiosa: cópia fora da nuvem e só a release a enxerga. Perder impede atualizar;
  vazar permite que outro publique por você.

## Quando vazar

1. Revogue e troque agora, antes de limpar.
2. Veja o que ele alcançava e o que foi feito com ele (log de auditoria).
3. Se a esteira foi atingida, considere vazado **tudo** o que ela enxergava, e suspeitos os artefatos do período.
4. Runner próprio atingido: reinstale. Não confie em limpar.
5. Avise quem foi afetado e escreva o postmortem.

Fontes deste capítulo: [bibliografia](bibliografia.md#segurança-da-cadeia).
