const BRIDGE_URL = "http://127.0.0.1:47890";

let lastHelloAt = 0;

function detectBrowserName() {
  const ua = (navigator.userAgent || "").toLowerCase();
  if (ua.includes("edg/")) return "Microsoft Edge";
  if (ua.includes("opr/") || ua.includes("opera")) return "Opera";
  if (ua.includes("vivaldi")) return "Vivaldi";
  if (ua.includes("brave")) return "Brave";
  if (ua.includes("chrome/")) return "Google Chrome";
  return "Browser";
}

function sendHello(force = false) {
  const now = Date.now();
  if (!force && now - lastHelloAt < 15000) return;
  lastHelloAt = now;
  const version = chrome.runtime.getManifest?.().version || "2.0.0";
  fetch(`${BRIDGE_URL}/api/ext-hello`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ browser: detectBrowserName(), version })
  }).catch(() => {});
}

sendHello(true);

const tabStreams = new Map();

const MEDIA_EXT_RE = /\.(m3u8|mpd|mp4|mkv|webm|mp3|m4a|aac|flac|ogg)(\?|#|$)/i;
const IGNORE_RE = /(doubleclick|googlesyndication|google-analytics|analytics|pixel|beacon|telemetry|adservice|pagead|favicon|thumb|sprite|preview\.mp4|\.ts(\?|$)|\.m4s(\?|$)|googlevideo\.com\/videoplayback)/i;

chrome.runtime.onInstalled.addListener(() => {
  sendHello(true);
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "fastdm-download",
      title: "Download with AD-DM",
      contexts: ["link", "video", "audio", "page"]
    });
    chrome.contextMenus.create({
      id: "fastdm-batch",
      title: "Queue selected links in AD-DM",
      contexts: ["selection"]
    });
    chrome.contextMenus.create({
      id: "fastdm-mp3",
      title: "Download Audio (MP3) with AD-DM",
      contexts: ["link", "video", "audio", "page"]
    });
  });
});

chrome.runtime.onStartup.addListener(() => {
  sendHello(true);
});

chrome.tabs.onActivated.addListener(() => {
  sendHello(false);
});

function classifyStream(url, contentType = "") {
  const ct = (contentType || "").toLowerCase();
  const low = url.toLowerCase();
  if (low.includes(".m3u8") || ct.includes("mpegurl")) return { kind: "HLS", label: "HLS Stream (.m3u8)" };
  if (low.includes(".mpd") || ct.includes("dash+xml")) return { kind: "DASH", label: "DASH Stream (.mpd)" };
  if (low.includes(".mp3") || ct.includes("audio/mpeg")) return { kind: "AUDIO", label: "Audio (.mp3)" };
  if (low.includes(".m4a") || low.includes(".aac") || low.includes(".flac") || low.includes(".ogg") || ct.startsWith("audio/")) {
    return { kind: "AUDIO", label: "Audio Stream" };
  }
  if (low.includes(".mp4") || low.includes(".mkv") || low.includes(".webm") || ct.startsWith("video/")) {
    return { kind: "VIDEO", label: "Video File (.mp4)" };
  }
  return null;
}

function streamDedupeKey(url) {
  try {
    const u = new URL(url);
    return u.origin + u.pathname.replace(/\/[^/]*\.(m3u8|mpd)$/i, "");
  } catch {
    return url;
  }
}

function recordStream(tabId, url, contentType, initiator) {
  if (tabId < 0 || !url || !url.startsWith("http") || IGNORE_RE.test(url)) return;
  const info = classifyStream(url, contentType);
  if (!info) return;

  if (!tabStreams.has(tabId)) tabStreams.set(tabId, new Map());
  const map = tabStreams.get(tabId);
  const key = streamDedupeKey(url);
  if (map.has(key)) return;

  if (map.size >= 3) {
    const oldestKey = map.keys().next().value;
    map.delete(oldestKey);
  }

  map.set(key, {
    url,
    kind: info.kind,
    label: info.label,
    referer: initiator || ""
  });

  chrome.tabs.sendMessage(tabId, {
    type: "FASTDM_STREAMS_UPDATED",
    streams: Array.from(map.values()).reverse()
  }).catch(() => {});
}

chrome.webRequest.onBeforeRequest.addListener(
  (details) => {
    if (details.tabId < 0) return;
    if (MEDIA_EXT_RE.test(details.url)) {
      recordStream(details.tabId, details.url, "", details.initiator || details.documentUrl || "");
    }
  },
  { urls: ["<all_urls>"] }
);

chrome.webRequest.onHeadersReceived.addListener(
  (details) => {
    if (details.tabId < 0 || !details.responseHeaders) return;
    const ctHeader = details.responseHeaders.find((h) => h.name.toLowerCase() === "content-type");
    if (!ctHeader || !ctHeader.value) return;
    const ct = ctHeader.value.toLowerCase();
    if (
      ct.startsWith("video/") ||
      ct.startsWith("audio/") ||
      ct.includes("mpegurl") ||
      ct.includes("dash+xml")
    ) {
      recordStream(details.tabId, details.url, ct, details.initiator || details.documentUrl || "");
    }
  },
  { urls: ["<all_urls>"] },
  ["responseHeaders"]
);

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.url) {
    tabStreams.delete(tabId);
  }
});

chrome.tabs.onRemoved.addListener((tabId) => {
  tabStreams.delete(tabId);
});

async function sendToAdDm(payload) {
  try {
    const res = await fetch(`${BRIDGE_URL}/download`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload)
    });
    if (!res.ok) return { ok: false, error: `HTTP ${res.status}` };
    return { ok: true };
  } catch (err) {
    return { ok: false, error: "AD-DM app is not running. Open run.bat first!" };
  }
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "fastdm-batch") {
    const links = (info.selectionText || "").match(/https?:\/\/[^\s<>"']+/gi) || [];
    let message;
    try {
      const response = await fetch(`${BRIDGE_URL}/api/batch`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ links: links.join("\n") })
      });
      if (!response.ok) throw new Error("Select between 1 and 100 unique HTTP(S) links.");
      const result = await response.json();
      message = `Queued ${result.ids.length} links in AD-DM`;
    } catch (error) {
      message = error instanceof TypeError ? "Open AD-DM and try again" : error.message;
    }
    if (tab?.id) {
      const ok = message.startsWith("Queued");
      await chrome.action.setBadgeBackgroundColor({ tabId: tab.id, color: ok ? "#167a42" : "#bc3434" });
      await chrome.action.setBadgeText({ tabId: tab.id, text: ok ? "OK" : "!" });
      await chrome.action.setTitle({ tabId: tab.id, title: message });
    }
    return;
  }
  const url = info.linkUrl || info.srcUrl || info.pageUrl || tab?.url;
  if (!url) return;
  const isMp3 = info.menuItemId === "fastdm-mp3";
  const payload = {
    url,
    mode: isMp3 ? "Audio (MP3)" : "Auto / Video (MP4)",
    quality: "Best Available",
    title: tab?.title || "",
    referer: tab?.url || ""
  };
  const res = await sendToAdDm(payload);
  if (!res.ok && tab?.id) {
    chrome.tabs.sendMessage(tab.id, { type: "FASTDM_LAUNCH_PROTOCOL", payload }).catch(() => {});
  }
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === "FASTDM_DOWNLOAD") {
    sendToAdDm(msg.payload).then(sendResponse);
    return true;
  }
  if (msg.type === "FASTDM_GET_STREAMS") {
    const tabId = sender.tab?.id;
    const list = tabId && tabStreams.has(tabId) ? Array.from(tabStreams.get(tabId).values()) : [];
    sendResponse({ streams: list });
    return true;
  }
  if (msg.type === "FASTDM_PING") {
    fetch(`${BRIDGE_URL}/ping`)
      .then((r) => r.json())
      .then((d) => sendResponse({ ok: d.status === "ok" }))
      .catch(() => sendResponse({ ok: false }));
    return true;
  }
});
