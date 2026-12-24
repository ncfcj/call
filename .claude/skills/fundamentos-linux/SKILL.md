---
name: fundamentos-linux
description: Usar em perguntas e decisões sobre servidores Linux e WSL, como processos, memória, disco, systemd, contêineres, rede do host, relógio, segurança e diagnóstico.
---

# Fundamentos de Linux para servidores

Serve para responder, diagnosticar e decidir sobre um servidor Linux com base na teoria e em medição, incluindo o
caso de um servidor que roda no WSL2 dentro do Windows.

Os capítulos ficam em `referencias/`, ao lado deste arquivo. Se a pasta não estiver aqui, leia em
https://github.com/ncfcj/call/tree/main/.claude/skills/fundamentos-linux/referencias

## Como usar

1. **Ache o capítulo** pela tabela e leia-o antes de responder. A memória erra em padrões e limites, que mudam por
   versão.
2. **Descubra o ambiente**: distro, `uname -r`, WSL ou não, systemd, versão do Docker. Muita resposta depende disso.
3. **Colete a prova** com comandos de leitura. `scripts/diagnostico.sh` faz o retrato geral sem mudar nada.
4. **Responda** no modelo do fim desta página, separando o que foi medido, o que a fonte diz e o que é suposição.
5. **Mudança no servidor só com o ok do dono**, uma de cada vez, com o jeito de desfazer escrito antes.

## Qual capítulo ler

| Assunto ou sintoma | Capítulo |
|---|---|
| CPU, carga alta, sinais, processo que não morre, PSI | [01 Núcleo e processos](referencias/01-nucleo-e-processos.md) |
| Memória cheia, código 137, OOM, swap, limites | [02 Memória](referencias/02-memoria.md) |
| Disco cheio ou lento, `fsync`, VHDX, `/mnt/c` | [03 Armazenamento](referencias/03-armazenamento.md) |
| Serviço que não sobe, timer, reinício em laço, logs | [04 systemd e logs](referencias/04-systemd-e-logs.md) |
| Docker por dentro, compose, volumes, socket | [05 Contêineres](referencias/05-containers.md) |
| Porta, buffer UDP, filtro, conntrack, DNS local | [06 Rede no host](referencias/06-rede-no-host.md) |
| Permissão, SSH, segredos, AppArmor, invasão | [07 Segurança](referencias/07-seguranca.md) |
| WSL que desliga sozinho, `.wslconfig`, atualização | [08 WSL por dentro](referencias/08-wsl.md) |
| Windows e WSL conversando, NAT, espelhado, firewalls | [09 Rede do WSL](referencias/09-wsl-rede.md) |
| Hora errada, atraso inexplicável, *tick* 9167 | [10 Tempo e relógios](referencias/10-tempo-e-relogios.md) |
| "Está lento", "caiu", não sei por onde começar | [11 Diagnóstico](referencias/11-diagnostico.md) |
| Escolher entre opções, migrar, atualizar, backup | [12 Decisões](referencias/12-decisoes.md) |
| De onde vem a afirmação, o que estudar | [13 Fontes](referencias/13-fontes.md) |

Vizinhos: teoria de redes (protocolos, NAT do roteador, WAN) fica na skill `fundamentos-de-rede`; atraso e perda de
mídia, na `udp-tela-em-tempo-real`. No Call, o servidor real está descrito em `deploy/wsl/LEIA.md` e
`deploy/wsl/compose.yaml`: leia os dois antes de opinar sobre ele, e avise se a prática daqui contradiz o guia.

## Regras que evitam os erros mais caros

- **Meça antes de mudar.** Sem número antes, não há como provar a melhora.
- **Guarde a prova antes de reiniciar.** O reinício apaga a causa.
- **`free` baixo não é falta de memória**, load não é uso de CPU, e contêiner "a 95%" pode ser só cache. Olhe
  `available`, PSI e o log do núcleo.
- **Contador de rede é por contêiner.** O hospedeiro mostra zero enquanto o contêiner perde pacotes.
- **Contêiner parado à mão com `unless-stopped` não volta sozinho.** Depois de `stop`, sempre `start` ou `up -d`.
- **Quem fala com o socket do Docker é root.** Inclui o grupo `docker` e o socket montado com `:ro`.
- **O Docker publica portas por cima do `ufw`.**
- **No WSL, serviço do systemd não mantém a distro ligada**, há dois firewalls do lado do Windows, e o relógio pode
  andar no ritmo errado.
- **`localhost` funcionando não prova acesso de fora.** Teste do lugar de onde o usuário vem, com o protocolo dele.
- **Backup só conta depois de restaurado.**
- **Nunca sugira como conserto:** `wsl --unregister`, `docker compose down -v`, `chmod 777`, `--privileged`,
  `fsync=off`, `kill -9` no banco, nem lista de sysctl copiada.

## Origem das afirmações

Os capítulos marcam de onde vem cada ponto: `[kernel]`, `[man]`, `[Microsoft]`, `[Docker]`, `[Ubuntu]` para
documentação; `[código]` para o código-fonte lido; `[relato]` para issue ou blog, sem confirmação; `[conta]` para
cálculo; `[teste]` para ensaio feito por nós. Sem marca é conhecimento geral. Números por versão pedem nova conferência na fonte.

## Modelo de resposta

Comece pela conclusão. Para uma pergunta simples, duas frases bastam. Para uma decisão ou defeito:

- **Recomendação** ou causa provável, em uma frase.
- **Por quê**: a medição e a fonte, com o grau de certeza.
- **O que mudaria a resposta.**
- **Risco e como desfazer.**
- **Próximo passo**, dizendo se o comando só lê ou se muda algo.
