(() => {
  const heights = {
    tiny: 144, small: 240, medium: 360, large: 480, hd720: 720,
    hd1080: 1080, hd1440: 1440, hd2160: 2160, hd2880: 2880, hd4320: 4320
  };

  document.addEventListener("fastdm-youtube-resolutions-request", (event) => {
    const videoId = new URLSearchParams(location.search).get("v");
    if (!videoId || videoId !== event.detail) return;

    const player = document.getElementById("movie_player");
    if (!player) return;

    let response;
    let data;
    try { response = player.getPlayerResponse?.(); } catch {}
    try { data = player.getVideoData?.(); } catch {}
    if ((data?.video_id || response?.videoDetails?.videoId) !== videoId) return;

    const resolutions = new Map();
    if (response?.videoDetails?.videoId === videoId) {
      for (const format of [
        ...(response.streamingData?.formats || []),
        ...(response.streamingData?.adaptiveFormats || [])
      ]) {
        if (!format.mimeType?.startsWith("video/") || format.drmFamilies?.length) continue;
        const { width, height } = format;
        if (Number.isInteger(width) && Number.isInteger(height) && width > 0 && height > 0) {
          resolutions.set(`${width}x${height}`, [width, height]);
        }
      }
    }

    let levels = [];
    try { levels = player.getAvailableQualityLevels?.() || []; } catch {}
    if (!levels.length) {
      try { levels = [player.getPlaybackQuality?.()]; } catch {}
    }
    const tiers = Array.isArray(levels) ? levels.map((level) => heights[level]).filter(Number.isInteger) : [];
    document.dispatchEvent(new CustomEvent("fastdm-youtube-resolutions-result", {
      detail: { resolutions: [...resolutions.values()], tiers }
    }));
  });
})();
