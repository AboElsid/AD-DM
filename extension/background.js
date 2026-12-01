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
const streamStoragePrefix = "streams:";
const streamsReady = chrome.storage.session.get(null).then((saved) => {
  for (const [key, state] of Object.entries(saved)) {
    if (key.startsWith(streamStoragePrefix) && state?.streams) {
      tabStreams.set(Number(key.slice(streamStoragePrefix.length)), state.streams);
    }
  }
}).catch(() => {});
const refreshAlarm = "addm-expired-links";
let refreshJobs = [];
let refreshing = false;
const submissions = new Map();

function pageKey(value) {
  try {
    const url = new URL(value);
    if (!["https:", "http:"].includes(url.protocol) || url.username || url.password) return "";
    url.hash = "";
    return url.href;
  } catch {
    return "";
  }
}

function resourceKey(value) {
  const page = pageKey(value);
  if (!page) return "";
  const url = new URL(page);
  url.search = "";
  return url.href;
}

async function submitRefresh(job, candidate) {
  if (!candidate || resourceKey(candidate) !== job.resource_url) return;
  const attempted = submissions.get(job.id) || new Set();
  if (attempted.has(candidate) || attempted.size >= 16) return;
  attempted.add(candidate);
  submissions.set(job.id, attempted);
  try {
    const response = await fetch(`${BRIDGE_URL}/api/refresh/complete`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id: job.id, url: candidate }),
      signal: AbortSignal.timeout(4000)
    });
    if (response.ok) {
      refreshJobs = refreshJobs.filter((pending) => pending.id !== job.id);
    } else if (response.status !== 409) {
      attempted.delete(candidate);
    }
  } catch {
    attempted.delete(candidate);
  }
}

async function pollLinkRefreshes() {
  if (refreshing) return;
  refreshing = true;
  try {
    const response = await fetch(`${BRIDGE_URL}/api/refresh/pending`, {
      method: "POST",
      signal: AbortSignal.timeout(4000)
    });
    if (!response.ok) return;
    refreshJobs = await response.json();
    const pendingIds = new Set(refreshJobs.map((job) => job.id));
    for (const id of submissions.keys()) if (!pendingIds.has(id)) submissions.delete(id);
    if (refreshJobs.length === 0) return;
    const tabs = await chrome.tabs.query({});
    for (const job of refreshJobs) {
      const tab = tabs.find((tab) => tab.id != null && pageKey(tab.url) === job.page_url);
      if (!tab) continue;
      try {
        const result = await chrome.tabs.sendMessage(tab.id, {
          type: "FASTDM_FIND_REFRESH_LINK",
          pageUrl: job.page_url,
          resourceUrl: job.resource_url
        });
        await submitRefresh(job, result?.url);
      } catch {
        // The page may be navigating or have content scripts disabled.
      }
    }
  } catch {
    refreshJobs = [];
  } finally {
    refreshing = false;
  }
}

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === refreshAlarm) void pollLinkRefreshes();
});
chrome.alarms.get(refreshAlarm, (alarm) => {
  if (!alarm) chrome.alarms.create(refreshAlarm, { periodInMinutes: 1 });
});

const IGNORE_RE = /(doubleclick|googlesyndication|google-analytics|analytics|pixel|beacon|telemetry|adservice|pagead|favicon|thumb|sprite|preview\.mp4|\.ts(\?|$)|\.m4s(\?|$)|googlevideo\.com\/videoplayback)/i;

chrome.runtime.onInstalled.addListener(() => {
  sendHello(true);
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: "fastdm-download",
      title: chrome.i18n.getMessage("downloadWithApp"),
      contexts: ["link", "video", "audio", "page"]
    });
    chrome.contextMenus.create({
      id: "fastdm-batch",
      title: chrome.i18n.getMessage("queueSelectedLinks"),
      contexts: ["selection"]
    });
    chrome.contextMenus.create({
      id: "fastdm-mp3",
      title: chrome.i18n.getMessage("downloadAudio"),
      contexts: ["link", "video", "audio", "page"]
    });
    chrome.contextMenus.create({
      id: "fastdm-browser-session",
      title: chrome.i18n.getMessage("sessionMenuTitle"),
      contexts: ["link", "video", "audio"]
    });
  });
});

chrome.runtime.onStartup.addListener(() => {
  sendHello(true);
});

chrome.tabs.onActivated.addListener(() => {
  sendHello(false);
  void pollLinkRefreshes();
});

function classifyStream(url, contentType = "") {
  const ct = (contentType || "").toLowerCase();
  const low = url.pathname.toLowerCase();
  if (low.endsWith(".m3u8") || ct.includes("mpegurl")) return { kind: "HLS", label: "HLS playlist" };
  if (low.endsWith(".mpd") || ct.includes("dash+xml")) return { kind: "DASH", label: "DASH manifest" };
  if (/\.(mp3|m4a|aac|flac|ogg|opus|wav|weba)$/.test(low) || ct.startsWith("audio/")) {
    return { kind: "AUDIO", label: "Audio file" };
  }
  if (/\.(mp4|m4v|mkv|webm|mov|ogv)$/.test(low) || ct.startsWith("video/")) {
    return { kind: "VIDEO", label: "Video file" };
  }
  return null;
}

function streamHeight(url) {
  const explicit = ["height", "resolution", "quality"]
    .map((name) => url.searchParams.get(name))
    .find((value) => /^\d{3,4}p?$/i.test(value || ""));
  const height = parseInt(explicit || url.pathname.match(/(?:^|[^\d])(\d{3,4})p(?:[^\w]|$)/i)?.[1], 10);
  return height >= 144 && height <= 4320 ? height : null;
}

function streamSize(details, headers) {
  const range = /\/([0-9]+)$/.exec(headers.get("content-range") || "");
  const size = Number(range?.[1] ?? (details.statusCode === 200 ? headers.get("content-length") : null));
  return Number.isSafeInteger(size) && size > 0 ? size : null;
}

async function recordStream(details) {
  const { tabId } = details;
  const address = pageKey(details.url);
  if (tabId < 0 || details.type === "main_frame" || details.method !== "GET" || !address
      || address.length > 4096 || IGNORE_RE.test(address)) return;
  const url = new URL(address);
  if (url.searchParams.has("bytestart") || url.searchParams.has("byteend")
      || /^\d+-\d+$/.test(url.searchParams.get("range") || "")) return;
  const headers = new Map((details.responseHeaders || []).map(({ name, value }) => [name.toLowerCase(), value]));
  const info = classifyStream(url, headers.get("content-type"));
  if (!info) return;

  await streamsReady;
  const key = address;
  const previous = tabStreams.get(tabId) || [];
  const known = previous.find((stream) => stream.key === key);
  const stream = {
    key,
    url: address,
    ...info,
    height: streamHeight(url),
    size: ["HLS", "DASH"].includes(info.kind) ? null : (streamSize(details, headers) ?? known?.size ?? null),
    referer: pageKey(details.documentUrl || details.initiator),
    detectedAt: Date.now()
  };
  const streams = [stream, ...previous.filter((item) => item.key !== key)].slice(0, 20);
  tabStreams.set(tabId, streams);
  if (tabStreams.size > 48) {
    const other = [...tabStreams].filter(([id]) => id !== tabId)
      .reduce((oldest, item) => item[1][0].detectedAt < oldest[1][0].detectedAt ? item : oldest);
    tabStreams.delete(other[0]);
    void chrome.storage.session.remove(streamStoragePrefix + other[0]).catch(() => {});
  }
  void chrome.storage.session.set({ [streamStoragePrefix + tabId]: { streams } }).catch(() => {});

  chrome.tabs.sendMessage(tabId, {
    type: "FASTDM_STREAMS_UPDATED",
    streams: streams.slice(0, 3)
  }).catch(() => {});
}

chrome.webRequest.onHeadersReceived.addListener(
  (details) => {
    if (details.tabId >= 0 && details.method === "GET" && details.statusCode >= 200 && details.statusCode < 300
      && refreshJobs.length > 0) {
      const target = resourceKey(details.url);
      const jobs = refreshJobs.filter((job) => job.resource_url === target);
      if (jobs.length > 0) {
        chrome.tabs.get(details.tabId).then((tab) => {
          const from = pageKey(tab.url);
          for (const job of jobs) {
            if (from === job.page_url && details.initiator === new URL(job.page_url).origin) {
              void submitRefresh(job, details.url);
            }
          }
        }).catch(() => {});
      }
    }
    if (details.statusCode >= 200 && details.statusCode < 300) {
      void recordStream(details);
    }
  },
  { urls: ["<all_urls>"] },
  ["responseHeaders"]
);

async function clearStreams(tabId) {
  await streamsReady;
  tabStreams.delete(tabId);
  void chrome.storage.session.remove(streamStoragePrefix + tabId).catch(() => {});
}

chrome.tabs.onUpdated.addListener((tabId, changeInfo) => {
  if (changeInfo.url || changeInfo.status === "loading") void clearStreams(tabId);
});
chrome.tabs.onRemoved.addListener(clearStreams);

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

let collectingSession = false;

async function sessionFeedback(tabId, message, ok = false) {
  if (tabId == null) return;
  await chrome.action.setBadgeBackgroundColor({ tabId, color: ok ? "#167a42" : "#bc3434" });
  await chrome.action.setBadgeText({ tabId, text: ok ? "OK" : "!" });
  await chrome.action.setTitle({ tabId, title: chrome.i18n.getMessage(message) });
}

async function sendBrowserSession(info, tab) {
  if (collectingSession || tab?.id == null) return;
  const targetUrl = pageKey(info.linkUrl || info.srcUrl);
  const pageUrl = pageKey(info.pageUrl || tab.url);
  if (!targetUrl || !pageUrl) {
    await sessionFeedback(tab.id, "sessionOriginRequired");
    return;
  }
  const target = new URL(targetUrl);
  const loopback = ["localhost", "[::1]"].includes(target.hostname)
    || /^127(?:\.[0-9]{1,3}){3}$/.test(target.hostname);
  if (target.origin !== new URL(pageUrl).origin || (target.protocol !== "https:" && !loopback)) {
    await sessionFeedback(tab.id, "sessionOriginRequired");
    return;
  }

  collectingSession = true;
  let granted = false;
  try {
    granted = await chrome.permissions.request({ permissions: ["cookies"] });
    if (!granted) {
      await sessionFeedback(tab.id, "sessionPermissionDenied");
      return;
    }
    const stores = await chrome.cookies.getAllCookieStores();
    const store = stores.find(({ tabIds }) => tabIds.includes(tab.id));
    if (!store) throw new Error("No cookie store for this tab");
    const cookies = await chrome.cookies.getAll({ url: targetUrl, storeId: store.id });
    const cookie = cookies
      .filter(({ name, value, partitionKey }) => !partitionKey
        && /^[^\s=;,]+$/.test(name) && !/[;\r\n]/.test(value))
      .sort((a, b) => b.path.length - a.path.length)
      .map(({ name, value }) => `${name}=${value}`)
      .join("; ");
    const response = await fetch(`${BRIDGE_URL}/api/browser-download`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        url: targetUrl,
        page_url: pageUrl,
        title: tab.title || "",
        cookie,
        user_agent: navigator.userAgent,
        accept_language: navigator.languages.slice(0, 8).join(", ")
      }),
      signal: AbortSignal.timeout(4000)
    });
    if (!response.ok) throw new Error("Browser download rejected");
    await sessionFeedback(tab.id, "sessionQueued", true);
  } catch {
    await sessionFeedback(tab.id, "sessionFailed").catch(() => {});
  } finally {
    if (granted) await chrome.permissions.remove({ permissions: ["cookies"] }).catch(() => {});
    collectingSession = false;
  }
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "fastdm-browser-session") {
    await sendBrowserSession(info, tab);
    return;
  }
  if (info.menuItemId === "fastdm-batch") {
    const links = (info.selectionText || "").match(/https?:\/\/[^\s<>"']+/gi) || [];
    let message;
    try {
      const response = await fetch(`${BRIDGE_URL}/api/batch`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ links: links.join("\n"), page_url: info.pageUrl || tab?.url || "" })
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
  const url = [info.linkUrl, info.srcUrl, info.frameUrl, info.pageUrl, tab?.url]
    .map(pageKey).find(Boolean);
  if (!url) return;
  const isMp3 = info.menuItemId === "fastdm-mp3";
  const payload = {
    url,
    mode: isMp3 ? "Audio (MP3)" : "Auto / Video (MP4)",
    quality: "Best Available",
    title: tab?.title || "",
    referer: tab?.url || "",
    page_url: info.pageUrl || tab?.url || ""
  };
  const res = await sendToAdDm(payload);
  if (!res.ok && tab?.id) {
    chrome.tabs.sendMessage(tab.id, { type: "FASTDM_LAUNCH_PROTOCOL", payload }).catch(() => {});
  }
});

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === "FASTDM_DIRECT_DOWNLOAD_LINK") {
    const url = pageKey(msg.url);
    const page = pageKey(sender.url);
    if (sender.id !== chrome.runtime.id || sender.frameId !== 0 || !sender.tab || sender.tab.incognito
        || !url || !page || new URL(url).origin === BRIDGE_URL) return;
    (async () => {
      const { captureDownloads } = await chrome.storage.local.get({ captureDownloads: true });
      if (!captureDownloads) return { ok: false };
      const referer = !msg.omitReferer && new URL(url).origin === new URL(page).origin ? page : undefined;
      const response = await fetch(`${BRIDGE_URL}/api/direct-download-link`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url, referer, filename: msg.filename, explicit: msg.explicit === true }),
        signal: AbortSignal.timeout(6500)
      });
      if (!response.ok) return { ok: false };
      const receipt = await response.json();
      return { ok: receipt.status === "accepted" && Boolean(receipt.id) };
    })().then(sendResponse, () => sendResponse({ ok: false }));
    return true;
  }
  if (msg.type === "FASTDM_MEDIA_RESOLUTIONS") {
    const url = pageKey(msg.url);
    const referer = pageKey(sender.url);
    if (sender.id !== chrome.runtime.id || sender.frameId !== 0 || !sender.tab || !url || !referer) return;
    fetch(`${BRIDGE_URL}/api/media-resolutions`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ url, referer }),
      signal: AbortSignal.timeout(28_000)
    }).then(async (response) => {
      sendResponse(response.ok ? await response.json() : null);
    }).catch(() => sendResponse(null));
    return true;
  }
  if (msg.type === "FASTDM_DOWNLOAD") {
    sendToAdDm(msg.payload).then(sendResponse);
    return true;
  }
  if (msg.type === "FASTDM_GET_STREAMS") {
    const popup = sender.url === chrome.runtime.getURL("popup.html");
    const tabId = popup ? msg.tabId : sender.tab?.id;
    streamsReady.then(() => {
      const streams = (tabStreams.get(tabId) || [])
        .filter((stream) => Date.now() - stream.detectedAt < 2 * 60 * 60_000);
      sendResponse({ streams: popup ? streams : streams.slice(0, 3) });
    });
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
