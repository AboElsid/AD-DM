(() => {
  const YT_WRAP_ID = "fastdm-yt-wrap";
  const FLOAT_ID = "fastdm-floating-bar";
  const TOAST_ID = "fastdm-toast";

  const KNOWN_MEDIA_HOSTS = [
    "youtube.com", "facebook.com", "fb.watch", "twitter.com", "x.com",
    "tiktok.com", "instagram.com", "soundcloud.com", "vimeo.com",
    "twitch.tv", "reddit.com", "dailymotion.com", "dai.ly", "bilibili.com",
    "bandcamp.com", "mixcloud.com", "rumble.com", "odysee.com", "kick.com",
    "threads.com", "threads.net", "anghami.com"
  ];

  const ICONS = {
    logo: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none"><path d="M6 6.5L12 12L18 6.5" stroke="#60cdff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M5 12L12 18.2L19 12" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/><path d="M6 21H18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>`,
    chev: `<svg class="fastdm-chev" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>`,
    video: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><polygon points="10 9 15 12 10 15 10 9"/></svg>`,
    stream: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>`,
    audio: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`,
    trim: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><line x1="20" y1="4" x2="8.12" y2="15.88"/><line x1="14.47" y1="14.48" x2="20" y2="20"/></svg>`
  };

  let sniffedStreams = [];

  function isYouTubeWatch() {
    return location.hostname.includes("youtube.com") && location.pathname.startsWith("/watch");
  }

  function isXSite() {
    const h = location.hostname.toLowerCase();
    return h.includes("x.com") || h.includes("twitter.com");
  }

  function isSocialFeedSite() {
    const h = location.hostname.toLowerCase();
    return (
      h.includes("x.com") ||
      h.includes("twitter.com") ||
      h.includes("facebook.com") ||
      h.includes("instagram.com") ||
      h.includes("tiktok.com") ||
      h.includes("reddit.com")
    );
  }

  function isFacebook(hostname) {
    return hostname === "facebook.com" || hostname.endsWith(".facebook.com");
  }

  function facebookVideoUrl(href) {
    try {
      const url = new URL(href, location.href);
      if (url.protocol !== "https:" || !isFacebook(url.hostname) || url.username || url.password) return "";
      const id = url.searchParams.get("v");
      if (["/watch", "/watch/", "/video.php"].includes(url.pathname) && /^\d+$/.test(id || "")) {
        return `https://www.facebook.com/watch/?v=${id}`;
      }
      if (!/^\/(?:reels?\/\d+|(?:[^/]+\/)?videos\/\d+|share\/[vr]\/[\w-]+)\/?$/.test(url.pathname)) return "";
      return url.origin + url.pathname;
    } catch {
      return "";
    }
  }

  function facebookPlayerUrl(video) {
    const page = facebookVideoUrl(location.href);
    if (page) return page;
    const post = video.closest('article, [role="article"], [data-pagelet^="FeedUnit"]');
    if (!post) return "";
    const links = new Set([...post.querySelectorAll("a[href]")]
      .map((link) => facebookVideoUrl(link.href)).filter(Boolean));
    return links.size === 1 ? links.values().next().value : "";
  }

  function mountFacebookVideoButtons() {
    for (const video of document.querySelectorAll("video")) {
      const host = video.parentElement;
      if (!host || host.querySelector(":scope > .fastdm-facebook-btn") || !facebookPlayerUrl(video)) continue;
      if (getComputedStyle(host).position === "static") host.style.position = "relative";
      const button = document.createElement("button");
      button.className = "fastdm-x-video-btn fastdm-facebook-btn";
      button.type = "button";
      button.title = chrome.i18n.getMessage("downloadFacebookVideo");
      button.setAttribute("aria-label", button.title);
      button.innerHTML = ICONS.logo;
      button.addEventListener("click", (event) => {
        event.preventDefault();
        event.stopPropagation();
        const url = facebookPlayerUrl(video);
        if (url) triggerDownload({ url });
      });
      host.appendChild(button);
    }
  }

  function mountXNativeButtons() {
    document.getElementById(FLOAT_ID)?.remove();
    const articles = document.querySelectorAll('article[data-testid="tweet"]');
    articles.forEach((article) => {
      const player = article.querySelector(
        '[data-testid="videoComponent"], [data-testid="videoPlayer"], [data-testid="previewInterstitial"], video'
      );
      if (!player) return;

      const getTweetUrl = () => {
        const statusLink = article.querySelector('a[href*="/status/"]');
        return statusLink ? new URL(statusLink.getAttribute("href"), location.origin).href : location.href;
      };

      const host = player.tagName === "VIDEO" ? (player.parentElement || player) : player;
      if (host && !host.dataset.fastdmBound) {
        host.dataset.fastdmBound = "1";
        if (getComputedStyle(host).position === "static") {
          host.style.position = "relative";
        }
        const vbtn = document.createElement("button");
        vbtn.className = "fastdm-x-video-btn";
        vbtn.title = "Download video with AD-DM";
        vbtn.innerHTML = ICONS.logo;
        vbtn.addEventListener("click", (e) => {
          e.preventDefault();
          e.stopPropagation();
          triggerDownload({
            url: getTweetUrl(),
            title: "X Video",
            mode: "Auto / Video (MP4)",
            quality: "Best Available"
          });
        });
        host.appendChild(vbtn);
      }

      if (!article.dataset.fastdmBound) {
        const group = article.querySelector('[role="group"]');
        if (group) {
          article.dataset.fastdmBound = "1";
          const btn = document.createElement("button");
          btn.className = "fastdm-x-btn";
          btn.title = "Download video with AD-DM";
          btn.innerHTML = ICONS.logo;
          btn.addEventListener("click", (e) => {
            e.preventDefault();
            e.stopPropagation();
            triggerDownload({
              url: getTweetUrl(),
              title: "X Video",
              mode: "Auto / Video (MP4)",
              quality: "Best Available"
            });
          });
          group.appendChild(btn);
        }
      }
    });
  }

  function isKnownMediaSite() {
    const host = location.hostname.toLowerCase();
    if (host.includes("youtube.com")) {
      return location.pathname.startsWith("/watch") || location.pathname.startsWith("/shorts/");
    }
    return KNOWN_MEDIA_HOSTS.some((h) => host.includes(h));
  }

  function hasDomMedia() {
    const els = document.querySelectorAll("video, audio");
    for (const el of els) {
      if (el.src || el.currentSrc || el.querySelector("source")) return true;
      const rect = el.getBoundingClientRect();
      if (rect.width >= 200 && rect.height >= 120) return true;
    }
    return false;
  }

  function showToast(text, isError = false) {
    let toast = document.getElementById(TOAST_ID);
    if (!toast) {
      toast = document.createElement("div");
      toast.id = TOAST_ID;
      document.body.appendChild(toast);
    }
    toast.textContent = text;
    toast.className = isError ? "show error" : "show";
    clearTimeout(toast._timer);
    toast._timer = setTimeout(() => {
      toast.className = "";
    }, 3000);
  }

  function triggerDownload(options) {
    closePortalMenu();
    document.getElementById(FLOAT_ID)?.classList.remove("fastdm-open");

    const payload = {
      url: options.url || location.href,
      title: document.title.replace(" - YouTube", ""),
      referer: options.referer || location.href,
      page_url: location.href,
      mode: options.mode || "Auto / Video (MP4)",
      quality: options.quality || "Best Available",
      open_only: Boolean(options.open_only)
    };

    chrome.runtime.sendMessage(
      { type: "FASTDM_DOWNLOAD", payload },
      (res) => {
        if (chrome.runtime.lastError || !res?.ok) {
          const params = new URLSearchParams({
            url: payload.url,
            mode: payload.mode,
            quality: payload.quality,
            title: payload.title,
            referer: payload.referer,
            page_url: payload.page_url,
            open_only: payload.open_only ? "1" : "0"
          });
          const a = document.createElement("a");
          a.href = `addm://download?${params.toString()}`;
          document.body.appendChild(a);
          a.click();
          a.remove();
          showToast("Launching AD-DM...");
        } else {
          showToast(payload.open_only ? "Opened in AD-DM" : "Added to AD-DM Queue");
        }
      }
    );
  }

  function buildMenuHtml(includeStreams) {
    let html = "";
    if (includeStreams && sniffedStreams.length > 0) {
      sniffedStreams.slice(0, 6).forEach((s, i) => {
        const icon = s.kind === "AUDIO" ? ICONS.audio : ICONS.stream;
        const mode = ["HLS", "DASH"].includes(s.kind) ? "Auto / Video (MP4)" : "Direct File (8x)";
        html += `<button class="fastdm-opt fastdm-stream-btn" data-idx="${i}" data-mode="${mode}">${icon}<span>${s.label} #${i + 1}</span></button>`;
      });
      html += `<div class="fastdm-divider"></div>`;
    }
    html += `
      <button class="fastdm-opt" data-mode="Auto / Video (MP4)" data-quality="Best Available">${ICONS.video}<span>Best Quality (MP4)</span></button>
      <button class="fastdm-opt" data-mode="Auto / Video (MP4)" data-quality="1080p">${ICONS.video}<span>1080p Full HD</span></button>
      <button class="fastdm-opt" data-mode="Auto / Video (MP4)" data-quality="720p">${ICONS.video}<span>720p HD</span></button>
      <button class="fastdm-opt" data-mode="Audio (MP3)" data-quality="Best Available">${ICONS.audio}<span>Audio Only (MP3)</span></button>
      <div class="fastdm-divider"></div>
      <button class="fastdm-opt" data-open="true">${ICONS.trim}<span>Trim & Subtitles in App</span></button>
    `;
    return html;
  }

  function bindMenuEvents(menuEl) {
    menuEl.querySelectorAll(".fastdm-opt").forEach((btn) => {
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        if (btn.dataset.open === "true") {
          triggerDownload({ url: sniffedStreams[0]?.url || location.href, open_only: true });
        } else if (btn.classList.contains("fastdm-stream-btn")) {
          const s = sniffedStreams[Number(btn.dataset.idx)];
          if (s) {
            triggerDownload({
              url: s.url,
              referer: s.referer || location.href,
              mode: btn.dataset.mode,
              quality: "Best Available"
            });
          }
        } else {
          triggerDownload({ mode: btn.dataset.mode, quality: btn.dataset.quality });
        }
      });
    });
  }

  function closePortalMenu() {
    document.getElementById("fastdm-portal-menu")?.classList.remove("open");
  }

  function openPortalMenu(anchorEl, includeStreams) {
    let menu = document.getElementById("fastdm-portal-menu");
    if (!menu) {
      menu = document.createElement("div");
      menu.id = "fastdm-portal-menu";
      document.body.appendChild(menu);
    }

    if (menu.classList.contains("open") && menu._anchor === anchorEl) {
      closePortalMenu();
      return;
    }

    menu._anchor = anchorEl;
    menu.innerHTML = buildMenuHtml(includeStreams);
    bindMenuEvents(menu);

    const rect = anchorEl.getBoundingClientRect();
    const menuW = 220;
    const left = Math.max(12, Math.min(window.innerWidth - menuW - 12, rect.right - menuW));
    const spaceBelow = window.innerHeight - rect.bottom;
    if (spaceBelow > 240) {
      menu.style.top = `${rect.bottom + 8}px`;
      menu.style.bottom = "auto";
    } else {
      menu.style.bottom = `${window.innerHeight - rect.top + 8}px`;
      menu.style.top = "auto";
    }
    menu.style.left = `${left}px`;
    menu.classList.add("open");
  }

  function mountYouTubeNative() {
    document.getElementById(FLOAT_ID)?.remove();
    if (document.getElementById(YT_WRAP_ID)) return true;

    const actionsBar =
      document.querySelector("ytd-watch-metadata #top-level-buttons-computed") ||
      document.querySelector("#actions #top-level-buttons-computed");
    if (!actionsBar) return false;

    const wrap = document.createElement("div");
    wrap.id = YT_WRAP_ID;
    wrap.innerHTML = `<button id="fastdm-yt-btn" title="Download with AD-DM">${ICONS.logo}</button>`;

    actionsBar.appendChild(wrap);
    const btn = wrap.querySelector("#fastdm-yt-btn");
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      openPortalMenu(btn, false);
    });
    return true;
  }

  function mountFloatingPill() {
    document.getElementById(YT_WRAP_ID)?.remove();
    const shouldShow = isKnownMediaSite() || sniffedStreams.length > 0 || hasDomMedia();
    const existing = document.getElementById(FLOAT_ID);

    if (!shouldShow) {
      existing?.remove();
      return;
    }

    if (existing) {
      const pop = existing.querySelector(".fastdm-popover");
      pop.innerHTML = buildMenuHtml(true);
      bindMenuEvents(pop);
      const cnt = existing.querySelector(".fastdm-badge-num");
      if (cnt) {
        cnt.textContent = String(sniffedStreams.length);
        cnt.style.display = sniffedStreams.length > 0 ? "inline-block" : "none";
      }
      return;
    }

    const bar = document.createElement("div");
    bar.id = FLOAT_ID;
    bar.innerHTML = `
      <div class="fastdm-popover">${buildMenuHtml(true)}</div>
      <div id="fastdm-pill" title="Download with AD-DM">
        ${ICONS.logo}
        <span>Download</span>
        <span class="fastdm-badge-num" style="display:${sniffedStreams.length > 0 ? "inline-block" : "none"}">${sniffedStreams.length}</span>
        ${ICONS.chev}
      </div>
    `;

    document.body.appendChild(bar);
    bindMenuEvents(bar.querySelector(".fastdm-popover"));

    bar.querySelector("#fastdm-pill").addEventListener("click", (e) => {
      e.stopPropagation();
      bar.classList.toggle("fastdm-open");
    });
  }

  function ensureUI() {
    if (isYouTubeWatch()) {
      if (!mountYouTubeNative()) {
        setTimeout(() => { if (isYouTubeWatch()) mountYouTubeNative(); }, 700);
      }
    } else if (isXSite()) {
      mountXNativeButtons();
    } else if (isSocialFeedSite()) {
      const p = location.pathname;
      const isPostPage = /\/(reel|reels|videos|watch|p|video|comments)\b/i.test(p);
      if (isFacebook(location.hostname)) mountFacebookVideoButtons();
      if (isPostPage) {
        mountFloatingPill();
      } else {
        document.getElementById(FLOAT_ID)?.remove();
      }
    } else {
      mountFloatingPill();
    }
  }

  document.addEventListener("click", () => {
    closePortalMenu();
    document.getElementById(FLOAT_ID)?.classList.remove("fastdm-open");
  });

  chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
    if (msg.type === "FASTDM_MEDIA_PAGE" && sender.id === chrome.runtime.id) {
      const video = [...document.querySelectorAll("video")].find((player) => {
        const rect = player.getBoundingClientRect();
        return !player.paused && rect.width > 0 && rect.height > 0
          && rect.bottom > 0 && rect.top < innerHeight;
      });
      sendResponse({ url: isFacebook(location.hostname) && video ? facebookPlayerUrl(video) : "" });
    }
    if (msg.type === "FASTDM_FIND_REFRESH_LINK") {
      const page = new URL(location.href);
      page.hash = "";
      if (sender.id !== chrome.runtime.id || page.href !== msg.pageUrl) return;
      const matches = new Set();
      for (const node of document.querySelectorAll("a[href], video[src], audio[src], source[src]")) {
        try {
          const url = new URL(node.href || node.src, location.href);
          if (url.username || url.password || !url.search) continue;
          url.hash = "";
          if (url.origin + url.pathname === msg.resourceUrl) matches.add(url.href);
          if (matches.size > 1) break;
        } catch {
          // Ignore invalid URLs.
        }
      }
      sendResponse({ url: matches.size === 1 ? matches.values().next().value : null });
    }
    if (msg.type === "FASTDM_STREAMS_UPDATED") {
      sniffedStreams = msg.streams || [];
      ensureUI();
    }
    if (msg.type === "FASTDM_LAUNCH_PROTOCOL" && msg.payload) {
      const p = msg.payload;
      const params = new URLSearchParams({
        url: p.url || location.href,
        mode: p.mode || "Auto / Video (MP4)",
        quality: p.quality || "Best Available",
        title: p.title || "",
        referer: p.referer || location.href,
        page_url: p.page_url || location.href,
        open_only: "0"
      });
      const a = document.createElement("a");
      a.href = `addm://download?${params.toString()}`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      showToast("Launching AD-DM...");
    }
  });

  chrome.runtime.sendMessage({ type: "FASTDM_GET_STREAMS" }, (res) => {
    if (!chrome.runtime.lastError && res?.streams) {
      sniffedStreams = res.streams;
    }
    ensureUI();
  });

  window.addEventListener("yt-navigate-finish", () => {
    sniffedStreams = [];
    document.getElementById(YT_WRAP_ID)?.remove();
    ensureUI();
  });

  let lastUrl = location.href;
  setInterval(() => {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      sniffedStreams = [];
      document.getElementById(YT_WRAP_ID)?.remove();
      ensureUI();
    } else {
      ensureUI();
    }
  }, 1400);
})();
