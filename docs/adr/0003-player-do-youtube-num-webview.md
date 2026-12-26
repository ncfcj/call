# 0003: O player do YouTube numa janela com WebView

Status: em teste (26/12/2026); vale se o protótipo de `.scratch/musica-na-sala/youtube.md` for aprovado

O app do Windows é nativo e sem WebView, para gastar pouca CPU, GPU e memória (decisão de 26/11/2026). O
YouTube só pode ser tocado pelo player oficial, que é uma página web: baixar ou separar o áudio vai contra os
termos dele, e foi o que fechou os bots de música do Discord.

O Call abre um WebView2 só para esse player, numa janela e numa thread próprias, e o fecha quando o vídeo sai da
fila. O resto da interface continua nativo. Usamos o `webview2-com`, e não o `wry`: precisamos de um `Referer` com
o identificador do app, e o `wry` traria uma camada para outros sistemas que não usamos.

**O custo:** alguns processos do Edge, com a memória deles, enquanto há um vídeo. Quem não usa o YouTube não
paga nada. O som do player não passa pela mistura da chamada, então o cancelamento de eco não o conhece.
