# 10. Os princípios aplicados: casos do Call

Decisões reais deste repositório, com o princípio que ilustram. Servem de modelo e de aviso. Confira os
arquivos citados: o projeto continua mudando.

## 1. Trocar uma dependência central sem parar o app
**Princípio:** mudança paralela (06, seção 5) e porta de mão dupla (01, seção 1).

A troca do LiveKit pelo Nexus foi feita em versões pequenas, visíveis no `CHANGELOG.md`:

| Versão | Passo |
|---|---|
| 0.24.1 | O caminho novo existe, escondido atrás de uma linha no `config.txt` |
| 0.24.2 | Vira opção nas Configurações, com o antigo como padrão |
| 0.25.0 | O novo vira o padrão, e o antigo continua como opção |
| 0.26.0 | A câmera funciona pelos dois |
| 0.27.0 | O antigo sai do servidor, do app e da publicação |

- **Copie:** até a 0.26, cada passo foi publicado sozinho, e dava para voltar ao antigo nas Configurações. A
  fase de remoção aconteceu de verdade, em vez de deixar dois sistemas para sempre.
- **Repare:** a 0.27.0 tirou o antigo cinco dias depois de o novo virar padrão, e no mesmo PR entraram o
  codificador por hardware e a captura nova. A partir dali não havia volta, e as correções de vídeo travado e
  de perda vieram depois. Remova sozinho, e só depois de medir o empate.
- **Repare:** a câmera já estava em andamento quando a troca começou, e foi feita nos dois caminhos, um deles
  apagado logo em seguida. É o custo que a regra "nada de função nova até empatar" (06, seção 6) evita.

## 2. Esconder a biblioteca, e só ela
**Princípio:** cada módulo esconde uma decisão (03, seção 2).

A spec `.scratch/midia-propria/spec.md` decidiu que só um crate conhece a biblioteca WebRTC, e que nenhum
tipo dela sai dali, nem nos erros. As decisões de mídia ficam no código próprio. Ela também mandou o
protótipo passar duas bibliotecas pela mesma interface, para provar que a fronteira estava no lugar certo.

- **Copie:** a interface nasceu de uma troca plausível (biblioteca anterior à versão 1.0), e não de hábito.
- **Repare:** a spec compara opções, diz o ponto fraco da escolhida e marca palpite como **[palpite]**.

## 3. Estimativa na escala errada
**Princípio:** referência do mesmo tipo (08, seção 2).

A mesma spec, de 12/12/2026, estimou de 9 a 15 meses de trabalho focado de uma pessoa até trocar o
LiveKit **sem perder qualidade**, marcado como palpite. A versão sem LiveKit entrou na `main` em 21/12/2026, com trabalho de agentes.

- **Aprenda:** a escala de pessoas não serve para agentes. Use entregas recentes do próprio projeto.
- **Não conclua demais:** o empate de qualidade não foi medido, e "substituiu" não é "ficou tão bom quanto". Depois da troca vieram correções de
  vídeo travado, atraso e perda de pacotes (0.27.1 a 0.28.1). A própria spec avisava que o difícil era a
  rede ruim. Estime a estabilização à parte.

## 4. O bug consertado que não estava
**Princípio:** se você não consertou, não está consertado (07, seção 1); a causa explica todos os sintomas.

O som dos outros apps abaixava durante a chamada. Uma versão anunciou a correção, mas o teste tinha sido
feito **sozinho** no canal, e o problema aparecia com **outra pessoa** falando. A função usada servia para
proteger o próprio app, e não os outros. Está em `.scratch/desktop-ajustes/issues/14*`.

- **Aprenda:** reproduza no cenário de quem relatou. Leia o que a função do sistema promete.
- **Copie:** depois do segundo erro, a issue separou hipótese de fato, acrescentou diagnóstico no log e
  ficou em "esperando informação", em vez de receber uma terceira tentativa no escuro.
- **Repare:** a 0.23.2 levou a segunda correção mesmo sem ter resolvido para quem relatou, e a nota da versão
  afirmou a causa antes de ela estar confirmada.

## 5. A correção que não tinha chegado
**Princípio:** intervalo fixo aponta para temporizador; confira a versão em cada ponta (07, seção 2).

A chamada caía cerca de dois minutos depois do último evento. A regularidade levou à causa: um intermediário
no caminho fecha a conexão de sinalização que fica parada. O conserto teve duas partes, um aviso periódico no
servidor e a volta automática no app (`CHANGELOG.md`, 0.25.0). Dias depois, a queda continuava, e a correção
estava certa: a parte do servidor estava na `main`, mas ainda não tinha sido publicada.

- **Aprenda:** antes de corrigir de novo, confira qual versão está no ar em cada ponta.
- **Repare:** a volta automática reduz o estrago e também pode esconder a causa. O sucesso se mede por "nenhuma
  queda no log", e não por "voltou sozinho".

## 6. Medir antes de otimizar
**Princípio:** pare de pensar e olhe (07); meta com número (04, seção 8).

Para o atraso de mais de 1 s de quem assiste à tela, `.scratch/atraso-da-tela/spec.md` mediu a mediana, o
p95 e o pior caso em redes simuladas, antes de mudar código. Com perda, a mediana ficou em dezenas de milissegundos (pior
caso, 217 ms). Com a **banda no limite ou abaixo da taxa do vídeo**, passou de 1 segundo. A causa mais provável
passou a ser a fila cheia por mandar mais do que cabe, a confirmar numa chamada real.

- **Copie:** a tabela varia uma condição por vez e diz o que a medição **não** inclui.
- **Copie:** a primeira fatia foi mostrar o atraso no app, para que o resultado das outras fosse visível.

## 7. Tirar do servidor o trabalho perigoso
**Princípio:** interprete na borda (04, seção 4); desenho simples é desenho seguro (04, seção 9).

O ADR `docs/adr/0002-sons-pessoais-como-pcm-no-postgres.md`: o app decodifica o áudio escolhido e manda só
amostras. O servidor confere tamanho, paridade e silêncio, sem interpretar formato nenhum. Sumiu uma classe
inteira de ataques.

- **Copie:** o ADR faz a conta do crescimento (1.000 pessoas, cerca de 288 MB) e diz o que mudar antes
  disso. É o sinal de revisão do item D6.

## 8. Reaproveitar o modelo, e a regra no banco
**Princípio:** unificar conhecimento, e não texto (03, seção 7); quem garante o invariante (02, seção 5).

O ADR `docs/adr/0001-mensagens-privadas-em-canal-sem-servidor.md` trata a conversa privada como um canal sem
servidor, e ganha histórico, paginação e expurgo prontos. O preço está escrito: todo código que supõe um
servidor precisa tratar a ausência dele. A nota final troca o desenho da tabela para guardar os dois ids
ordenados, e assim uma chave única do banco garante uma conversa por par.

## 9. Testes que são testados
**Princípio:** mutação responde ao que a cobertura não responde (05, seção 5).

O CI roda teste de mutação nas linhas alteradas de cada PR, e nenhuma mutação pode sobreviver
(`docs/qualidade.md`). As exceções de segurança em dependências têm o motivo escrito ao lado.

- **Repare no limite:** o app desktop inteiro fica fora da mutação (`.cargo/mutants.toml`), mesmo na parte que
  não depende do Windows. Dois workflows testam pedaços dele no Windows, sem bloquear o merge. O resto depende
  do roteiro manual em `scripts/teste-*.ps1`, e o estado honesto é "espera o teste no Windows".
