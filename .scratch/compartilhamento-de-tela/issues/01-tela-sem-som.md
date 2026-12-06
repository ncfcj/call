# Compartilhar a tela ou uma janela, e assistir à dos outros

Status: ready-for-human
Prioridade: baixa (18)
Depende de: nada. Vem antes da `chamada-de-video` (a ordem do backlog mudou em 05/12): a
publicação e a exibição de vídeo que a câmera vai reusar nascem aqui.

## O que fazer

- **Servidor:** o token do LiveKit passa a aceitar a fonte `screen_share`, além do microfone.
  Compatível: o app antigo continua igual.
- **Compartilhar** (desktop, na chamada de servidor e na privada):
  - um botão de tela ao lado do desligar, no painel de voz e na faixa da chamada privada;
  - ele abre um diálogo com as telas e as janelas abertas, pelo nome (as miniaturas ficam para a
    03), no estilo dos outros modais;
  - a captura é a do próprio SDK do LiveKit (`DesktopCapturer`, Windows Graphics Capture), sem
    captura própria. Uma tela por pessoa, publicada como `TrackSource::Screenshare`;
  - um perfil só por enquanto: até 1920x1080 e 15 quadros por segundo (os perfis ficam para a 03);
  - enquanto compartilha, o painel de voz mostra "Compartilhando a tela" e o botão vira Parar;
  - fechar a janela compartilhada para o compartilhamento sozinho; sair da voz também.
- **Assistir:**
  - quem compartilha ganha um selo "AO VIVO" na lista da voz (servidor) ou no bloco (privada);
  - clicar nele mostra a tela no meio do app, com um botão para parar de assistir;
  - só a tela assistida é baixada (`set_subscribed`); as outras ficam paradas no servidor.
- A web continua congelada: não vê nem compartilha.

## Como conferir

- Testes de unidade: o tamanho de envio (caber em 1920x1080 sem distorcer, sempre par).
- `scripts/teste-compartilhamento-de-tela.ps1`: compartilhar a tela inteira e uma janela; fechar a
  janela compartilhada e ver parar sozinho; outra pessoa assiste, para de assistir e volta; quem
  assiste entra no meio e vê a tela; sair da voz compartilhando.
- Regressão: `teste-desktop-voz.ps1` e `teste-desktop-chamada-privada.ps1`.

## Comments

### 05/12/2026 — implementado, v0.18.0

- Servidor: o token aceita `microphone` e `screen_share`.
- `desktop/src/screen.rs`: lista as fontes, captura numa thread (15 quadros/s, até 1920x1080,
  3 Mb/s, sem simulcast) e publica como `Screenshare`; a thread despublica ao parar ou quando a
  janela fecha. Quem assiste converte o I420 recebido em RGBA para uma `image::Handle`.
- Conferido nesta máquina, fora da sala: a captura da tela 4K chega, é reduzida para 1920x1080 e
  volta em RGBA válido. Com duas pessoas numa sala, falta o `scripts/teste-compartilhamento-de-tela.ps1`.
- Ficou de fora: miniaturas, perfis e atalho (03), som (02).

### 05/12/2026 — 2ª rodada, depois do primeiro teste

- Falhou no teste: fechar a janela compartilhada não parava (a captura de janela não avisa). Agora
  a thread confere o `IsWindow` uma vez por segundo.
- O flicker era do iced: imagem acima de 2 MB sobe para a GPU em segundo plano, e o widget não
  desenha nada até lá. O quadro novo só aparece depois do `image::allocate`; o anterior fica.
- Pedidos do teste: abas Telas e Janelas com miniaturas (da 03), som da janela (parte da 02),
  prévia da própria tela, botão de compartilhar verde e de parar vermelho, parar de assistir e
  tela cheia nos controles, sem a borda amarela (`GraphicsCaptureAccess` sem borda), "Assistir à
  transmissão" no menu do botão direito (de fora, entra no canal; o estado de voz ganhou `screen`),
  e a página do canal de voz como a da chamada privada, com o chat do próprio canal (o servidor
  passou a aceitar mensagens em canal de voz).
