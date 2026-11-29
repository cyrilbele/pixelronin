(() => {
  const play = document.getElementById("play");
  const signal = () =>
    parent.postMessage(
      {
        pixelronin: "transport",
        status: document.getElementById("status").textContent,
        playing: document.body.classList.contains("playing"),
        muted:
          document.getElementById("mute").getAttribute("aria-pressed") ===
          "true",
      },
      "*",
    );
  const ready = () => {
    if (document.body.dataset.studio === "play") play.click();
    parent.postMessage({ pixelronin: "ready" }, "*");
    signal();
  };
  if (play.disabled)
    window.addEventListener("pixelronin-loaded", ready, { once: true });
  else ready();
  new MutationObserver(signal).observe(document.getElementById("status"), {
    childList: true,
    subtree: true,
  });
  window.addEventListener("message", (event) => {
    if (event.source !== parent || !event.data) return;
    if (
      event.data.pixelronin === "pause" &&
      document.body.classList.contains("playing")
    )
      play.click();
    if (event.data.pixelronin === "togglePlay") play.click();
    if (event.data.pixelronin === "reset")
      document.getElementById("reset").click();
    if (event.data.pixelronin === "sound") {
      document.getElementById("mute").click();
      signal();
    }
    if (event.data.pixelronin === "focus")
      document.getElementById("canvas").focus();
  });
})();
