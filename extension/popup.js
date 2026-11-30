const statusEl = document.getElementById("status");
const statusText = document.getElementById("status-text");

chrome.runtime.sendMessage({ type: "FASTDM_PING" }, (res) => {
  if (res?.ok) {
    statusText.textContent = "Connected to AD-DM App";
    statusEl.className = "ok";
  } else {
    statusText.textContent = "App not running — open run.bat";
    statusEl.className = "err";
  }
});

async function sendCurrentTab(mode) {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab?.url) return;
  chrome.runtime.sendMessage(
    {
      type: "FASTDM_DOWNLOAD",
      payload: {
        url: tab.url,
        mode,
        quality: "Best Available",
        title: tab.title || "",
        referer: tab.url,
        page_url: tab.url
      }
    },
    (res) => {
      if (res?.ok) {
        statusText.textContent = "Added to AD-DM Queue";
        statusEl.className = "ok";
      } else {
        statusText.textContent = res?.error || "Failed — open run.bat";
        statusEl.className = "err";
      }
    }
  );
}

document.getElementById("dl-video").addEventListener("click", () => sendCurrentTab("Auto / Video (MP4)"));
document.getElementById("dl-mp3").addEventListener("click", () => sendCurrentTab("Audio (MP3)"));
