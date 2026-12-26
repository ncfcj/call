# 16. O visual do Call

Retrato de 26/12/2026, tirado do código (0.32.0) e das specs em `.scratch/`. **Confira antes de usar**: se divergir,
o repositório vale. Repositório público: nada de captura com dados de pessoas.

## Onde está cada coisa

| Assunto | Lugar |
|---|---|
| Cores do desktop e teste de contraste | `desktop/src/theme.rs` |
| Telas do desktop | `desktop/src/chat/`: `list.rs` (lista), `bar.rs` (barra de cima), `room.rs` (sala e tela assistida), `messages.rs` (conversa e membros), `people.rs` (amigos), `share.rs` (escolher o que transmitir). Configurações e diálogos em `chat.rs`; entrada em `main.rs` |
| Peças do desktop | `desktop/src/chat/pieces.rs`: `icon_button`, `action`, `avatar`, `page_header`, `switch_row`, `tip`, `scroll`, `menu_entry`, `dialog_card` |
| Ícones do desktop | `desktop/assets/*.svg`, do Lucide com traço 1,75 |
| Cores e tema do Android | `android/app/src/main/java/br/com/callserver/app/Theme.kt` |
| Peças do Android | `Parts.kt`: `Line`, `Avatar`, `GlyphButton`, `FillButton`, `Screen`, `Empty`, `Confirm` |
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
- **O visual do desktop** (25/12/2026): paleta Grafite e brasa, com o claro Névoa e brasa; Bricolage nos títulos e
  Atkinson no texto; lista única, com as salas antes dos canais; a chamada na barra de cima; pessoa em quadrado
  arredondado; "grupo" e "sala" na tela (no código seguem `Guild` e `Voice`).
- No Android, visual simples no início, com cada função bem-feita. Desde a 0.3.0, usa as cores, as fontes, os ícones
  e os nomes do desktop; o tema claro ou escuro segue o do celular.

## O que a pesquisa muda nas specs

1. **Paleta A:** o destaque e o perigo são quase a mesma cor. Correção pronta no [04](04-paletas.md).
2. **O claro da brasa:** a spec sugere o fundo creme da opção C com a brasa. Creme com terracota é o visual mais
   repetido de telas geradas (regra 65 do Hallmark). A "Névoa e brasa" usa um cinza quase neutro.
3. **Avatar quadrado:** a spec diz que o círculo é marca do Discord. Hoje ele usa círculo para pessoas e quadrado
   arredondado para servidores. Pessoa em quadrado ainda afasta; servidor em quadrado, não.
4. **Fonte variável não serve no app**: o iced acha o peso normal, mas o negrito cai na fonte do sistema (visto na
   tela em 26/12/2026). Embutimos um arquivo por peso, de 48 a 90 KB, gerado com o `fontTools`.
5. **Licença:** Bricolage, Space Grotesk e Fraunces são OFL, conferido. Plex e Source têm nome reservado, o que
   atrapalha o subconjunto.

## Limites conhecidos

- Os botões do desktop não recebem foco pelo teclado: limite do iced.
- O contraste das cores do desktop, nos dois temas, é conferido pelos testes de `theme.rs`.

## Ao mexer na interface do Call

1. Leia a spec da área. Muitas telas já têm uma.
2. Use as peças da tabela de cima.
3. Cor nova entra nos dois temas de `theme.rs` e, se o Android a usa, nos de `Theme.kt`.
4. Novidade visível entra no `CHANGELOG.md`; a do Android, no `android/CHANGELOG.md`.
5. Vocabulário na tela em português; os nomes no código seguem os de lá.
