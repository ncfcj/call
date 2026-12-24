# iOS: segurança, testes e distribuição

Princípios e modelo de ameaça: [comum/05-seguranca-e-privacidade.md](../comum/05-seguranca-e-privacidade.md).

## Guardar segredo

**Chaves (*Keychain*)**, com a classe certa:

| Classe | Quando se lê | Para |
|---|---|---|
| `WhenUnlocked` | aparelho aberto | segredo usado só com o app à vista |
| **`AfterFirstUnlock`** | depois do primeiro desbloqueio | token que o push precisa com a tela **bloqueada** |
| sufixo `ThisDeviceOnly` | não vai para backup nem outro aparelho | sessão, chave do aparelho |

- **As Chaves sobrevivem à desinstalação.** Na primeira abertura, apague o que achar. [prática]
- App e extensão: grupo de Chaves compartilhado.
- Arquivos: a proteção padrão é "até o primeiro desbloqueio" (classe C). [doc: I27] Conteúdo sensível pode subir para a completa, mas aí não abre com a tela bloqueada.
- **Secure Enclave**: só chave P-256, **criada lá dentro**; não importa chave pronta. [doc: I26] Ed25519 fica nas Chaves, cifrada por uma chave do Enclave se quiser.
- Face ID: prenda o segredo com `SecAccessControl`. Um `if autenticou` no código não protege nada.

## Portas de entrada

- *Universal Links* em vez de esquema próprio, para tudo que tem poder.
- Entrar em conta: `ASWebAuthenticationSession`, ou chaves de acesso (*passkeys*).
- Tudo que vem de link, extensão ou área de transferência é do atacante.
- **App Attest**: prova ao servidor que é o seu app. Verifique lá, adote aos poucos, e tenha caminho para quem não o suporta. [doc: I28]

## Privacidade

- Texto de uso para cada recurso; faltou, o app **é encerrado** ao pedir.
- **Manifesto de privacidade** (`PrivacyInfo.xcprivacy`): o que coleta e **por que usa** certas APIs, como data de arquivo, espaço em disco e `UserDefaults`. Vale para as bibliotecas também, e para
  o seu XCFramework em Rust. [doc: I29]
- Rastreamento entre apps pede permissão própria. Não rastreie, e não precisa dela.
- As etiquetas da loja têm de bater com o que o app faz.

## Revisão: o que derruba app de conversa

[doc: I30]

| Regra | Exige |
|---|---|
| **1.2** conteúdo de usuários | filtro, **denunciar**, **bloquear** e contato publicado |
| 2.1 completo | **conta de teste** funcionando e servidor no ar durante a revisão |
| 2.5.2 | nada de baixar código que muda funções |
| 2.5.4 | modo de fundo só para o que ele é |
| 3.1.1 | bem digital vende pela compra do sistema |
| 4.2 | mais do que um site embrulhado |
| 4.2.7 | controle remoto: regras próprias; o computador é da pessoa |
| 4.8 | entrou com rede social? Ofereça opção que respeite a privacidade |
| **5.1.1(v)** | cria conta no app, **apaga conta no app** |

Escreva nas notas da revisão o que não é óbvio: por que o microfone roda no fundo, como testar a chamada com duas contas.

## Testes

| Nível | Com |
|---|---|
| Regra | Swift Testing; no Rust, `cargo test` |
| Tela | prévias do Xcode e comparação de imagem |
| Fluxo | XCUITest, ou Maestro para os dois sistemas |
| Desempenho | `XCTMetric` em aparelho |

`xcrun simctl push booted <pacote> aviso.json` simula aviso; `xcrun simctl privacy booted reset all <pacote>` repete as permissões. Um app **morto pelo Xcode** não se comporta como um
encerrado pelo sistema: teste o fundo sem o depurador.

O simulador **não serve** para: câmera, push de chamada, CallKit de verdade, codec, áudio em tempo real, rede local, calor e memória.

## Distribuir

| Caminho | Quantos | Observação |
|---|---|---|
| Conta grátis | seus aparelhos, até 3 | expira em **7 dias** [doc: I34] |
| **TestFlight interno** | 100 da equipe | sem revisão [doc: I33] |
| **TestFlight externo** | 10 mil, por link | a primeira versão passa por revisão; cada uma vale **90 dias** [doc: I33, I45] |
| Ad hoc | 100 aparelhos por tipo, por ano | cadastrar cada um [prática] |
| App Store | todos | revisão a cada versão |
| App Store não listada | quem tem o link | pedido à Apple [prática] |
| Loja alternativa no Brasil | iOS 26.5 ou mais novo | abaixo |

A conta paga custa **99 dólares por ano**. [doc: I35] Não existe o equivalente de mandar um APK: para um grupo de amigos, o caminho é o TestFlight.

### Brasil

Pelo acordo com o CADE, lojas alternativas autorizadas pela Apple funcionam a partir do iOS 26.5, com **notarização** obrigatória. Baixar direto de um site, sem loja, não está descrito. Há
comissões para quem vende bem digital: 5% fora da App Store; dentro dela, 21% ou 10%, mais 5% se usar o pagamento da Apple. **App grátis, sem venda digital, não paga comissão.** [doc: I36]

### Assinar e enviar

- Deixe o Xcode gerenciar a assinatura; no CI, chave da API do App Store Connect em segredo do repositório.
- Guarde os `dSYM` de cada versão, **com os do Rust**. Sem eles, o relatório de quebra é ilegível.
- Liberação gradual em 7 dias, que se pausa. **Não há volta de versão**: a correção é outra versão, com revisão. Por isso, chave de desligar no servidor para tudo que é arriscado.
- Conte com a revisão no prazo: o normal é um dia ou dois, e a primeira demora mais. [prática]
