(() => {
  const YT_WRAP_ID = "fastdm-yt-wrap";
  const FLOAT_ID = "fastdm-floating-bar";
  const TOAST_ID = "fastdm-toast";

  const ICONS = {
    logo: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none"><path d="M6 6.5L12 12L18 6.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/><path d="M5 12L12 18.2L19 12" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/><path d="M6 21H18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>`,
    video: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="4" width="20" height="16" rx="2"/><polygon points="10 9 15 12 10 15 10 9"/></svg>`,
    stream: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>`,
    audio: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`,
    trim: `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><line x1="20" y1="4" x2="8.12" y2="15.88"/><line x1="14.47" y1="14.48" x2="20" y2="20"/></svg>`
  };

  const locale = chrome.i18n.getUILanguage().startsWith("ar") ? "ar" : "en";
  const message = (key) => chrome.i18n.getMessage(key);
  const number = new Intl.NumberFormat(locale, { useGrouping: false });
  let sniffedStreams = [];

  function isYouTubeWatch() {
    return matchesHost("youtube.com") && location.pathname.startsWith("/watch");
  }

  function matchesHost(domain, hostname = location.hostname) {
    return hostname === domain || hostname.endsWith("." + domain);
  }

  function isFacebook(hostname) {
    return matchesHost("facebook.com", hostname);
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

  function playingVideo(root = document) {
    let best = null;
    let largest = 0;
    for (const video of root.querySelectorAll("video")) {
      if (video.paused || video.ended || video.seeking
          || video.readyState < HTMLMediaElement.HAVE_FUTURE_DATA) continue;
      const rect = video.getBoundingClientRect();
      const width = Math.min(rect.right, innerWidth) - Math.max(rect.left, 0);
      const height = Math.min(rect.bottom, innerHeight) - Math.max(rect.top, 0);
      if (width <= 0 || height <= 0 || width * height <= largest) continue;
      if (video.checkVisibility && !video.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      largest = width * height;
      best = video;
    }
    return best;
  }

  function facebookPlayerUrl(video) {
    const pageUrl = facebookVideoUrl(location.href);
    if (pageUrl && /^\/reels?\//.test(location.pathname) && playingVideo() === video) return pageUrl;
    const post = video.closest('article, [role="article"], [data-pagelet^="FeedUnit"]');
    if (post) {
      const links = new Set([...post.querySelectorAll("a[href]")]
        .map((link) => facebookVideoUrl(link.href)).filter(Boolean));
      if (links.size) return links.size === 1 ? links.values().next().value : "";
    }
    return pageUrl && (playingVideo() === video || document.querySelectorAll("video").length === 1) ? pageUrl : "";
  }

  function xPostUrl(article) {
    const links = [...article.querySelectorAll('a[href*="/status/"]')]
      .filter((link) => link.querySelector("time") && link.closest("article") === article);
    const url = links[0] && new URL(links[0].href);
    if (url?.origin === location.origin && /^\/[^/]+\/status\/\d+\/?$/.test(url.pathname)) {
      return url.origin + url.pathname;
    }
    return "";
  }

  function mediaUrl(media) {
    const source = media.currentSrc || media.src || media.querySelector("source[src]")?.src;
    if (!source) return "";
    const url = new URL(source, location.href);
    return ["http:", "https:"].includes(url.protocol) && !url.username && !url.password ? url.href : "";
  }

  function isSocialFeed() {
    return ["instagram.com", "tiktok.com", "reddit.com", "facebook.com"].some((host) => matchesHost(host))
      && !/\/(reel|reels|videos|watch|p|video|comments)\b/i.test(location.pathname);
  }

  function canAttachPageStreams() {
    return !isSocialFeed() && !matchesHost("x.com") && !matchesHost("twitter.com")
      && document.querySelectorAll("video, audio").length === 1;
  }

  function positionReelButton(button) {
    const rect = button._target.getBoundingClientRect();
    button.style.left = `${Math.max(8, rect.left + 10)}px`;
    button.style.top = `${Math.max(56, rect.top + 10)}px`;
  }

  function mountMediaButtons(media) {
    const targets = new Map();
    if (media && (matchesHost("x.com") || matchesHost("twitter.com"))) {
      const article = media.closest('article[data-testid="tweet"]');
      if (article && xPostUrl(article)) {
        const player = media.closest('[data-testid="videoComponent"], [data-testid="videoPlayer"]') || media;
        const group = [...article.querySelectorAll('[role="group"]')]
          .find((element) => element.closest("article") === article && !element.contains(player));
        targets.set(group || player.parentElement, {
          variant: group ? "x-action" : "player",
          getUrl: () => article.contains(media) ? xPostUrl(article) : "",
          media
        });
      }
    } else if (media?.parentElement) {
      const facebookUrl = isFacebook(location.hostname) && facebookPlayerUrl(media);
      if (facebookUrl && /^\/reels?\//.test(location.pathname)) {
        targets.set(media, {
          variant: "reel",
          getUrl: () => facebookVideoUrl(location.href),
          media
        });
      } else if (facebookUrl) {
        const post = media.closest('article, [role="article"], [data-pagelet^="FeedUnit"]');
        const groups = [...(post?.querySelectorAll('[role="group"]') || [])].filter((group) =>
          !group.contains(media) && group.querySelectorAll('button, [role="button"]').length >= 2);
        const group = groups.length === 1 && post.querySelectorAll("video").length === 1 ? groups[0] : null;
        targets.set(group || media.parentElement, {
          variant: group ? "facebook-action" : "player",
          getUrl: () => facebookPlayerUrl(media),
          media
        });
      } else if (mediaUrl(media)) {
        targets.set(media, {
          variant: media.controls || media.parentElement.querySelectorAll("video, audio").length > 1 ? "inline" : "media-overlay",
          getUrl: () => mediaUrl(media),
          media
        });
      }
    }

    for (const button of document.querySelectorAll(".fastdm-media-btn")) {
      const target = targets.get(button._target);
      const inPlace = button.dataset.variant === "reel" ? button.parentElement === document.body
        : button._target === button.previousElementSibling || button._target === button.parentElement;
      if (!target || !inPlace || button._media !== target.media || button.dataset.variant !== target.variant) {
        if (document.getElementById("fastdm-portal-menu")?._anchor === button) closePortalMenu();
        button.remove();
        continue;
      }
      button._getUrl = target.getUrl;
      button._media = target.media;
      if (target.variant === "reel") positionReelButton(button);
      targets.delete(button._target);
    }
    for (const [target, { variant, getUrl, media }] of targets) {
      const button = createDownloadButton(variant, () => ({
        url: currentPlayingVideo() === button._media ? button._getUrl() : "",
        includeStreams: canAttachPageStreams(),
        media: button._media
      }));
      if (variant === "player" || variant === "media-overlay") {
        const host = variant === "player" ? target : target.parentElement;
        if (getComputedStyle(host).position === "static") button.dataset.positionHost = "";
      }
      button.classList.add("fastdm-media-btn");
      button._target = target;
      button._getUrl = getUrl;
      button._media = media;
      if (variant === "reel") {
        document.body.appendChild(button);
        positionReelButton(button);
      } else if (variant === "inline" || variant === "media-overlay") target.after(button);
      else target.appendChild(button);
    }
    return Boolean(document.querySelector(".fastdm-media-btn"));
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
          showToast(message("launchingApp"));
        } else {
          showToast(payload.open_only ? message("openedInApp") : message("queued"));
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
        html += `<button class="fastdm-opt fastdm-stream-btn" data-idx="${i}" data-mode="${mode}">${icon}<span></span></button>`;
      });
      html += `<div class="fastdm-divider"></div>`;
    }
    html += `
      <button class="fastdm-opt" data-mode="Auto / Video (MP4)" data-quality="Best Available">${ICONS.video}<span data-message="bestQuality"></span></button>
      <div class="fastdm-resolutions" aria-live="polite"></div>
      <button class="fastdm-opt" data-mode="Audio (MP3)" data-quality="Best Available">${ICONS.audio}<span data-message="downloadAudio"></span></button>
      <div class="fastdm-divider"></div>
      <button class="fastdm-opt" data-open="true">${ICONS.trim}<span data-message="trimAndSubtitles"></span></button>
    `;
    return html;
  }

  function closePortalMenu(restoreFocus = false) {
    const menu = document.getElementById("fastdm-portal-menu");
    if (!menu || menu.hidden) return;
    menu.hidden = true;
    menu._anchor.setAttribute("aria-expanded", "false");
    if (restoreFocus) menu._anchor.focus({ preventScroll: true });
    menu._anchor = null;
  }

  function menuColors(anchor) {
    for (let node = anchor; node; node = node.parentElement) {
      const backgroundColor = getComputedStyle(node).backgroundColor;
      const channels = /^rgb\(\s*(\d+),\s*(\d+),\s*(\d+)\)$/.exec(backgroundColor);
      if (!channels) continue;
      const [r, g, b] = channels.slice(1).map((value) => {
        const channel = Number(value) / 255;
        return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
      });
      const luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
      return { backgroundColor, color: luminance > 0.179 ? "#000" : "#fff" };
    }
    return { backgroundColor: "Canvas", color: "CanvasText" };
  }

  const resolutionRequests = new Map();

  function requestResolutions(url) {
    const key = JSON.stringify([location.href, url]);
    if (!resolutionRequests.has(key)) {
      if (resolutionRequests.size >= 24) resolutionRequests.delete(resolutionRequests.keys().next().value);
      const pending = new Promise((resolve) => {
        chrome.runtime.sendMessage({ type: "FASTDM_MEDIA_RESOLUTIONS", url }, (response) => {
          resolve(chrome.runtime.lastError ? null : response?.resolutions || null);
        });
      });
      resolutionRequests.set(key, pending);
      pending.then((result) => {
        if (!result?.length && resolutionRequests.get(key) === pending) resolutionRequests.delete(key);
      });
    }
    return resolutionRequests.get(key);
  }

  function positionMenu(menu, anchor) {
    const rect = anchor.getBoundingClientRect();
    const width = menu.offsetWidth;
    const height = menu.offsetHeight;
    const below = innerHeight - rect.bottom;
    const preferredLeft = menu.dir === "rtl" ? rect.left : rect.right - width;
    const top = below >= height + 8 || below > rect.top ? rect.bottom + 6 : rect.top - height - 6;
    menu.style.left = `${Math.max(8, Math.min(preferredLeft, innerWidth - width - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(top, innerHeight - height - 8))}px`;
  }

  function youtubeResolutions(url) {
    if (!isYouTubeWatch() || url !== location.href) return [];
    const videoId = new URL(url).searchParams.get("v");
    if (!videoId) return [];
    let result;
    const onResult = (event) => { result = event.detail; };
    document.addEventListener("fastdm-youtube-resolutions-result", onResult);
    try {
      document.dispatchEvent(new CustomEvent("fastdm-youtube-resolutions-request", { detail: videoId }));
    } finally {
      document.removeEventListener("fastdm-youtube-resolutions-result", onResult);
    }

    const entries = new Map();
    if (Array.isArray(result?.resolutions)) {
      for (const pair of result.resolutions) {
        if (!Array.isArray(pair) || pair.length !== 2 || !pair.every(validDimension)) continue;
        const [width, height] = pair;
        entries.set(`${width}x${height}`, { width, height, tier: Math.min(width, height) });
      }
    }
    const verifiedTiers = new Set([...entries.values()].map(({ tier }) => tier));
    if (Array.isArray(result?.tiers)) {
      for (const tier of result.tiers.filter(validDimension)) {
        if (!verifiedTiers.has(tier)) entries.set(String(tier), { tier });
      }
    }
    return [...entries.values()];
  }

  function validDimension(value) {
    return Number.isInteger(value) && value > 0 && value <= 16384;
  }

  function displayResolutions(menu, anchor, options, getOptions) {
    const list = menu.querySelector(".fastdm-resolutions");
    list.textContent = chrome.i18n.getMessage("findingResolutions");
    const fromPlayer = youtubeResolutions(options.url);
    const pending = fromPlayer.length
      ? Promise.resolve(fromPlayer)
      : requestResolutions(options.url).then((result) => (result || []).map(([width, height]) => ({
        width, height, tier: Math.min(width, height)
      })));
    pending.then((resolutions) => {
      if (!list.isConnected || menu.hidden || menu._anchor !== anchor || getOptions().url !== options.url) return;
      const { media } = options;
      if (!resolutions.length && media?.videoWidth > 0 && media.videoHeight > 0
          && media.currentSrc === options.url && !/\.(m3u8|mpd)(?:$|[?#])/i.test(options.url)) {
        const { videoWidth: width, videoHeight: height } = media;
        resolutions.push({ width, height, tier: Math.min(width, height) });
      }
      list.textContent = resolutions.length ? "" : chrome.i18n.getMessage("resolutionsUnavailable");
      resolutions.sort((a, b) => b.tier - a.tier || (b.width * b.height || 0) - (a.width * a.height || 0));
      for (const { width, height, tier } of resolutions) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "fastdm-opt";
        button.innerHTML = `${ICONS.video}<span></span>`;
        const label = button.lastElementChild;
        const tierLabel = locale === "ar" ? `${number.format(tier)} بكسل` : `${tier}p`;
        label.dir = locale === "ar" ? "rtl" : "ltr";
        label.textContent = width
          ? `${tierLabel} · ${number.format(width)} × ${number.format(height)}`
          : tierLabel;
        const quality = width ? `Exact ${width}x${height}` : `Tier ${tier}p`;
        button.addEventListener("click", (event) => {
          event.stopPropagation();
          closePortalMenu(true);
          if (getOptions().url === options.url) triggerDownload({ url: options.url, quality });
        });
        list.appendChild(button);
      }
      positionMenu(menu, anchor);
    });
  }

  function openPortalMenu(anchor, getOptions, options) {
    let menu = document.getElementById("fastdm-portal-menu");
    if (!menu) {
      menu = document.createElement("div");
      menu.id = "fastdm-portal-menu";
      menu.hidden = true;
      menu.setAttribute("role", "group");
      menu.setAttribute("aria-label", anchor.title);
      document.body.appendChild(menu);
    }
    const toggle = menu._anchor === anchor;
    closePortalMenu();
    if (toggle) return;

    const styles = getComputedStyle(anchor);
    menu.style.fontFamily = styles.fontFamily;
    menu.style.colorScheme = styles.colorScheme;
    const { backgroundColor, color } = menuColors(anchor);
    menu.style.setProperty("--fastdm-surface", backgroundColor);
    menu.style.setProperty("--fastdm-ink", color);
    menu.lang = locale;
    menu.dir = locale === "ar" ? "rtl" : "ltr";
    menu._anchor = anchor;
    menu.innerHTML = buildMenuHtml(options.includeStreams);
    for (const label of menu.querySelectorAll("[data-message]")) {
      label.textContent = message(label.dataset.message);
    }
    const streams = sniffedStreams.slice(0, 6);
    for (const button of menu.querySelectorAll(".fastdm-opt")) {
      button.type = "button";
      const stream = streams[Number(button.dataset.idx)];
      if (stream) {
        const kind = { HLS: "streamHls", DASH: "streamDash", AUDIO: "streamAudio" }[stream.kind] || "streamVideo";
        button.querySelector("span").textContent = `${message(kind)} ${number.format(Number(button.dataset.idx) + 1)}`;
      }
      button.addEventListener("click", (event) => {
        event.stopPropagation();
        closePortalMenu(true);
        if (getOptions().url !== options.url) return;
        const url = options.preferStream && button.dataset.open ? streams[0]?.url || options.url : options.url;
        triggerDownload({
          url: stream?.url || url,
          referer: stream?.referer,
          mode: button.dataset.mode,
          quality: button.dataset.quality,
          open_only: button.dataset.open === "true"
        });
      });
    }

    menu.hidden = false;
    anchor.setAttribute("aria-expanded", "true");
    displayResolutions(menu, anchor, options, getOptions);
    positionMenu(menu, anchor);
    menu.querySelector("button")?.focus({ preventScroll: true });
  }

  function createDownloadButton(variant, getOptions) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "fastdm-trigger";
    button.dataset.variant = variant;
    button.title = chrome.i18n.getMessage("downloadWithApp");
    button.setAttribute("aria-label", button.title);
    button.setAttribute("aria-controls", "fastdm-portal-menu");
    button.setAttribute("aria-expanded", "false");
    button.innerHTML = `${ICONS.logo}<span class="fastdm-trigger-label"></span>`;
    button.lastElementChild.textContent = chrome.i18n.getMessage("downloadLabel");
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const options = getOptions();
      if (options.url) openPortalMenu(button, getOptions, options);
    });
    return button;
  }

  function removeButton(id) {
    const button = document.getElementById(id);
    if (button && document.getElementById("fastdm-portal-menu")?._anchor === button) closePortalMenu();
    button?.remove();
  }

  function mountYouTubeNative() {
    const actionsBar = document.querySelector("ytd-watch-metadata #top-level-buttons-computed, #actions #top-level-buttons-computed");
    if (!actionsBar) return false;
    if (!actionsBar.querySelector(`#${YT_WRAP_ID}`)) {
      const button = createDownloadButton("youtube", () => ({ url: currentPlayingVideo() ? location.href : "" }));
      button.id = YT_WRAP_ID;
      const { backgroundColor, color } = menuColors(actionsBar);
      button.style.setProperty("--fastdm-yt-surface", backgroundColor);
      button.style.setProperty("--fastdm-yt-ink", color);
      actionsBar.appendChild(button);
    }
    return true;
  }

  function currentPlayingVideo() {
    if (!matchesHost("youtube.com")) return playingVideo();
    if (isYouTubeWatch()) {
      const player = document.querySelector("ytd-watch-flexy #movie_player, #movie_player");
      return player && !player.classList.contains("ad-showing") ? playingVideo(player) : null;
    }
    if (/^\/shorts\/[^/]+/.test(location.pathname)) {
      return playingVideo(document.querySelector("ytd-reel-video-renderer[is-active]") || document);
    }
    return null;
  }

  function ensureUI() {
    const video = currentPlayingVideo();
    const watch = isYouTubeWatch();
    const isYouTube = matchesHost("youtube.com");
    const hasMediaButton = mountMediaButtons(isYouTube ? null : video);
    if (!watch || !video) removeButton(YT_WRAP_ID);
    const hasWatchButton = watch && video && mountYouTubeNative();
    const isX = matchesHost("x.com") || matchesHost("twitter.com");
    if (!video || hasMediaButton || hasWatchButton || isX || isSocialFeed()
        || (!isYouTube && !canAttachPageStreams())) {
      removeButton(FLOAT_ID);
      return;
    }
    const existing = document.getElementById(FLOAT_ID);
    if (existing?._media === video) return;
    removeButton(FLOAT_ID);
    const button = createDownloadButton("floating", () => ({
      url: currentPlayingVideo() === video ? location.href : "",
      includeStreams: !isYouTube,
      preferStream: !isYouTube
    }));
    button.id = FLOAT_ID;
    button._media = video;
    document.body.appendChild(button);
  }

  for (const eventName of ["playing", "pause", "ended", "emptied", "seeking", "seeked", "waiting", "error"]) {
    document.addEventListener(eventName, (event) => {
      if (event.target instanceof HTMLVideoElement) ensureUI();
    }, true);
  }

  let captureFileLinks = false;
  let captureSettingChanged = false;
  const submittedLinks = new Set();
  chrome.storage.local.onChanged.addListener((changes) => {
    if (!changes.captureDownloads) return;
    captureSettingChanged = true;
    captureFileLinks = changes.captureDownloads.newValue ?? true;
  });
  chrome.storage.local.get({ captureDownloads: true }).then(({ captureDownloads }) => {
    if (!captureSettingChanged) captureFileLinks = captureDownloads;
  }).catch(() => {});

  window.addEventListener("click", (event) => {
    if (!captureFileLinks || !event.isTrusted || event.defaultPrevented || event.button !== 0
        || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const anchor = event.composedPath().find((node) => node instanceof HTMLAnchorElement && node.hasAttribute("href"));
    if (!anchor || (anchor.target && anchor.target !== "_self")
        || (!anchor.target && document.querySelector("base[target]:not([target='_self'])"))) return;
    const url = new URL(anchor.href);
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) return;
    const explicit = anchor.hasAttribute("download");
    if (!explicit && !/\.(?:exe|msi|msix|msixbundle|appx|appxbundle|apk|bin|iso|zip|rar|7z|tar|gz|bz2|xz|zst)$/i.test(url.pathname)) return;

    event.preventDefault();
    if (submittedLinks.has(url.href)) return;
    submittedLinks.add(url.href);
    const fallback = document.createElement("a");
    fallback.href = url.href;
    for (const name of ["download", "referrerpolicy", "rel"]) {
      if (anchor.hasAttribute(name)) fallback.setAttribute(name, anchor.getAttribute(name));
    }
    chrome.runtime.sendMessage({
      type: "FASTDM_DIRECT_DOWNLOAD_LINK",
      url: url.href,
      explicit,
      filename: explicit ? anchor.download : undefined,
      omitReferer: anchor.relList.contains("noreferrer") || anchor.referrerPolicy === "no-referrer"
    }, (response) => {
      submittedLinks.delete(url.href);
      if (chrome.runtime.lastError || !response?.ok) fallback.click();
    });
  });

  document.addEventListener("click", (event) => {
    if (!event.target.closest?.("#fastdm-portal-menu")) closePortalMenu();
  });
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && document.getElementById("fastdm-portal-menu")?._anchor) {
      event.stopPropagation();
      closePortalMenu(true);
    }
  }, true);
  let scrollFrame = 0;
  window.addEventListener("scroll", (event) => {
    if (event.target.id !== "fastdm-portal-menu") {
      closePortalMenu();
      if (!scrollFrame) {
        scrollFrame = requestAnimationFrame(() => {
          scrollFrame = 0;
          ensureUI();
        });
      }
    }
  }, true);
  window.addEventListener("resize", () => {
    closePortalMenu();
    ensureUI();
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
      showToast(message("launchingApp"));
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
    closePortalMenu();
    removeButton(YT_WRAP_ID);
    ensureUI();
  });

  let lastUrl = location.href;
  setInterval(() => {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      sniffedStreams = [];
      closePortalMenu();
      removeButton(YT_WRAP_ID);
    }
    ensureUI();
  }, 1400);
})();
