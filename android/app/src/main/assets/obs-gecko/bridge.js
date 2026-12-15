// SPDX-License-Identifier: GPL-2.0-or-later
(() => {
  const port = browser.runtime.connectNative("obs_source");
  const page = window.wrappedJSObject;
  const send = (type, data) => port.postMessage({type, data});
  port.onMessage.addListener(msg => {
    switch (msg.type) {
      case "init":
        if (msg.api) {
          page.ObsBrowserHost = cloneInto({
            postMessage: text => { if (typeof text === "string" && text.length <= 128) send("query", text); }
          }, page, {cloneFunctions:true});
          page.eval(msg.api);
        }
        if (msg.audio) {
          page.ObsPageAudio = cloneInto({
            pcm: (data, rate, channels) => {
              if (typeof data === "string" && data.length <= 262144)
                port.postMessage({type:"pcm",data,rate:rate|0,channels:channels|0});
            }
          }, page, {cloneFunctions:true});
          page.eval(msg.audio);
        }
        break;
      case "reply":
        page.ObsBrowserHost?.onmessage?.(cloneInto({data:msg.data}, page));
        break;
      case "chat":
        const status = performance.getEntriesByType("navigation")[0]?.responseStatus;
        if (status === 429 || status >= 500) { send("retry", ""); break; }
        installChat({onMessage: data => send("chat",data), onStatus: data => send("status",data)});
        break;
      case "measure": {
        if (!document.body) break;
        const doc = document.querySelector("iframe[srcdoc]")?.contentDocument || document;
        const r = doc.createRange();
        r.selectNodeContents(doc.body);
        const b = r.getBoundingClientRect();
        send("size",JSON.stringify([Math.ceil(b.right),Math.ceil(b.bottom)]));
        break;
      }
      case "css": {
        const el = document.getElementById("obs-source-css") || document.createElement("style");
        el.id = "obs-source-css";
        el.textContent = msg.data;
        (document.head || document.documentElement).appendChild(el);
        break;
      }
      // Run source scripts only in the unprivileged page world.
      case "script": page.eval(msg.data); break;
    }
  });
})();
