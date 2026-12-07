# Cancelamento de ruído no microfone, no estilo do Krisp

Status: ready-for-human
Prioridade: média (12) — ganho grande, mas mexe no patch do WebRTC e a solução ainda está em discussão
Depende de: nada. Mexe no patch do `vendor/webrtc-sys`, como a porta do microfone.

## Objetivo

Tirar do microfone tudo o que não é a voz de quem fala, antes de o áudio sair para a chamada:

- teclado e mouse;
- ventilador e ar-condicionado;
- cachorro latindo, obra, trânsito e louça;
- eco de sala;
- idealmente, vozes de fundo (outra pessoa conversando atrás).

O WebRTC já tem uma supressão de ruído clássica. Ela tira bem o ruído **constante** (chiado,
ventilador), mas deixa passar ruído **repentino**, como teclado, latido e batida. O Krisp e os
parecidos usam uma rede neural treinada para separar voz de "todo o resto", e é isso que se quer
aqui.

- **Opção nas Configurações, aba Áudio, "Cancelamento de ruído":**
  - Desligado;
  - Padrão (o do WebRTC);
  - Avançado (a rede neural).
- **Padrão de fábrica:** a decidir. Ver "Comments".
- **Só no microfone de quem liga:** cada pessoa limpa o próprio áudio, e os outros recebem a voz já
  limpa. Limpar o áudio que chega dos outros fica fora (ver "Fora do escopo").
- **Ao vivo:** trocar a opção no meio da chamada vale na hora, sem reconectar.

## Onde entra no áudio

O microfone passa hoje pelo ADM da plataforma e pelo processamento do WebRTC (APM), e só depois
vai para o LiveKit:

```
microfone → [porta do mudo] → APM (eco → ruído → ganho) → codificador Opus → LiveKit
```

**O lugar certo para a rede neural é depois do cancelamento de eco:** com o eco já tirado e antes
do Opus. Se a rede rodar antes do APM, ela mexe no sinal que o cancelamento de eco usa para se
achar, e o eco piora.

O WebRTC tem um gancho para isso: um `CustomProcessing` de pós-captura, passado ao
`AudioProcessingBuilder` (`SetCapturePostProcessing`). Ele recebe cada quadro de 10 ms já
processado, na thread de áudio. O patch do `vendor/webrtc-sys` passa a montar o APM com esse
gancho e expõe ao Rust uma função para ligar e desligar o filtro, como o `set_capture_gated` da
porta do mudo.

Com o "Avançado" ligado, a supressão clássica do APM fica desligada, para os dois não brigarem
(o efeito somado soa metálico). O cancelamento de eco e o ganho automático continuam.

## Escopo inicial

- **A opção nas Configurações,** salva no `settings` do desktop.
- **O patch no vendor:** o gancho de pós-captura e as funções para ligar, desligar e escolher o
  modo, num `.patch` novo, documentado no `vendor/README.md`.
- **O filtro escolhido** (ver "Comments") rodando no gancho:
  - sem alocar memória;
  - sem trava disputada;
  - sem log na thread de áudio.
- **Um indicador de carga:** se o filtro começar a atrasar a thread de áudio, por exemplo num
  computador fraco, o app volta sozinho para "Padrão" e avisa. Um áudio picotado para todos é
  pior que um ruído de teclado.
- **"Testar microfone"** nas Configurações: grava 5 s e toca de volta, com e sem o filtro, para a
  pessoa ouvir a diferença. Sem isso, não há como saber se funcionou.

## Fora do escopo

- **Limpar o áudio que chega dos outros** (o "cancelamento de ruído de entrada" do Krisp). É útil
  quando o outro não tem filtro, mas custa um filtro por participante.
- **Isolar só a voz de quem fala,** tirando as vozes de fundo de outras pessoas. Pede um modelo
  maior. Fica anotado para quando o Avançado estiver medido.
- **Na web,** que está congelada. O navegador tem o próprio `noiseSuppression`.
- **Treinar um modelo próprio.**

## Pontos de atenção

- **CPU:** é a feature de áudio mais cara até agora. A referência da 4e é de 0,26% de CPU numa
  chamada. Uma rede neural rodando 100 vezes por segundo custa bem mais. As estimativas estão nos
  Comments, e **a medição decide**.
- **Latência:** alguns modelos olham um pouco "para a frente" no áudio (lookahead) e somam atraso
  à chamada. Mais de 20 ms já começa a ser notado numa conversa.
- **Tamanho do instalador:** os modelos mais fortes pesam de 2 a 20 MB. Hoje o instalador tem
  poucos MB.
- **Qualidade com música e voz cantada:** os filtros tratam música como ruído. Quem quiser tocar
  um instrumento na chamada precisa poder desligar a opção, e ela existe.
- **Clipes de áudio:** a tomada do microfone da spec de clipes pega o áudio antes do APM, então
  antes deste filtro. Se as duas existirem, a voz no clipe sai com ruído. Anotado nas duas specs.
- **Licença:** o filtro precisa ter licença compatível com distribuição (BSD, MIT ou Apache), ou um
  contrato pago (Krisp).

## Plano de testes

- **Unidade:** o filtro processa um quadro de silêncio, um de voz e um de ruído branco sem
  `NaN`, sem estourar e no tempo de um quadro.
- **Qualidade, com arquivos fixos:** um conjunto pequeno de gravações (voz limpa, voz com teclado,
  voz com ventilador e voz com latido), passadas pelo filtro fora da chamada.
  - Medir a relação sinal-ruído antes e depois, e anotar na issue.
  - Ouvir e comparar os três modos.
- **Medição:** `scripts/medir.ps1`, cenário "chamada", nos três modos. O resultado decide o padrão
  de fábrica e se o Avançado é liberado.
- **Script `scripts/teste-desktop-ruido.ps1`:**
  - duas contas na chamada; a ana digita perto do microfone e liga um vídeo com barulho;
  - a bia ouve com Desligado, com Padrão e com Avançado, trocando no meio da chamada sem
    reconectar;
  - o "Testar microfone" toca a gravação com e sem o filtro;
  - com a CPU forçada, por exemplo com outro programa pesado, o app volta para "Padrão" e avisa.

## Issues (a quebrar depois da triagem)

1. **Investigação:** confirmar como o APM está configurado hoje no LiveKit Rust (a supressão
   clássica está ligada?) e se o gancho de pós-captura funciona com o áudio da plataforma. Medir
   os candidatos dos Comments com gravações fixas, fora da chamada. O resultado escolhe a solução.
2. **Vendor e desktop:** o gancho, a opção com os três modos, a troca ao vivo e a volta automática
   para "Padrão".
3. **Desktop:** o "Testar microfone".

## Comments

### Discussão: possíveis soluções (para decidir na triagem)

Cinco caminhos. Os números de CPU são **estimativas de ordem de grandeza** e precisam ser medidos
na issue 1 antes de qualquer decisão.

| Solução | O que é | Qualidade | CPU estimada (1 núcleo) | Latência a mais | Peso | Licença e custo |
| --- | --- | --- | --- | --- | --- | --- |
| **A. Só o WebRTC** (o "Padrão") | A supressão clássica do APM, que provavelmente já roda | Boa para ruído constante; fraca para teclado e latido | Quase zero | 0 | 0 | Já incluída |
| **B. RNNoise** (crate `nnnoiseless`) | Rede neural pequena da Xiph, com porte em Rust puro; trabalha a 48 kHz em quadros de 480 amostras, exatamente os 10 ms do WebRTC | Bem melhor que A em ruído repentino; não tira vozes de fundo | ~1 a 3% | ~10 ms | < 1 MB, o modelo vem no crate | BSD-3, grátis |
| **C. DeepFilterNet** (crate `deep_filter`) | Modelo mais moderno, feito em Rust, que roda pelo `tract` | Próxima do Krisp em ruído; ainda não isola vozes de fundo | ~5 a 15% | ~20 a 40 ms | ~5 a 10 MB | MIT ou Apache-2.0, grátis |
| **D. Krisp SDK** | O próprio Krisp, um SDK em C++ licenciado | A referência, e tira vozes de fundo | ~2 a 5% (otimizado) | ~15 a 30 ms | ~10 a 20 MB | Contrato pago com a Krisp; preço por uso ou por usuário |
| **E. Krisp pelo LiveKit** | O "enhanced noise cancellation" do LiveKit Cloud, que é o Krisp | Igual a D | Igual a D | Igual a D | Igual a D | Só no LiveKit Cloud, em plano pago; **a verificar se existe para o SDK Rust**, porque hoje o filtro é oferecido para outros SDKs |

Há ainda uma via que não precisa de código: o **Windows 11 tem o "Voice Clarity"**, um efeito de
sistema que algumas máquinas aplicam ao microfone em apps de comunicação. Não dá para depender
dele, porque não existe em toda máquina nem em todo Windows. Mas vale checar na issue 1 se ele já
age sobre o Call, para não somar dois filtros.

**Recomendação inicial, a confirmar com a medição:**

1. **Começar pela B (RNNoise),** como "Avançado":
   - é pequena, grátis e em Rust puro;
   - o formato bate com o do WebRTC sem reamostrar;
   - deve caber no orçamento de CPU.
   
   É o que vários apps de código aberto usam (o OBS, por exemplo, oferece o RNNoise).
   O RNNoise também dá a probabilidade de voz de cada quadro. A spec do limiar do microfone
   (`.scratch/limiar-do-microfone/spec.md`) pode usar isso para um modo "Automático (por voz)".
2. **Medir a C (DeepFilterNet) na mesma issue.** Se a CPU e a latência couberem, ela entra como
   um quarto modo, "Máximo", ou substitui a B. A diferença de qualidade é audível.
3. **D e E só se B e C não bastarem.** Têm custo recorrente, dependência de fornecedor e, no caso
   da E, amarram o Call ao LiveKit Cloud.

**Perguntas para o dono do produto:**

- **Padrão de fábrica:** o Discord vem com o Krisp ligado. Aqui, ligar o "Avançado" por padrão
  faz todo mundo pagar a CPU, e o ganho é para quem ouve. A proposta é ligar por padrão se a
  medição der menos de 2% de CPU; senão, deixar o "Padrão".
- **Krisp:** existe orçamento ou interesse em um contrato com a Krisp, ou fica só código aberto?
- **LiveKit:** o servidor já conversa com o LiveKit Cloud (ver o teste
  `livekit_cloud_may_redirect_to_a_regional_host`). A opção E existe em tese. Falta saber se o
  plano contratado inclui o filtro e se ele chega ao SDK Rust.
- **Vozes de fundo:** isolar só a voz de quem fala é obrigatório para considerar a feature "no
  estilo do Krisp"? Se for, só a D (ou a E) resolve hoje.
