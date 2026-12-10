const TEXT_KEY = "notch.prompter.text";
const SPEED_KEY = "notch.prompter.speed";
const DEFAULT_SPEED = 40;
const MIN_SPEED = 10;
const MAX_SPEED = 120;

export function initPrompterPage(): void {
  const page = document.querySelector<HTMLElement>(".p-prompter");
  const input = document.getElementById("tp-input") as HTMLTextAreaElement | null;
  const view = document.getElementById("tp-view");
  const copy = document.getElementById("tp-copy");
  const toggleButton = document.getElementById("tp-toggle") as HTMLButtonElement | null;
  const resetButton = document.getElementById("tp-reset") as HTMLButtonElement | null;
  const editButton = document.getElementById("tp-edit") as HTMLButtonElement | null;
  const doneButton = document.getElementById("tp-done") as HTMLButtonElement | null;
  const speedInput = document.getElementById("tp-speed") as HTMLInputElement | null;
  const speedValue = document.getElementById("tp-speed-value");
  if (!page || !input || !view || !copy || !toggleButton || !resetButton || !editButton || !doneButton || !speedInput || !speedValue) {
    throw new Error("Markup halaman Prompter tidak lengkap.");
  }

  const read = (key: string): string => {
    try {
      return localStorage.getItem(key) ?? "";
    } catch (error) {
      console.warn("Preferensi Prompter tidak dapat dibaca:", error);
      return "";
    }
  };
  const save = (key: string, value: string) => {
    try {
      localStorage.setItem(key, value);
    } catch (error) {
      console.warn("Preferensi Prompter tidak dapat disimpan:", error);
    }
  };

  input.value = read(TEXT_KEY);
  const storedSpeed = Number(read(SPEED_KEY));
  speedInput.value = String(Number.isFinite(storedSpeed) && storedSpeed >= MIN_SPEED && storedSpeed <= MAX_SPEED
    ? storedSpeed
    : DEFAULT_SPEED);
  copy.textContent = input.value;

  let frame = 0;
  let lastFrameTime = 0;
  let running = false;
  let scrollPos = 0;
  let lastAppliedScrollTop = 0;

  const speed = () => Number(speedInput.value);
  const paintSpeed = () => {
    speedValue.textContent = `${speed()} px/dtk`;
  };
  const setRunning = (next: boolean) => {
    running = next;
    (window as Window & { __PROMPTER_RUNNING__?: boolean }).__PROMPTER_RUNNING__ = running;
    toggleButton.textContent = running ? "Jeda" : "Mulai";
    if (!running) {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      lastFrameTime = 0;
    } else {
      scrollPos = view.scrollTop;
      lastAppliedScrollTop = view.scrollTop;
    }
  };
  const tick = (time: number) => {
    if (!running) return;
    if (lastFrameTime === 0) lastFrameTime = time;
    const elapsed = Math.min(0.1, (time - lastFrameTime) / 1000);
    lastFrameTime = time;
    if (Math.abs(view.scrollTop - lastAppliedScrollTop) > 2) {
      scrollPos = view.scrollTop;
    }
    scrollPos += speed() * elapsed;
    view.scrollTop = scrollPos;
    lastAppliedScrollTop = view.scrollTop;
    if (view.scrollTop + view.clientHeight >= view.scrollHeight - 1) {
      setRunning(false);
      return;
    }
    frame = requestAnimationFrame(tick);
  };

  const setMode = (mode: "play" | "setup") => {
    page.dataset.mode = mode;
    if (mode === "setup") {
      setRunning(false);
      input.focus();
    }
  };

  paintSpeed();
  setMode("play");
  editButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    setMode("setup");
  });
  doneButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    setMode("play");
  });
  input.addEventListener("input", () => {
    setRunning(false);
    copy.textContent = input.value;
    view.scrollTop = 0;
    save(TEXT_KEY, input.value);
  });
  speedInput.addEventListener("input", () => {
    paintSpeed();
    save(SPEED_KEY, speedInput.value);
  });
  toggleButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    if (running) {
      setRunning(false);
      return;
    }
    if (!input.value.trim()) {
      setMode("setup");
      return;
    }
    if (view.scrollTop + view.clientHeight >= view.scrollHeight - 1) {
      view.scrollTop = 0;
    }
    setRunning(true);
    frame = requestAnimationFrame(tick);
  });
  resetButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    setRunning(false);
    view.scrollTop = 0;
  });
}
