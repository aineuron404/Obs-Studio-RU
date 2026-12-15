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
          try { page.eval(msg.api); } catch (_) { console.warn("OBS browser API unavailable"); }
        }
        if (msg.audio) {
          page.ObsPageAudio = cloneInto({
            pcm: (data, rate, channels) => {
              if (typeof data === "string" && data.length <= 262144)
                port.postMessage({type:"pcm",data,rate:rate|0,channels:channels|0});
            }
          }, page, {cloneFunctions:true});
          try { page.eval(msg.audio); } catch (_) { console.warn("OBS audio bridge unavailable"); }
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
        // Duplicate the rendered pixels, not the page or its audio graph.
        if (msg.data.includes("url(#obs-source-alpha)") && !document.getElementById("obs-source-alpha")) {
          const ns = "http://www.w3.org/2000/svg";
          const add = (parent, tag, attrs) => {
            const node = document.createElementNS(ns, tag);
            for (const [k,v] of Object.entries(attrs)) node.setAttribute(k, v);
            parent.appendChild(node);
            return node;
          };
          const svg = add(document.documentElement,"svg",{width:0,height:0,style:"position:absolute;pointer-events:none"});
          const f = add(svg,"filter",{id:"obs-source-alpha",x:0,y:0,width:1,height:2,
              primitiveUnits:"objectBoundingBox","color-interpolation-filters":"sRGB"});
          add(f,"feFlood",{"flood-color":"white",x:0,y:1,width:1,height:1,result:"white"});
          add(f,"feOffset",{in:"SourceGraphic",dx:0,dy:1,result:"copy"});
          const merge = add(f,"feMerge",{});
          for (const input of ["white","copy","SourceGraphic"]) add(merge,"feMergeNode",{in:input});
        }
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
