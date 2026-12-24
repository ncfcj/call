# 16. O visual do Call

Retrato de 24/12/2026, tirado do código (0.29.0) e das specs em `.scratch/`. **Confira antes de usar**: se divergir,
o repositório vale. Repositório público: nada de captura com dados de pessoas.

## Onde está cada coisa

| Assunto | Lugar |
|---|---|
| Cores do desktop e teste de contraste | `desktop/src/theme.rs` |
| Telas do desktop | `desktop/src/chat.rs` (a maior parte), `main.rs`, `friends.rs`, `moderation.rs` |
| Peças do desktop | `heading`, `tip`, `labeled`, `avatar_sized`, `pill`, `one_line`, `field_style`, `menu_at`, em `chat.rs` |
| Ícones do desktop | `desktop/assets/*.svg` |
| Cores e tema do Android | `android/app/src/main/java/br/com/callserver/app/Theme.kt` |
| Peças do Android | `Parts.kt`: `Line`, `Avatar`, `GlyphButton`, `FillButton`, `Screen`, `Empty`, `Confirm` |
| Web | congelada; `web/style.css` |
| Direção visual | `.scratch/refatoracao-visual/spec.md` |
| Revisão dos canais | `.scratch/visual-dos-canais/spec.md` |
| Tema escolhido pela pessoa | `.scratch/aparencia/spec.md` |

## Decidido

- **Afastar-se ao máximo do visual do Discord**: tema, ordem das funções na tela e fontes (09/12/2026).
- Revisões de interface usam as regras públicas do Hallmark, adaptadas ([13](13-referencias-visuais.md)).
- Fontes livres (OFL), embutidas. Sem marca de outras empresas.
- Escala de espaço 4, 8, 12, 16, 24; de raio 4, 8, 12; de texto 11 a 18 (spec dos canais).
- Mensagens do chat usam a largura toda.
- Nada anima com o app parado.
- No Android, visual simples no início, com cada função bem-feita.

## Em aberto (escolha do Nilton; não decida sozinho)

| Escolha | Opções | Recomendação da spec |
|---|---|---|
| Tema | A grafite e brasa, B petróleo e lima, C papel | A, com um claro disponível |
| Ordem na tela | quatro colunas, abas, árvore com barra em cima, barra embaixo | árvore com barra em cima |
| Fontes | Bricolage e Atkinson; Space Grotesk e Plex; Fraunces e Source | Bricolage e Atkinson |
| Nomes | "servidor" ou "grupo"; "canal de voz" ou "sala" | grupo e sala |
| Voz antes do texto na lista | sim ou não | sim |

Até a escolha, **trabalhe com os tokens de hoje** e não espalhe valores novos. Mudança pequena não antecipa a
identidade.

## O que a pesquisa muda nas specs

1. **Paleta A:** o destaque e o perigo são quase a mesma cor. Correção pronta no [04](04-paletas.md).
2. **O claro da brasa:** a spec sugere o fundo creme da opção C com a brasa. Creme com terracota é o visual mais
   repetido de telas geradas (regra 65 do Hallmark). A "Névoa e brasa" usa um cinza quase neutro.
3. **Avatar quadrado:** a spec diz que o círculo é marca do Discord. Hoje ele usa círculo para pessoas e quadrado
   arredondado para servidores. Pessoa em quadrado ainda afasta; servidor em quadrado, não.
4. **Fonte variável funciona** no motor de texto do iced ([11](11-iced.md)): a spec supunha que não. Um arquivo de
   114 KB cobre todos os pesos da Atkinson.
5. **Licença:** Bricolage, Space Grotesk e Fraunces são OFL, conferido. Plex e Source têm nome reservado, o que
   atrapalha o subconjunto.

## Achados medidos no código de hoje

| Achado | Número | Onde |
|---|---|---|
| "Voz reconectando..." e "Seu áudio não sai": vermelho em 12 px | 4,08:1, pede 4,5 | `voice_panel`, `DANGER` sobre `PANEL_VOICE` |
| "Sem conexão. Tentando em..." no painel da pessoa | 4,11:1 | `DANGER` sobre `PANEL_USER` |
| Borda de foco do campo, sobre os fundos em volta | 2,74:1 no fundo do chat; 2,99:1 no cartão. Pede 3 | `field_style`, destaque `#5865f2` |
| O teste de contraste não cobre `DANGER` como texto | | `theme.rs`, `text_passes_on_every_surface` |
| Branco e preto soltos | mais de 40 usos | `chat.rs` |
| Dica sem atraso | aparece no instante em que o mouse passa | `tip` |
| Botões sem foco pelo teclado | limite do iced | todo o desktop |

São justamente os avisos que precisam ser lidos. Um vermelho mais claro só para **texto**, como o Android já tem
(`dangerText`, `#ff8a8c`), resolve os dois primeiros. Nada disso foi corrigido junto com esta skill.

O Android usa as mesmas cores do desktop, copiadas à mão nos dois arquivos: mudou um, mude o outro.

## Ao mexer na interface do Call

1. Leia a spec da área. Muitas telas já têm uma.
2. Use as peças da tabela de cima. O `chat.rs` já tem quase todas.
3. Mudou cor compartilhada? Desktop **e** Android.
4. Novidade visível entra no `CHANGELOG.md`.
5. Vocabulário na tela em português; os nomes no código seguem os de lá.
