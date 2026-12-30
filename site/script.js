const SCREENS = [
  {
    src: "assets/desktop.png",
    alt: "Mumina desktop client showing channels, active voice room, music bar, and persistent chat",
    title: "Mumina — Voice & Chat",
    tag: "Desktop Client",
    heading: "Low-latency voice & persistent chat",
    desc: "One compact window puts channels, voice meters, active screen shares, music playback, and full chat history right where you expect them.",
    bullets: [
      "Opus over QUIC unreliable datagrams",
      "On-device DPDFNet noise cancellation & echo cancel",
      "Replies, pins, mentions, reactions & custom emoji",
      "Watch videos together or download attachments",
    ],
  },
  {
    src: "assets/files.png",
    alt: "Mumina Files window showing a shared folder tree, photo thumbnails, and file details",
    title: "Mumina — Shared Files",
    tag: "Files & Folders",
    heading: "Shared folder trees that just work",
    desc: "Every file posted in chat shows up here, and you can organize shared libraries into nested folders with thumbnails and details.",
    bullets: [
      "Channel folder tree with upload counts and sizes",
      "Image and video previews with instant viewer",
      "Interrupted uploads and downloads resume cleanly",
      "Server-side size limits, quotas & safe filenames",
    ],
  },
  {
    src: "assets/music.png",
    alt: "Mumina Music Jukebox showing playlists with cover art and playback controls",
    title: "Mumina — Music Jukebox",
    tag: "Music Bot",
    heading: "Playlists with cover art for the channel",
    desc: "Queue tracks or paste links, save shared playlists, and control playback from any connected client without leaving voice.",
    bullets: [
      "Browse playlists, artists, albums, songs & history",
      "Auto-generated collage cover art & live progress bar",
      "Search your library or paste a link to queue",
      "Powered by the bundled mumina-music-bot binary",
    ],
  },
  {
    src: "assets/mobile.png",
    alt: "Mumina Android client showing channels, active voice room, and touch controls",
    title: "Mumina — Android",
    tag: "Android Client",
    heading: "Full native client in your pocket",
    desc: "Same Rust + Slint codebase compiled natively for arm64-v8a Android with touch layouts, background voice, and screen sharing.",
    bullets: [
      "Touch-first bottom tabs for Channels, Chat, Files, Music & Settings",
      "Hardware H.264 screen sharing from your phone",
      "Captures app audio on Android 10+",
      "No WebView or Electron — native Slint UI",
    ],
  },
];

let currentIndex = 0;

const tabs = Array.from(document.querySelectorAll(".tab[data-tab]"));
const imgEl = document.getElementById("showcase-img");
const titleEl = document.getElementById("showcase-title");
const tagEl = document.getElementById("showcase-tag");
const headingEl = document.getElementById("showcase-heading");
const descEl = document.getElementById("showcase-desc");
const bulletsEl = document.getElementById("showcase-bullets");
const counterEl = document.getElementById("showcase-counter");

function selectScreen(index) {
  currentIndex = (index + SCREENS.length) % SCREENS.length;
  const s = SCREENS[currentIndex];

  imgEl.style.opacity = "0";
  setTimeout(() => {
    imgEl.src = s.src;
    imgEl.alt = s.alt;
    imgEl.style.opacity = "1";
  }, 90);

  titleEl.textContent = s.title;
  tagEl.textContent = s.tag;
  headingEl.textContent = s.heading;
  descEl.textContent = s.desc;
  counterEl.textContent = `Screen ${currentIndex + 1} of ${SCREENS.length}`;

  bulletsEl.innerHTML = "";
  for (const text of s.bullets) {
    const li = document.createElement("li");
    li.textContent = text;
    bulletsEl.appendChild(li);
  }

  tabs.forEach((t, i) => {
    const active = i === currentIndex;
    t.classList.toggle("is-active", active);
    t.setAttribute("aria-selected", String(active));
  });
}

tabs.forEach((tab) => {
  tab.addEventListener("click", () => selectScreen(Number(tab.dataset.tab)));
});

document.getElementById("showcase-prev").addEventListener("click", () => selectScreen(currentIndex - 1));
document.getElementById("showcase-next").addEventListener("click", () => selectScreen(currentIndex + 1));

// Lightbox
const lightbox = document.getElementById("lightbox");
const lbImg = document.getElementById("lightbox-img");
const lbCaption = document.getElementById("lightbox-caption");
let lbIndex = 0;

function openLightbox(index) {
  lbIndex = (index + SCREENS.length) % SCREENS.length;
  const s = SCREENS[lbIndex];
  lbImg.src = s.src;
  lbImg.alt = s.alt;
  lbCaption.textContent = s.title;
  lightbox.hidden = false;
  document.body.style.overflow = "hidden";
}

function closeLightbox() {
  lightbox.hidden = true;
  document.body.style.overflow = "";
}

document.getElementById("showcase-zoom").addEventListener("click", () => openLightbox(currentIndex));
document.querySelectorAll("[data-lightbox]").forEach((el) => {
  el.addEventListener("click", () => openLightbox(Number(el.dataset.lightbox)));
});

document.getElementById("lb-prev").addEventListener("click", () => openLightbox(lbIndex - 1));
document.getElementById("lb-next").addEventListener("click", () => openLightbox(lbIndex + 1));
lightbox.querySelectorAll("[data-close]").forEach((el) => el.addEventListener("click", closeLightbox));

document.addEventListener("keydown", (e) => {
  if (lightbox.hidden) return;
  if (e.key === "Escape") closeLightbox();
  if (e.key === "ArrowLeft") openLightbox(lbIndex - 1);
  if (e.key === "ArrowRight") openLightbox(lbIndex + 1);
});

// Copy buttons
document.querySelectorAll(".copy-btn[data-copy]").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const target = document.getElementById(btn.dataset.copy);
    if (!target) return;
    try {
      await navigator.clipboard.writeText(target.textContent.trim());
      const prev = btn.textContent;
      btn.textContent = "Copied!";
      setTimeout(() => {
        btn.textContent = prev;
      }, 1400);
    } catch {
      btn.textContent = "Copy failed";
    }
  });
});
