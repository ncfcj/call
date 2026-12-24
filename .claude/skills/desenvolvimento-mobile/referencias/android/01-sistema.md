# Android: o sistema

Retrato de 24/12/2026: a versão atual é o **Android 17 (API 37)**. Os códigos A1, A2... estão na [bibliografia](../bibliografia.md).

## As camadas

| Camada | O que é | O que muda para você |
|---|---|---|
| Kernel Linux | processos, memória, drivers | cada app é um **usuário Linux** com pasta própria: é daí que vem o isolamento |
| HAL | contrato que o fabricante implementa para câmera, áudio, Bluetooth... | mesma API, comportamento diferente por aparelho [doc: A1] |
| Bibliotecas nativas e NDK | C/C++ e as APIs estáveis para código nativo | o Rust entra por aqui |
| ART | roda o código do app (DEX), compilando parte na instalação e parte em uso | perfil de compilação muda a velocidade da primeira abertura (06) |
| Framework | as APIs em Java e Kotlin | quase todas são chamadas a outro processo, por **Binder** |
| Serviços do Google | push, localização, integridade | **não fazem parte do Android**: faltam em parte dos aparelhos |

**Binder** é a comunicação entre processos. A fila de cada processo tem ~1 MB somando todas as transações: passar imagem por `Intent` ou estado salvo gigante
derruba com `TransactionTooLargeException`. Passe um identificador ou um URI. [doc: A46]

## Três números de versão, que não são a mesma coisa

| Campo | Significa | Como escolher |
|---|---|---|
| `minSdk` | o mais antigo em que instala | pelos seus usuários e pelas APIs de que precisa |
| `compileSdk` | as APIs que o compilador conhece | sempre a mais nova; não muda comportamento |
| `targetSdk` | "testei com as regras desta versão" | **liga regras novas**: suba com teste, uma por ano |

Subir o alvo é mudança de comportamento, não de número. O roteiro: leia "mudanças para apps com este alvo", ligue cada uma por `adb shell am compat enable`, teste, e só
então suba.

A **Play** exige alvo 36 para app novo e atualização desde 31/08/2026, e alvo 35 para o app continuar visível a quem tem Android mais novo. [doc: A36] Fora da Play não há
essa exigência, mas alvo velho perde a permissão automática de atualizar e, com o tempo, a de instalar.

## O que mudou no Android 17

**Para todos os apps**, qualquer alvo [doc: A10]:

- **Teto de memória por app**, conforme a RAM do aparelho. Passou, o processo morre; aparece em `ApplicationExitInfo` como `MemoryLimiter:AnonSwap` ou, a partir da
  17 QPR2, `REASON_MEMORY_LIMITER`.
- **Áudio em segundo plano restrito**: tocar, pedir foco ou mudar volume fora de um estado válido **falha em silêncio**.
- Código de SMS para outro app fica escondido por três horas.
- O teclado não volta sozinho depois de girar a tela.

**Com alvo 37** [doc: A9]:

- **`ACCESS_LOCAL_NETWORK`** é obrigatória para falar com a rede local, TCP e UDP, inclusive para receber. Sem ela, UDP dá `EPERM` e TCP estoura o tempo. [doc: A11]
- Tela grande (600 dp ou mais) ignora orientação travada e tamanho fixo, **sem saída**.
- Biblioteca nativa carregada por `System.load()` precisa estar em arquivo **só de leitura**.
- Transparência de certificados ligada por padrão; ECH nas bibliotecas que o suportam.
- Som em segundo plano exige serviço em primeiro plano com capacidade *enquanto em uso*.
- Reflexão que altera campo `static final` falha.

**Aviso para o Android 18:** `ACTION_SEND` e `ACTION_IMAGE_CAPTURE` deixam de dar acesso automático ao URI. Ponha a permissão no `Intent` desde já.

## Fabricantes

Samsung, Xiaomi, Motorola e outros mudam gestão de bateria, câmera, instalação e avisos. O que costuma morder:

- **Lista de apps "em suspensão"** fora do Doze padrão: atrasa push e mata serviço. Não há API para detectar; explique à pessoa, só quando o problema aparecer, e
  leve às configurações. O catálogo por marca é o https://dontkillmyapp.com.
- **Bloqueador automático da Samsung** impede instalar APK de fora da loja. [nosso]
- Permissão própria de "iniciar sozinho" em algumas marcas.

Regra: comportamento estranho num aparelho só? Reproduza num Pixel ou no emulador. Se lá funciona, é o fabricante; documente o desvio **com o modelo e a versão**.
