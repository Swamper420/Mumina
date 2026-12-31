for (const switcher of document.querySelectorAll(".switcher")) {
  switcher.hidden = false;
  const options = switcher.querySelectorAll("[aria-controls]");
  for (const button of options) {
    button.addEventListener("click", () => {
      for (const option of options) {
        const selected = option === button;
        option.setAttribute("aria-pressed", String(selected));
        document.getElementById(option.getAttribute("aria-controls")).hidden = !selected;
      }
    });
  }
}

// The trailer plays only while it is on screen, and waits for a click if the
// visitor prefers less motion or saves data. Without this script it has the browser's controls.
const trailer = document.getElementById("trailer");
const play = document.getElementById("play");
let wanted = !matchMedia("(prefers-reduced-motion: reduce)").matches && !navigator.connection?.saveData;
let visible = false;
trailer.controls = false;
play.hidden = false;

function update() {
  if (wanted && visible) trailer.play().catch(() => {});
  else trailer.pause();
}
function label() {
  play.querySelector("span").textContent = trailer.paused ? "Play trailer" : "Pause";
  play.querySelector("img").src = `assets/icons/${trailer.paused ? "play" : "pause"}.svg`;
}
function toggle() {
  wanted = trailer.paused;
  update();
}
play.addEventListener("click", toggle);
trailer.addEventListener("click", toggle);
trailer.addEventListener("play", label);
trailer.addEventListener("pause", label);
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting;
  update();
}, { threshold: 0.25 }).observe(trailer);

// The screenshot links also work on their own if the script can't load.
const shots = Array.from(document.querySelectorAll(".shot"));
const canTilt = matchMedia("(hover: hover) and (pointer: fine) and (prefers-reduced-motion: no-preference)");
for (const shot of shots) {
  shot.addEventListener("pointermove", event => {
    if (!canTilt.matches || event.pointerType === "touch") return;
    const box = shot.getBoundingClientRect();
    const x = (event.clientX - box.left) / box.width;
    const y = (event.clientY - box.top) / box.height;
    shot.style.setProperty("--pitch", `${(0.5 - y) * 7}deg`);
    shot.style.setProperty("--yaw", `${(x - 0.5) * 9}deg`);
  });
}

const viewer = document.querySelector("dialog");
const full = document.getElementById("full");
const caption = document.getElementById("caption");
let current = 0;

function show(index) {
  current = (index + shots.length) % shots.length;
  const shot = shots[current];
  full.src = shot.href;
  full.alt = shot.querySelector("img").alt;
  caption.textContent = shot.dataset.title;
  if (!viewer.open) viewer.showModal();
}

shots.forEach((shot, index) => {
  shot.addEventListener("click", event => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    show(index);
  });
});

document.getElementById("enlarge").onclick = () => show(shots.indexOf(document.querySelector(".preview .shot:not([hidden])")));
document.getElementById("previous").onclick = () => show(current - 1);
document.getElementById("next").onclick = () => show(current + 1);
document.getElementById("close").onclick = () => viewer.close();
viewer.addEventListener("click", event => {
  if (event.target === viewer) viewer.close();
});
viewer.addEventListener("keydown", event => {
  if (event.key === "ArrowLeft") show(current - 1);
  if (event.key === "ArrowRight") show(current + 1);
});
