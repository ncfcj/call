# Infraestrutura, contêineres e configuração

## Infraestrutura como código

Descreva a infraestrutura em arquivos versionados e deixe a máquina aplicar. Ganho real: recriar o ambiente, revisar a
mudança antes e saber quem mudou o quê.

| Conceito | Significado |
|---|---|
| Declarativo | Diz o resultado ("3 instâncias"); a ferramenta calcula os passos |
| Imperativo | Diz os passos; quem escreve cuida de rodar duas vezes sem estragar |
| Idempotente | Aplicar de novo não muda nada |
| Desvio (*drift*) | O real ficou diferente do arquivo, em geral por mudança à mão |
| Imutável | Não se conserta a máquina: troca-se por outra |

| Situação | Ferramenta que basta |
|---|---|
| Um servidor, alguns contêineres | `compose.yaml` no git e scripts idempotentes |
| Várias máquinas para configurar | Ansible |
| Recursos de nuvem | Terraform, OpenTofu ou Pulumi. O arquivo de estado contém segredos: guarde remoto, cifrado e com trava |
| Muitos serviços em muitas máquinas | Kubernetes, com alguém dedicado a ele |

**Teste do servidor perdido:** se o disco morrer hoje, quanto tempo até voltar, só com o git, o backup e o guia? Faça uma
vez, numa máquina limpa, e anote onde travou. É a melhor revisão de infraestrutura que existe.

## GitOps

Quatro princípios: estado desejado **declarado**, **versionado e imutável**, **puxado** por um agente e **reconciliado** o
tempo todo. [norma]

| | Empurrar (*push*) | Puxar (*pull*) |
|---|---|---|
| Quem age | A esteira entra no servidor | O servidor busca o pedido |
| Credencial | A esteira guarda a chave do servidor | O servidor guarda um token de leitura |
| Rede | Precisa de porta aberta ou túnel | Só conexões de saída |
| Atraso | Imediato | O intervalo da consulta |

Puxar é a escolha melhor para servidor doméstico ou atrás de NAT. Um script com timer que busca o pedido e grava o
resultado tem boa parte do ganho. Falta a reconciliação: se alguém mudar algo à mão, ele não percebe.

## Contêineres

Contêiner é processo isolado pelo núcleo do sistema, não uma máquina virtual. Por dentro, veja a `fundamentos-linux`.

**Imagem boa** [oficial]
- **Vários estágios:** compila num, copia só o resultado para o final. Menor e com menos o que atacar.
- Do que muda menos para o que muda mais, para aproveitar o cache.
- `.dockerignore` com `.git`, `target`, `.env`.
- Segredo de build com `--mount=type=secret`. `ARG`, `ENV` e `COPY` deixam rastro na imagem, mesmo apagando depois.
- Usuário sem privilégio, e sistema de arquivos só de leitura quando der.
- Um processo principal, que recebe `SIGTERM` e encerra direito. Use `ENTRYPOINT ["programa"]`, na forma de lista: na forma de
  texto, quem recebe o sinal é o shell.
- Sem `latest`. Fixe a versão, e o *digest* (`@sha256:...`) quando a repetição importa, com robô atualizando.

**Tags de imagem**

| Tag | Muda? | Use para |
|---|---|---|
| `sha-1a2b3c4` | Não deveria | Deploy e volta |
| `1.4.2` | Não deveria | Release |
| `1.4`, `1`, `main` | Sim | Conveniência |
| `latest` | Sim | Só exemplo de documentação |
| `@sha256:...` | **Impossível** | Produção exigente |

Qualquer tag de registro pode ser sobrescrita. Só o digest identifica o conteúdo.

**Compose em produção:** `restart: unless-stopped`, `healthcheck` de verdade, `depends_on` com `condition: service_healthy`,
limite de memória, rotação de log, `stop_grace_period`, volumes nomeados, porta em `127.0.0.1` quando há um proxy na
frente. Reiniciar sozinho não vale para contêiner *unhealthy*: o Docker puro só reinicia o que **saiu**.

**Kubernetes?** Só com várias máquinas, muitos serviços ou escala automática de fato. Ele troca problemas simples por outros
que pedem especialista.

## Configuração e segredos

O que muda entre ambientes sai do código e entra pelo ambiente. [artigo] Teste: dá para abrir o repositório hoje sem expor
nada?

- **Valide na partida.** Faltou ou está errado, não suba, e diga qual variável.
- Um `.env.example` completo, sem valores reais, mantido junto com o código.
- Ordem clara: padrão no código, arquivo, variável de ambiente.
- Segredo tem **dono, escopo mínimo, validade e receita de troca**. Trocar deve ser rotina, não emergência.
- Melhor que guardar segredo é não ter: credencial de vida curta por identidade ([OIDC](actions-integracoes.md#nuvem-sem-segredo-oidc)).
- Vazou? **Troque primeiro**, depois limpe. Apagar do histórico não desfaz a cópia de quem já viu.

## Backup e recuperação

| Termo | Pergunta |
|---|---|
| RPO | Quanto dado aceito perder? Define o intervalo do backup |
| RTO | Quanto tempo aceito ficar fora? Define como restaurar |

Estratégias, da mais barata à mais cara: backup e restauração (horas), chama-piloto (dezenas de minutos), reserva morna
(minutos), ativo-ativo (quase zero). [oficial]

- **3-2-1:** três cópias, em dois meios, uma fora de casa. Some uma que não possa ser apagada pela máquina de origem.
- Réplica **não é backup**: ela copia o `DELETE` errado na hora.
- Backup que falha em silêncio é o normal. Use um monitor que avisa quando o sinal **não** chega (*heartbeat*).
- Restaure de verdade, com periodicidade, e anote o tempo. Esse é o seu RTO real.
- Inclua o que não está no banco: segredos, chaves de assinatura, domínio, arquivos enviados.

Fontes deste capítulo: [bibliografia](bibliografia.md#infraestrutura).
