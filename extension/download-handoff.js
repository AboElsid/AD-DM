function installDownloadHandoff(bridgeUrl) {
  const responses = new Map();
  const pending = new Set();
  const attempted = new Set();
  let enabled = true;
  const settingsReady = chrome.storage.local.get({ captureDownloads: true })
    .then(({ captureDownloads }) => { enabled = captureDownloads; })
    .catch(() => { enabled = false; });
  chrome.storage.local.onChanged.addListener((changes) => {
    if (changes.captureDownloads) enabled = changes.captureDownloads.newValue ?? true;
  });

  function downloadUrl(value) {
    try {
      const url = new URL(value);
      if (!["https:", "http:"].includes(url.protocol) || url.username || url.password
          || url.origin === bridgeUrl || url.href.length > 8192) return "";
      url.hash = "";
      return url.href;
    } catch {
      return "";
    }
  }

  function mimeType(value) {
    return value?.split(";")[0].trim().toLowerCase() || "";
  }

  function attachmentFilename(disposition) {
    if (!disposition) return "";
    const extended = /(?:^|;)\s*filename\*\s*=\s*UTF-8'[^']*'([^;]+)/i.exec(disposition);
    if (extended) {
      try {
        return decodeURIComponent(extended[1].trim());
      } catch {
        // Chrome can still supply the filename after resolving it itself.
      }
    }
    const plain = /(?:^|;)\s*filename\s*=\s*(?:"([^"]+)"|([^;]+))/i.exec(disposition);
    return (plain?.[1] || plain?.[2] || "").trim();
  }

  function urlFilename(address) {
    try {
      const name = decodeURIComponent(new URL(address).pathname.split("/").pop());
      return /\.[a-z0-9]{1,16}$/i.test(name) ? name : "";
    } catch {
      return "";
    }
  }

  chrome.webRequest.onHeadersReceived.addListener((details) => {
    const url = downloadUrl(details.url);
    if (!enabled || !url || details.statusCode !== 200) return;
    const headers = new Map((details.responseHeaders || []).map(({ name, value }) => [name.toLowerCase(), value]));
    const disposition = headers.get("content-disposition");
    const mime = mimeType(headers.get("content-type"));
    const size = Number(headers.get("content-length"));
    if (details.method !== "GET") {
      // A POST at the same URL can produce a completely different file.
      responses.delete(url);
      return;
    }
    const encoding = headers.get("content-encoding");
    if (!mime || (encoding && encoding.toLowerCase() !== "identity")) return;
    const previous = responses.get(url);
    const sizeHint = Number.isSafeInteger(size) && size > 0 ? size : undefined;
    responses.delete(url);
    responses.set(url, {
      mime,
      size: sizeHint,
      etag: headers.get("etag"),
      disposition,
      time: Date.now(),
      conflicting: previous?.time > Date.now() - 30_000 &&
        (previous.conflicting || previous.size !== sizeHint || previous.mime !== mime ||
          previous.etag !== headers.get("etag") || previous.disposition !== disposition)
    });
    if (responses.size > 512) responses.delete(responses.keys().next().value);
  }, { urls: ["<all_urls>"] }, ["responseHeaders"]);

  async function handoff(item, filenameReady) {
    if (attempted.has(item.id) || pending.has(item.id) || item.incognito || item.byExtensionId || item.danger !== "safe"
        || item.state !== "in_progress" || item.paused) return;
    const url = downloadUrl(item.finalUrl || item.url);
    const observed = responses.get(url);
    if (!observed || observed.conflicting || Date.now() - observed.time > 30_000
        || (item.totalBytes > 0 && observed.size && item.totalBytes !== observed.size)) return;
    const size = observed.size ?? (item.totalBytes > 0 ? item.totalBytes : undefined);
    if (!size && !observed.etag && !observed.disposition) return;
    const proposed = item.filename || attachmentFilename(observed.disposition) || urlFilename(url);
    const filename = proposed.split(/[\\/]/).pop();
    if (!filename) return;

    pending.add(item.id);
    let paused = false;
    let accepted = false;
    try {
      await settingsReady;
      if (!enabled) return;
      await chrome.downloads.pause(item.id);
      paused = true;
      attempted.add(item.id);
      if (attempted.size > 512) attempted.delete(attempted.values().next().value);
      const [current] = await chrome.downloads.search({ id: item.id });
      if (current?.state !== "in_progress" || !current.paused || current.danger !== "safe") return;
      filenameReady?.();
      const response = await fetch(bridgeUrl + "/api/download-handoff", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          url,
          filename,
          referer: item.referrer,
          mime: observed.mime,
          size,
          etag: observed.etag,
          disposition: observed.disposition
        }),
        signal: AbortSignal.timeout(6500)
      });
      if (!response.ok) return;
      const receipt = await response.json();
      if (receipt.status !== "queued" || !receipt.id) return;
      await chrome.downloads.cancel(item.id);
      accepted = true;
    } catch {
      // The browser is the fallback when the source or desktop cannot take over.
    } finally {
      if (paused && !accepted) await chrome.downloads.resume(item.id).catch(() => {});
      pending.delete(item.id);
    }
  }

  chrome.downloads.onCreated.addListener((item) => { void handoff(item); });

  chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
    // Keep small downloads from completing while Chrome applies the pause.
    let suggested = false;
    const filenameReady = () => {
      if (suggested) return;
      suggested = true;
      suggest();
    };
    void handoff(item, filenameReady).finally(filenameReady);
    return true;
  });
  // Filename determination can finish at a different point depending on the browser.
  chrome.downloads.onChanged.addListener(({ id, filename }) => {
    if (!filename?.current || pending.has(id)) return;
    chrome.downloads.search({ id }).then(([item]) => {
      if (item) return handoff(item);
    }).catch(() => {});
  });
}
