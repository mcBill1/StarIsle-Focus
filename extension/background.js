const api = globalThis.browser || chrome;
const host = 'org.starisle.focus';

api.runtime.onMessage.addListener((request, sender, respond) => {
  if (!sender.tab || sender.tab.incognito || sender.frameId !== 0) return false;
  let url;
  try { url = new URL(sender.url); } catch { return false; }
  if (!['http:', 'https:'].includes(url.protocol)) return false;
  const msg = {domain: url.hostname, seconds: request.seconds === 15 ? 15 : 0};
  if (globalThis.browser) {
    browser.runtime.sendNativeMessage(host, msg).then(respond, () => respond(null));
  } else {
    chrome.runtime.sendNativeMessage(host, msg, result => respond(chrome.runtime.lastError ? null : result));
  }
  return true;
});
