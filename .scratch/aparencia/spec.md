# Aparência: cores e fontes do app, só para você

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: baixa (23; nem urgente nem importante) — só cosmético; depois das escolhas da refatoração visual (28)
Depende de: `refatoracao-visual` para os temas prontos e a lista de fontes (o estilo do nome, que
os outros veem, está em `.scratch/perfil/`)

## Objetivo

Cada pessoa ajusta o visual do próprio app, sem afetar ninguém:

- **Cores principais:** trocar por qualquer cor:
  - fundo;
  - superfícies (barra dos servidores, lista de canais e de membros, cartões);
  - texto;
  - cor de destaque (botões, seleção);
  - verde de "falando ou online";
  - vermelho de perigo.
- **Títulos e mensagens separados:** cada um com a sua fonte e a sua cor de texto.
  - **Títulos:** nome do servidor, cabeçalhos "CANAIS DE TEXTO", nome do canal aberto e título
    dos diálogos.
  - **Mensagens:** o texto das mensagens.
- **Prévia e volta ao padrão:** a mudança aparece na hora, há uma prévia, e um botão "Voltar ao
  padrão" desfaz tudo.

Edição numa aba nova "Aparência" das Configurações (engrenagem).

## Guardado só no computador

- Fica no `%APPDATA%\Call\config.txt` (`desktop/src/settings.rs`), junto do áudio e do PTT. Não
  vai para o servidor, então não segue a pessoa para outro computador. Isso é aceito nesta fase.
- Nada disto muda o que os outros veem. O nome de cada um continua com o estilo que **ele**
  escolheu no perfil.

## Escopo inicial

- **Desktop.** A web, congelada, fica de fora.
- **Paleta editável:**
  - as constantes de `desktop/src/theme.rs` (`SURFACE_DARK`, `SURFACE_CARD`, `SURFACE_HIGH`,
    `MUTED`, `ONLINE`, `DANGER`, `DANGER_BG`);
  - a `Palette` do iced (fundo, texto, destaque, sucesso, aviso, perigo).
  
  As constantes viram campos de uma struct `Theme` lida em tempo de execução.
- **Escolher a cor:** um seletor com campo `#rrggbb` e algumas sugestões prontas. Um seletor de
  roda ou quadrado fica para depois, se o iced não tiver um pronto.
- **Fonte de títulos e de mensagens:** da mesma lista fixa de fontes embutidas do perfil, mais
  "Padrão". Tamanho fica fora desta fase.
- **Temas prontos:** o escuro e o claro decididos na `refatoracao-visual`, como pontos de partida
  antes de ajustar.

## Fora do escopo

- Tamanho de fonte e zoom da interface.
- Importar ou exportar tema.
- Sincronizar entre computadores.
- Fonte do sistema escolhida por nome.
- Imagem de fundo.
- Transparência.

## Pontos de atenção

- **Legibilidade:** com qualquer cor livre, dá para deixar texto preto em fundo preto.
  - O editor mostra um aviso quando o contraste entre texto e fundo fica abaixo de 4.5:1 (WCAG AA).
  - O botão "Voltar ao padrão" fica sempre legível: cores fixas, fora do tema.
  - Assim ninguém fica preso num tema ilegível.
- **Arquivo de configuração mexido à mão:** uma cor inválida no `config.txt` volta ao padrão
  daquela cor, sem quebrar o app.
- **Onde as cores estão hoje:** as constantes do `theme.rs` aparecem espalhadas pelo `chat.rs` e
  pelo `main.rs`. Trocar por um tema em tempo de execução toca muitas linhas, mas é mecânico.
  Fazer numa issue só, antes da tela de edição.
- **Mesma lista de fontes:** perfil e aparência usam as mesmas fontes embutidas. Se a `perfil`
  vier depois, esta feature cria a lista, e o perfil reaproveita.

## Plano de testes

- **Unidade:**
  - gravar e ler o tema no `config.txt` devolve o mesmo tema;
  - cor inválida e campo ausente voltam ao padrão;
  - o cálculo de contraste bate com casos conhecidos (preto com branco dá 21:1; cores iguais dão
    1:1).
- **Script de `scripts/`:**
  - troca cada cor e as duas fontes, e confere na tela;
  - fecha e abre o app e confere que ficou;
  - confere que outra conta, em outro computador ou na web, não vê nada mudar;
  - "Voltar ao padrão" volta tudo.

## Issues (a quebrar depois da triagem)

1. Tema em tempo de execução: as constantes viram um `Theme` passado ao `view`, sem mudar nada na
   tela. O teste é ver o app igual a antes.
   A issue 01 da `visual-dos-canais` já junta as cores soltas do `chat.rs` em constantes do
   `theme.rs`; esta parte dali.
2. Gravar e ler o tema no `config.txt`, com os testes de unidade.
3. A aba Aparência: cores, fontes de títulos e mensagens, prévia, temas prontos, aviso de
   contraste e "Voltar ao padrão".
