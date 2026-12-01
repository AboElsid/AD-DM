const message = (name) => chrome.i18n.getMessage(name);
const locale = chrome.i18n.getUILanguage().startsWith("ar") ? "ar" : "en";
document.documentElement.lang = locale;
document.documentElement.dir = locale === "ar" ? "rtl" : "ltr";
document.title = message("appName");
for (const label of document.querySelectorAll("[data-message]")) {
  label.textContent = message(label.dataset.message);
}

const statusEl = document.getElementById("status");
const statusText = document.getElementById("status-text");

chrome.runtime.sendMessage({ type: "FASTDM_PING" }, (res) => {
  if (res?.ok) {
    statusText.textContent = message("appConnected");
    statusEl.className = "ok";
  } else {
    statusText.textContent = message("appDisconnected");
    statusEl.className = "err";
  }
});

async function sendCurrentTab(mode) {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!/^https?:\/\//.test(tab?.url || "")) return;
  const playing = await chrome.tabs.sendMessage(tab.id, { type: "FASTDM_MEDIA_PAGE" }).catch(() => null);
  chrome.runtime.sendMessage(
    {
      type: "FASTDM_DOWNLOAD",
      payload: {
        url: playing?.url || tab.url,
        mode,
        quality: "Best Available",
        title: tab.title || "",
        referer: tab.url,
        page_url: tab.url
      }
    },
    (res) => {
      if (res?.ok) {
        statusText.textContent = message("queued");
        statusEl.className = "ok";
      } else {
        statusText.textContent = message("downloadFailed");
        statusEl.className = "err";
      }
    }
  );
}

document.getElementById("dl-video").addEventListener("click", () => sendCurrentTab("Auto / Video (MP4)"));
document.getElementById("dl-mp3").addEventListener("click", () => sendCurrentTab("Audio (MP3)"));

const capture = document.getElementById("capture-downloads");
document.getElementById("capture-label").textContent = message("captureDownloads");
chrome.storage.local.get({ captureDownloads: true }).then(({ captureDownloads }) => {
  capture.checked = captureDownloads;
  capture.disabled = false;
}).catch(() => {});
capture.addEventListener("change", () => {
  const requested = capture.checked;
  chrome.storage.local.set({ captureDownloads: requested }).catch(() => { capture.checked = !requested; });
});

async function listTabStreams() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (tab?.id == null || !/^https?:\/\//.test(tab.url || "")) return;
  const section = document.getElementById("detected");
  const list = document.getElementById("streams");
  const empty = document.getElementById("streams-empty");
  document.getElementById("detected-title").textContent = message("streamHeading");
  empty.textContent = message("streamsEmpty");
  section.hidden = false;

  async function renderStreams() {
    const response = await chrome.runtime.sendMessage({ type: "FASTDM_GET_STREAMS", tabId: tab.id });
    const streams = response?.streams || [];
    list.replaceChildren();
    empty.hidden = streams.length !== 0;
    for (const stream of streams) {
      const button = document.createElement("button");
      const kind = document.createElement("span");
      const meta = document.createElement("small");
      kind.textContent = message({ HLS: "streamHls", DASH: "streamDash", AUDIO: "streamAudio" }[stream.kind] || "streamVideo");
      meta.textContent = [
        stream.height ? (locale === "ar" ? `${new Intl.NumberFormat(locale).format(stream.height)} بكسل` : `${stream.height}p`) : message("streamUnknownQuality"),
        stream.size ? formatStreamSize(stream.size, locale) : message("streamUnknownSize"),
      ].join(" · ");
      button.append(kind, meta);
      button.onclick = async () => {
        button.disabled = true;
        try {
          const result = await chrome.runtime.sendMessage({
            type: "FASTDM_DOWNLOAD",
            payload: {
              url: stream.url,
              mode: ["HLS", "DASH"].includes(stream.kind) ? "Auto / Video (MP4)" : "Direct File (8x)",
              title: tab.title || "",
              referer: tab.url,
              page_url: tab.url,
            },
          });
          statusText.textContent = message(result?.ok ? "streamQueued" : "streamQueueError");
          statusEl.className = result?.ok ? "ok" : "err";
        } catch {
          statusText.textContent = message("streamQueueError");
          statusEl.className = "err";
        } finally {
          button.disabled = false;
        }
      };
      list.append(button);
    }
  }

  chrome.storage.session.onChanged.addListener((changes) => {
    if (Object.hasOwn(changes, `streams:${tab.id}`)) void renderStreams().catch(() => {});
  });
  await renderStreams();
}

function formatStreamSize(size, locale) {
  const unit = size >= 1024 ** 3 ? "gigabyte" : size >= 1024 ** 2 ? "megabyte"
    : size >= 1024 ? "kilobyte" : "byte";
  const exponent = ["byte", "kilobyte", "megabyte", "gigabyte"].indexOf(unit);
  return new Intl.NumberFormat(locale, { style: "unit", unit, maximumFractionDigits: 1 })
    .format(size / 1024 ** exponent);
}

void listTabStreams().catch(() => {});
