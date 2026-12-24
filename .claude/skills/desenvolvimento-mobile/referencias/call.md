# O Call no celular

Retrato do código em 24/12/2026. Confira antes de se apoiar: isto envelhece. A spec é `.scratch/app-android/spec.md`.

## O que existe

| Parte | Onde | Observação |
|---|---|---|
| Tela Android | `android/`, Compose | `br.com.callserver.app`, mínimo 29, alvo 36 |
| Núcleo | `crates/mobile`, Rust com UniFFI | estado, regras e conexão; Kotlin lê retratos e manda ações |
| Ponte | `Store.kt` | o núcleo avisa que mudou; o Kotlin relê **fora** da principal |
| Segredo | `Vault.kt` | AES-GCM com chave do Keystore, arquivo trocado de forma atômica, em `noBackupFilesDir` |
| Vida do app | `CallApplication.kt` | fecha a conexão no fundo, reabre à vista, avisa troca de rede |
| Esteira | `android.yml` | Robolectric, lint e APK; não bloqueia o merge |
| Protótipo de mídia | `tools/prototipo-android/` | mede voz e tela em aparelho real |

É o desenho "núcleo em Rust, tela nativa" do capítulo [comum/06](comum/06-tecnologia.md). Ainda **não** há push, voz, vídeo nem app de iPhone, que está fora do escopo da spec atual.

## Regras do projeto que decidem

- **A chamada só cai** se a pessoa sair, fechar o app ou ficar sem internet. No celular, isso obriga: serviço em primeiro plano, integração de telefonia do sistema, troca de rede sem derrubar.
- Ninguém é deslogado sem pedir. A chave do Keystore pode sumir: o caminho de volta precisa ser claro.
- Aberto na spec: arrastar dos recentes mantém a chamada? O que o sistema permite está no [android/02](android/02-ciclo-e-segundo-plano.md).
- Aparelho de teste: Galaxy S23 Ultra. É topo de linha, então **não prova desempenho** no resto do grupo.

## Antes de cada etapa

| Etapa | Capítulos | O risco maior |
|---|---|---|
| Push | [comum/02](comum/02-energia-e-rede.md), [android/04](android/04-chamada-push-e-rede.md) | push alto que não vira aviso é rebaixado; mensagem lida em outro aparelho precisa sumir |
| Voz | [android/02](android/02-ciclo-e-segundo-plano.md), [03](android/03-hardware.md), [04](android/04-chamada-push-e-rede.md) | microfone com a tela apagada; eco; troca de fone; dois caminhos de áudio brigando com o Core-Telecom |
| Assistir à tela | [android/03](android/03-hardware.md), [06](android/06-desempenho.md) | resolução acima do que o decodificador sustenta; calor; decodificar com a tela apagada |
| Câmera | [android/03](android/03-hardware.md) | rotação; 1080p com calor |
| Tela do celular | [android/03](android/03-hardware.md) | consentimento a cada vez; bloquear encerra |

## Pontos a verificar (hipóteses, sem medição, salvo o 3)

1. **Verificação de desenvolvedor.** O APK sai pelo GitHub, fora de loja. A exigência para toda origem começa em janeiro de 2027. [doc: A37] A conta limitada, grátis, para estudante e
   amador, cobre 50 aparelhos, mas exige nome de pacote inédito [doc: A49]: vale resolver **antes** de distribuir a mais gente.
2. **Rede de casa e alvo 37.** O alvo 36 é escolha consciente. Antes de subir, siga o plano do [android/04](android/04-chamada-push-e-rede.md).
3. **Páginas de 16 KB: já conferido.** No APK de teste de 23/12/2026, os três `.so` (o nosso, o do JNA e o do Compose) estão alinhados, no arquivo e no pacote. Repita ao trocar de biblioteca nativa.
4. **Primeira abertura.** Instalado fora da Play, o perfil de base pode demorar a valer. Meça antes e depois de `adb shell cmd package compile -m speed-profile -f <pacote>`.
5. **Teto de memória do Android 17** com tela em alta resolução: meça em aparelho com pouca RAM.
6. **Ferramentas defasadas**: o plugin do Android e o conjunto do Compose estão atrás das versões estáveis de hoje. Atualize numa tarefa própria.

## Se um dia houver iPhone

O núcleo em `crates/mobile` é o que permite isso sem reescrever regra. O que seria novo:

- Tela em SwiftUI; pacote XCFramework do núcleo; runner macOS, que é grátis em repositório público. [doc: C10]
- Conta paga da Apple, e TestFlight como distribuição.
- PushKit com LiveCommunicationKit, desde o primeiro dia da voz.
- Permissão de rede local para quem usa na mesma casa do servidor.
- Para a App Store: denunciar, bloquear, filtro e **apagar a conta dentro do app**. [doc: I30] Isso é trabalho de servidor também.
- Mac e iPhone de verdade para áudio e vídeo.

Para não fechar a porta hoje: nada de regra em Kotlin, nada de tipo do Android na interface do núcleo, e nenhum contrato do servidor que suponha FCM.
