// Temporário: por que o player recusa o vídeo nesta máquina? O mesmo vídeo no Edge comum.
const { chromium } = require('playwright-core');
const html = `<meta name="referrer" content="strict-origin-when-cross-origin"><div id="p"></div><script>
window.log=[];function onYouTubeIframeAPIReady(){window.pl=new YT.Player('p',{width:640,height:360,videoId:new URLSearchParams(location.search).get('v'),
playerVars:{origin:location.origin},events:{onReady:()=>pl.playVideo(),onStateChange:e=>log.push('state '+e.data),onError:e=>log.push('error '+e.data)}})}
</script><script src="https://www.youtube.com/iframe_api"></script>`;
(async () => {
  const b = await chromium.launch({ channel: 'msedge', args: ['--autoplay-policy=no-user-gesture-required'] });
  for (const origin of ['https://app.call.desktop', 'https://example.com'])
    for (const v of ['M7lc1UVf-VE', 'jNQXAC9IVRw', 'aqz-KE-bpKQ']) {
      const p = await b.newPage();
      await p.route(origin + '/**', r => r.fulfill({ contentType: 'text/html', body: html }));
      await p.goto(origin + '/?v=' + v);
      await p.waitForTimeout(12000);
      const f = p.frames().find(f => f.url().includes('youtube.com/embed'));
      const text = f ? await f.evaluate(() => (document.querySelector('.ytp-error') || document.body).innerText.slice(0, 300)) : 'sem quadro';
      console.log('CONTROLE', origin, v, JSON.stringify(await p.evaluate(() => log)), JSON.stringify(text));
      await p.close();
    }
  await b.close();
})();
