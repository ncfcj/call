# Clique fora do lugar ao trocar a resolução da tela

Status: ready-for-agent
Prioridade: alta
Tipo: bug

## O que foi reportado

Depois de trocar a resolução da tela com o app aberto, a área clicável dos campos de texto (inputs)
deixou de coincidir com a área visível: o clique pega num lugar diferente de onde o campo aparece.

## Suspeitas a conferir

- A escala (DPI) da janela muda com a resolução, e o iced segue usando a escala antiga para traduzir
  a posição do mouse, mas desenha com a nova (ou o contrário).
- Algum `scale_factor` ou tamanho de janela guardado no estado do app e não atualizado no evento de
  redimensionamento ou de troca de escala.
- Posições guardadas em pixels físicos onde se esperava lógicos (por exemplo, a posição dos menus do
  botão direito, `Point` vindo do cursor).
- O mesmo problema ao mover a janela para outro monitor com escala diferente.

## O que fazer

1. Reproduzir e registrar o passo a passo (resolução e escala antes e depois, monitor).
2. Achar a causa e corrigir na raiz, sem remendo por tela.
3. **Bateria de testes de resiliência** a mudanças de tela, com o app aberto, conferindo em cada caso
   que o clique cai onde o elemento aparece (campos de texto, botões, menus do botão direito,
   modais, barra de servidores, controles de voz):
   - trocar a resolução (maior e menor);
   - trocar a escala do Windows (100 %, 125 %, 150 %, 175 %);
   - mover a janela entre monitores de escalas diferentes;
   - maximizar, restaurar e redimensionar até o tamanho mínimo;
   - minimizar, trocar a resolução e restaurar;
   - abrir um menu ou modal, trocar a escala e clicar nele.
4. Corrigir os problemas que a bateria encontrar; o que ficar de fora vira issue própria.
5. O que der para cobrir em teste automatizado (por exemplo, a conversão da posição do cursor e das
   posições guardadas dos menus) ganha teste de unidade; o resto entra num
   `scripts/teste-desktop-resolucao.ps1`, com as perguntas de cada passo.

## Como conferir

- `scripts/teste-desktop-resolucao.ps1` passa em todos os passos, num monitor e, se houver, em dois
  com escalas diferentes.
- Testes de unidade das conversões que a correção mexer.

## Comments

- 03/12/2026 (usuário): escolhido como o próximo item depois da v0.14.0.
- 03/12/2026 (agente), primeira leitura, sem reproduzir ainda:
  - o app não guarda escala nem tamanho de janela; os menus usam a posição do `mouse_area`, já
    lógica.
  - O winit 0.30.13 liga o DPI por monitor (Per-Monitor V2), e o iced_winit 0.14.1 troca a escala
    no `ScaleFactorChanged` e refaz o layout no redesenho seguinte. As duas são as últimas versões
    publicadas.
  - Sem causa achada só lendo: o app agora registra no log a escala, o tamanho e a posição da
    janela e cada clique, e o `scripts/teste-desktop-resolucao.ps1` passa pela bateria e mostra o
    log no fim, para cruzar com as falhas.
