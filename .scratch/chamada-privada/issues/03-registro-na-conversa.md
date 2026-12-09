# O registro da chamada na conversa

Status: ready-for-agent
Prioridade: média (11; rápido, de passagem) — sobra pequena e pronta para o agente: a duração da chamada atendida
Depende de: 01 (a chamada no servidor) e 02 (a chamada no desktop).

## O que fazer

- **Mensagens de sistema na conversa privada**, criadas pelo servidor quando a chamada acaba:
  - "Chamada perdida de Fulano": sem resposta, recusada ou cancelada antes de atender;
  - "Chamada de Fulano, 12 min": atendida, com a duração.
- **Servidor:**
  - um tipo na mensagem (`text`, `call_missed` ou `call_ended`) e a duração, numa migration;
  - as mensagens de sistema vão pelo `MESSAGE_CREATE` de sempre aos dois;
  - contam para a ordem da lista de conversas (`last_message_id`);
  - não aceitam edição, e o expurgo de 30 dias vale igual.
- **proto:** o tipo com `#[serde(default)]` igual a `text`, para a web e um desktop antigo lerem
  a mensagem como texto comum. O `content` traz a frase pronta, como fallback.
- **Desktop:**
  - a mensagem de sistema aparece centralizada, com um ícone de telefone e sem o nome de autor;
  - a chamada perdida conta como não lida (o contador da 03 de `mensagens-privadas`), e a
    atendida não.

## Como conferir

- Integração: cada fim de chamada cria a mensagem certa, com a duração na atendida, e ela chega
  aos dois.
- proto: uma mensagem sem o campo do tipo lê como `text`.
- `scripts/teste-desktop-chamada-privada.ps1`: depois de recusar, cancelar, deixar desistir e
  desligar, a linha certa aparece na conversa, e a perdida conta como não lida.

## Comments

- 0.16.0 (PR da 02): feita a parte da chamada perdida. O servidor grava `kind = call_missed`
  (sem resposta, recusada ou cancelada), com quem ligou como autor e o `content` "Chamada perdida
  de Fulano", e manda o `MESSAGE_CREATE` aos dois; o proto tem `MessageKind` com
  `#[serde(default)]`; o desktop mostra a linha centralizada com o telefone vermelho e tirou o
  aviso do alto para quem recebeu. Falta: a atendida (`call_ended`) com a duração.
- 0.16.0, depois: a atendida também (`call_ended`, migration `20261208000000`), sem a duração; o
  desktop mostra "Chamada finalizada com Fulano" com o telefone deitado verde, ela não conta
  como não lida, e o aviso "A chamada terminou" saiu. Falta só a duração.
