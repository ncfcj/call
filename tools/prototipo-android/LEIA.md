# Protótipo do Android (etapa 0)

App descartável que responde o que pode dar errado no Call para Android, antes de fazer qualquer
tela de verdade. A especificação é a `.scratch/app-android/spec.md`. Nada daqui entra no app final,
no workspace nem no CI.

O que ele faz: entra na sua conta, entra numa sala de voz, fala e ouve com a tela apagada, volta
sozinho quando a rede muda, troca quem cancela o eco, assiste à tela transmitida pelo PC e anota os
números num relatório.

O que ele **não** faz: chat, avisos, tocar ligação, câmera. Também não guarda a sessão: fechar o app
sai da conta.

## Instalar

1. Baixe o APK no celular e abra. O Android pede para permitir instalar por esse app; permita.
2. Se o Play Protect avisar que não conhece o app, escolha instalar mesmo assim.
3. Em aparelhos Samsung, o **Bloqueador automático** (Configurações > Segurança e privacidade) pode
   barrar a instalação. Desligue durante o teste e ligue de novo depois.

**Use uma conta diferente da que está aberta no PC.** Com a mesma, o celular tira o PC da sala. Se só
tiver uma, dá para testar com um amigo no PC e a sua conta no celular.

## O teste

Em cada passo, o que está em negrito é o que interessa. No fim, toque em **Sair da sala** e em
**Salvar relatório em Downloads**, e mande o arquivo `call-prototipo-….txt`. Ele não tem senha, login
nem nome de ninguém.

1. **Voz com a tela apagada (30 min).** Entre na sala, apague a tela e converse com alguém no PC.
   **A voz falhou, cortou ou parou em algum momento, de um lado ou do outro?**
2. **Troca de rede.** No meio da conversa, com alguém falando no PC, desligue o Wi-Fi do celular.
   Espere voltar pelos dados móveis e ligue o Wi-Fi de novo. **Voltou sozinho? Demorou?**
3. **Eco.** Sem fone no celular, com o som no alto-falante e alto, peça para quem está no PC falar.
   Faça isso com "Cancelar eco" em **do aparelho**, **do Call** e **nenhum**.
   **Quem está no PC se ouve de volta? Em qual a sua voz ficou melhor?**
4. **Fone.** Ligue e desligue um fone Bluetooth no meio da conversa. **O som mudou para ele e voltou?**
5. **Tela.** No PC, transmita em 1080p 60, 1440p 60 e 4K 60 (as que ele oferecer), 5 min cada, com
   movimento na tela. No celular, toque em "Assistir à tela". **Ficou fluido? O aparelho esquentou?**

## O que o relatório mostra

Uma linha a cada 10 s: o som que o microfone entregou e que a saída pediu; pacotes enviados, recebidos, perdidos e recuperados; bateria, corrente e calor
do aparelho; se o cancelador de eco do aparelho ligou; os quadros por segundo e o tempo de
decodificar. E os acontecimentos: rede que mudou, quanto a voz demorou a voltar, áudio reaberto.

## Montar

```sh
export ANDROID_HOME=… ANDROID_NDK_HOME=…   # NDK 29, build-tools e platform 36
cargo install cargo-ndk --locked
rustup target add aarch64-linux-android
./montar.sh                                # app/build/outputs/apk/release/app-release.apk
```

Os testes da parte nativa rodam no PC, com um Nexus de verdade em `127.0.0.1`:
`cd nativo && cargo test`.

No build de depuração, dá para entrar num Nexus local sem conta:
`adb shell am start -n br.com.callserver.prototipo/.TelaPrincipal --es url ws://10.0.2.2:7880/rtc --es token <jwt>`.
