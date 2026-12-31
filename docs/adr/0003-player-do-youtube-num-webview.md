# 0003: O player do YouTube numa janela com WebView

Status: aceito (30/12/2026), depois do teste do Nilton. Spec: `.scratch/musica-na-sala/youtube.md`

O app do Windows é nativo e sem WebView, para gastar pouca CPU, GPU e memória (decisão de 26/11/2026). O
YouTube só pode ser tocado pelo player oficial, que é uma página web: baixar ou separar o áudio vai contra os
termos dele, e foi o que fechou os bots de música do Discord.

O Call abre um WebView2 só para esse player, numa thread própria, e o fecha quando o vídeo sai da fila. A janela
dele é filha da do Call, presa no lugar que o painel Música reserva; até a 0.34.0, era uma janela separada. O resto da interface continua nativo. Usamos o `webview2-com`, e não o `wry`: precisamos de um `Referer` com
o identificador do app, e o `wry` traria uma camada para outros sistemas que não usamos.

**O custo:** alguns processos do Edge, com a memória deles, enquanto há um vídeo. Quem não usa o YouTube não
paga nada. O som do player não passa pela mistura da chamada, então o cancelamento de eco não o conhece. O Windows desenha a janela
filha por cima de tudo que o iced desenha: a interface precisa tirá-la da frente ao abrir um menu ou diálogo. Ela
também divide a fila de entrada com a janela do Call, então a thread dela nunca pode travar.
