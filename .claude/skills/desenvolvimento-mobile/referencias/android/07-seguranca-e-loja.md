# Android: segurança, testes e distribuição

Princípios e modelo de ameaça: [comum/05-seguranca-e-privacidade.md](../comum/05-seguranca-e-privacidade.md).

## Guardar segredo

- **Keystore**: a chave nasce no hardware (TEE, ou StrongBox) e não sai. Você manda cifrar; não a lê. [doc: A34]
- Padrão: chave AES-GCM no Keystore, dado cifrado em arquivo. `EncryptedSharedPreferences` está desaconselhada: não use em código novo. [doc: A47]
- Fora da thread principal. StrongBox é bem mais lento, e quase nunca necessário.
- Chave pode sumir (troca de biometria, restauração, defeito de aparelho). Perdeu: apague o dado e peça para entrar de novo, sem quebrar.
- **Cópia de segurança leva seu arquivo para outro aparelho, onde a chave não existe.** Use `noBackupFilesDir` ou `dataExtractionRules`.

## Portas de entrada

- `exported="false"` em tudo que outro app não precisa chamar.
- Todo dado de `Intent` é do atacante: valide como se viesse da internet.
- *App Links* verificados (`assetlinks.json`), não esquema próprio, para link com poder (entrar, convite).
- `FileProvider` com caminhos mínimos, permissão por URI.
- `WebView`: sem `addJavascriptInterface` com conteúdo de fora. Para entrar em conta, Custom Tabs.
- Nome e tipo de arquivo recebido não são confiáveis: nome próprio, dentro da pasta do app.
- `FLAG_SECURE` só onde faz sentido: também impede a pessoa de tirar foto da tela.

## Play Integrity

Diz se o app e o aparelho são legítimos; quem decide é o **servidor**. Até 10 mil pedidos por dia, sem pedir mais. [doc: A35] App instalado fora da Play **nunca** vem como licenciado.
Use como sinal, não como porta: aparelho com sistema alternativo também é gente.

## Permissões

Peça na hora do uso, uma por vez, com motivo na tela. Negou duas vezes, o sistema não pergunta mais: mostre o caminho para as configurações e **continue funcionando**. Prefira o que
dispensa permissão: seletor de fotos, app de câmera, localização aproximada, seletor de contatos.

## Testes

| Nível | Com |
|---|---|
| Regra | JUnit na JVM; no Rust, `cargo test` |
| Tela | Robolectric com Compose na JVM: rápido, e fotografa a tela |
| Integração com o sistema | emulador, ou Gradle Managed Devices |
| Fluxo ponta a ponta | Maestro ou UI Automator |
| Desempenho | Macrobenchmark em aparelho real |

Comandos que simulam o pior dia:

```bash
adb shell am kill <pacote>                          # morte do processo, com o app no fundo
adb shell dumpsys deviceidle force-idle             # Doze; volte com: dumpsys deviceidle unforce
adb shell am set-standby-bucket <pacote> rare       # faixa de uso
adb shell am compat enable <REGRA> <pacote>         # regra de uma versão nova, sem subir o alvo
adb shell cmd thermalservice override-status 3      # calor; volte com: reset
adb shell settings put system font_scale 2.0        # fonte em 200%
```

Emulador não serve para: áudio em tempo real, câmera, codec de hardware, calor, bateria e gestão agressiva de fabricante.

## Distribuir

| | Play | Fora da Play (APK) |
|---|---|---|
| Formato | AAB, 25 dólares uma vez | APK assinado por você |
| Alvo mínimo | 36, desde 31/08/2026 [doc: A36] | sem exigência |
| Conta pessoal criada depois de 13/11/2023 | **12 testadores por 14 dias seguidos** antes de publicar [doc: A38] | não se aplica |
| Atualizar | sozinha, com liberação aos poucos | você constrói |
| Quem instala | todos, sem susto | precisa liberar a origem; o Play Protect pode avisar |
| Perfil de compilação | vale já na instalação | pode demorar |

### Verificação de desenvolvedor: fora da Play também muda

O Android passou a exigir que o app venha de **desenvolvedor verificado**, em aparelho com serviços do Google. No Brasil vale desde 30/09/2026 para as lojas participantes, e a
extensão a **toda origem, inclusive APK baixado**, começa em janeiro de 2027 e cresce ao longo dos meses. [doc: A37] Caminhos:

- **Conta completa** (*Full Distribution*): 25 dólares e identidade verificada, sem limite de aparelhos. Quem já está na Play cuida disso no Play Console. [doc: A48]
- **Conta limitada** (*Limited Distribution*): **grátis** e sem documento, para estudante e amador, até **50 aparelhos**. Pede verificação em duas etapas e perfil de pagamentos do Google. Cada aparelho é
  autorizado por código ou link; os outros não instalam nem atualizam. Só aceita nome de pacote que **nunca existiu** no Android. [doc: A49]
- "Fluxo avançado": a própria pessoa libera, uma vez, com espera de um dia. Desligou, as atualizações falham. [doc: A48]
- `adb install` continua funcionando, sem verificação. [doc: A48]

Quem distribui APK deve verificar a conta **antes**: o sintoma é a instalação falhar na mão da pessoa.

### Assinatura

A chave é a identidade do app: **perdeu, ninguém mais atualiza**. Guarde em dois lugares, fora do repositório. Trocar a chave de depuração pela definitiva obriga a desinstalar, então
troque cedo. Pela Play, ela guarda a chave final e você só a de envio; publicar também por fora exige pensar em qual assinatura cada canal usa.

### Atualizar por conta própria

`PackageInstaller` com `REQUEST_INSTALL_PACKAGES`. Baixe por HTTPS, confira o resumo **e** deixe o sistema comparar a assinatura. Android 12 ou mais novo pode dispensar a confirmação em
atualizações do próprio app, se ele tem `UPDATE_PACKAGES_WITHOUT_USER_ACTION` e alvo recente [prática, confira as condições na API]. Na Play, atualizar por fora é proibido.

### Vender

Bem digital vendido em app da Play segue a política de cobrança dela, que muda por país e mudou várias vezes: leia a regra vigente antes de desenhar a compra. App grátis não é afetado. [prática, confira]

### Antes de publicar

- [ ] R8 ligado e testado: classe usada por reflexão ou JNI some sem regra de manutenção.
- [ ] Mapeamento e símbolos nativos guardados **por versão**.
- [ ] `.so` alinhados em 16 KB, e só as arquiteturas necessárias (`arm64-v8a`; `x86_64` para emulador).
- [ ] Atualização por cima da versão anterior testada, com dados.
- [ ] Formulário de segurança dos dados condizente com as bibliotecas usadas.
