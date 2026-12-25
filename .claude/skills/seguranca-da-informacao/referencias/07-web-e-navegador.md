# 07. Web e navegador

O navegador guarda a sessão da pessoa e obedece à página. Quem consegue rodar script na sua origem **é** a pessoa.

## XSS

1º lugar no CWE Top 25 de 2026. [norma: N2]

| Tipo | Caminho |
|---|---|
| Guardado | Nome, mensagem ou bio com script, servido a todos |
| Refletido | Parâmetro da URL devolvido na página |
| No DOM | O próprio JavaScript põe texto em `innerHTML` |

Defesas, em ordem: [norma: G9]

1. **Escape automático do framework.** Leptos, React e semelhantes escapam texto. O perigo está nas saídas de emergência:
   `inner_html`, `dangerouslySetInnerHTML`, `v-html`. Procure por elas.
2. Escape depende do **lugar**: texto, atributo, URL, CSS e JavaScript têm regras diferentes. Dado de fora nunca vai dentro de
   `<script>`, de `on*=` nem de `style`.
3. `href` e `src` só com `https:`. `javascript:` e `data:` executam.
4. **CSP** como segunda barreira.
5. `HttpOnly` impede ler o cookie, mas não impede agir como a pessoa enquanto a página está aberta.

### HTML escrito por usuário

Pedido clássico: perfil ou servidor personalizado. Do mais seguro ao menos:

1. **Não aceitar HTML.** Ofereça opções (cor, imagem, blocos) e gere a página você. Resolve quase todo pedido.
2. **Markdown** com HTML embutido **desligado**, e depois sanitizado do mesmo jeito.
3. **HTML com lista de permitidos**, por biblioteca mantida (`ammonia` no Rust, DOMPurify no navegador). Nunca expressão
   regular. Sanitize na **saída**, para a correção da biblioteca valer para o que já está guardado.
4. **Página isolada**: outro domínio registrado (não subdomínio), dentro de `<iframe sandbox>` **sem** `allow-same-origin`
   junto de `allow-scripts`, sem sessão nenhuma.

Mesmo sem script, HTML e CSS fazem estrago: formulário falso de senha, imagem que registra quem viu e quando, elemento por
cima da interface. Bloqueie `form`, `position: fixed`, `url()` externa e imagens de fora.

**App nativo que mostra HTML** com um navegador embutido junta os dois mundos: um XSS pode virar execução de código no PC. Foi
assim com o Discord em 2020. [incidente: I11] No iced não há navegador; esse é um motivo para continuar assim.

## CSP

Comece fechada e abra só o que faltar: [norma: G10]

```
default-src 'self'; script-src 'self'; object-src 'none'; base-uri 'none';
form-action 'self'; frame-ancestors 'none'; connect-src 'self'
```

- Script embutido: por hash ou `nonce` novo a cada resposta. `'unsafe-inline'` em script desliga a proteção.
- WebAssembly pede `'wasm-unsafe-eval'`, que é bem mais estreito que `'unsafe-eval'`.
- Lista de domínios de CDN é fraca: um deles sempre serve algo útil ao atacante.
- Teste com `Content-Security-Policy-Report-Only` antes de apertar uma página viva.

## CSRF

Outro site faz o navegador da vítima mandar um pedido **com o cookie dela**. Só existe se a autenticação vai sozinha; token
em `Authorization` não sofre disso.

Camadas: [norma: G7]

1. Nada muda com `GET`.
2. `SameSite=Lax` ou `Strict`, escrito no cookie. `Lax` ainda manda em navegação por `GET`.
3. No servidor, recusar método que muda estado se `Sec-Fetch-Site` for `cross-site`; sem esse cabeçalho, conferir `Origin`.
4. Token por formulário, se houver formulário clássico.

Cliente fora do navegador não manda `Origin` nem precisa: não carrega cookie alheio. Trate `Origin` **ausente** como "não é
navegador", e `Origin: null` como recusado.

## CORS

CORS **afrouxa** a regra do navegador; não protege o servidor. O pedido simples chega e executa, mesmo que a resposta não possa
ser lida.

- Lista exata de origens. Nunca devolver a `Origin` recebida junto com `Allow-Credentials: true`.
- Conferir por "termina com `exemplo.com`" aceita `malexemplo.com`.

## Cabeçalhos

| Cabeçalho | Valor | Para |
|---|---|---|
| `Strict-Transport-Security` | `max-age=31536000; includeSubDomains` | Nunca HTTP. Comece com prazo curto: é difícil voltar |
| `Content-Security-Policy` | acima | XSS, moldura |
| `X-Content-Type-Options` | `nosniff` | Não adivinhar tipo |
| `Referrer-Policy` | `no-referrer` ou `strict-origin-when-cross-origin` | Não vazar URL |
| `Permissions-Policy` | `camera=(), microphone=(), geolocation=()` no que não usa | Menos poder |
| `Cross-Origin-Resource-Policy` | `same-origin` | Recurso privado |
| `Cache-Control` | `no-store` em resposta com dado pessoal | Cache compartilhado |

Se há um proxy na frente, confira o cabeçalho **no resultado final**: `curl -sI https://seu.site`.

## Outros

- **Redirecionamento aberto:** `?next=` só com caminho interno. `//mal.com` e `/\mal.com` começam com barra e saem do site.
- **`target="_blank"`** com `rel="noopener"` (padrão nos navegadores atuais).
- **Script de terceiro** roda com todo o seu poder. Sirva você mesmo, ou trave com `integrity`.
- **Cache envenenado:** o que muda a resposta tem que estar na chave do cache ou em `Vary`.
- **Extensão do navegador** lê a página inteira. Não há defesa no site.

## Testar

- `<img src=x onerror=alert(1)>`, `"><svg onload=...>` e `javascript:` em **cada** campo que outra pessoa vê.
- Pedido com `Origin: https://malicioso.example` e com `Origin: null`: 403.
- CSP num avaliador, e depois na página real com o console aberto.
- ZAP em ambiente de teste ([13](13-revisar-e-testar.md)).

Fontes: G7, G9, G10, N1, N2, I11, L7.
