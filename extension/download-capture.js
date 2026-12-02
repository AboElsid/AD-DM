// Use the browser's download decision so navigation and inline media stay in the browser.
(() => {
  const requestMethods = new Map();

  chrome.webRequest.onHeadersReceived.addListener(({ url, method }) => {
    requestMethods.set(url, { method, at: Date.now() });
    if (requestMethods.size > 256) {
      requestMethods.delete(requestMethods.keys().next().value);
    }
  }, { urls: ["<all_urls>"] });

  chrome.downloads.onCreated.addListener((item) => {
    void handOff(item).catch(() => {});
  });

  async function handOff(item) {
    const url = pageKey(item.finalUrl || item.url);
    if (!url || item.incognito || item.state !== "in_progress"
        || item.danger !== "safe" || item.byExtensionId
        || new URL(url).origin === BRIDGE_URL) return;

    for (const address of [item.url, url]) {
      const request = requestMethods.get(address);
      if (request && Date.now() - request.at < 15000 && request.method !== "GET") return;
    }

    const { captureDownloads } = await chrome.storage.local.get({ captureDownloads: true });
    if (!captureDownloads) return;

    await chrome.downloads.pause(item.id);
    let accepted = false;
    try {
      const [paused] = await chrome.downloads.search({ id: item.id });
      if (!paused?.paused || paused.state !== "in_progress" || paused.danger !== "safe") return;

      const referrer = pageKey(item.referrer);
      const referer = referrer && new URL(referrer).origin !== new URL(url).origin
        ? new URL(referrer).origin + "/" : referrer;
      const filename = (paused.filename || "").split(/[\\/]/).pop();
      const response = await fetch(`${BRIDGE_URL}/api/direct-download-link`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          url,
          referer,
          filename,
          browser_mime: paused.mime || item.mime || "",
          browser_size: paused.fileSize > 0 ? paused.fileSize : undefined,
          browser_user_agent: navigator.userAgent
        }),
        signal: AbortSignal.timeout(7000)
      });
      if (response.ok) {
        const receipt = await response.json();
        accepted = receipt.status === "accepted" && Boolean(receipt.id);
      }
    } finally {
      if (accepted) {
        await chrome.downloads.cancel(item.id);
      } else {
        await chrome.downloads.resume(item.id);
      }
    }
  }
})();
