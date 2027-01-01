(() => {
  let cover, activeSince = 0, busy = false, previous = '';
  async function sample() {
    if (busy) return;
    if (document.hidden || !document.hasFocus()) { activeSince = 0; return; }
    const path = location.pathname;
    const now = performance.now();
    const seconds = activeSince && now - activeSince >= 14500 && now - activeSince <= 25000 && previous === path ? 15 : 0;
    previous = path;
    busy = true;
    try {
      const api = globalThis.browser || chrome;
      const result = await api.runtime.sendMessage({seconds});
      if (path !== location.pathname || !result?.enabled) {
        cover?.remove();
        activeSince = 0;
        return;
      }
      const rule = result.rules.filter(r => path.startsWith(r.path)).sort((a,b) => b.path.length-a.path.length)[0];
      activeSince = rule?.mode === 'skip' || rule?.mode === 'block' ? 0 : now;
      if (rule?.mode !== 'block') { cover?.remove(); return; }
      if (cover?.isConnected) return;
      cover = document.createElement('dialog');
      cover.style.cssText = 'position:fixed;inset:0;width:100vw;max-width:none;height:100vh;max-height:none;border:0;background:#142339;color:#f5f7fa;margin:0;padding:0;';
      const box = document.createElement('div');
      box.style.cssText='margin:38vh auto;text-align:center;font:20px Microsoft YaHei UI,sans-serif';
      box.textContent = '星屿  ·  当前网站已暂停';
      const button = document.createElement('button');
      button.textContent='先离开';
      button.style.cssText='display:block;margin:24px auto;padding:12px 32px;background:#bcdcff;border:none;border-radius:6px;color:#142339;font-size:16px';
      button.onclick=()=>history.length > 1 ? history.back() : location.replace('about:blank');
      box.append(button);
      cover.append(box);
      cover.oncancel = event => event.preventDefault();
      document.documentElement.append(cover);
      cover.showModal();
    } catch { cover?.remove(); activeSince = 0; }
    finally { busy = false; }
  }
  window.addEventListener('blur', () => {activeSince = 0;});
  window.addEventListener('focus', sample);
  setInterval(sample, 15000);
  sample();
})();
