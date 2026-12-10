type Language = {
  code: string;
  name: string;
  targets: string[];
};

type Provider = "google" | "libre";

type TranslationResponse = {
  translatedText?: unknown;
  detectedLanguage?: { language?: unknown };
  error?: unknown;
};

const PROVIDER_KEY = "notch.translate.provider";
const ENDPOINT_KEY = "notch.translate.endpoint";
const SOURCE_KEY = "notch.translate.source";
const TARGET_KEY = "notch.translate.target";
const DEFAULT_PROVIDER: Provider = "google";
const DEFAULT_ENDPOINT = "https://libretranslate.com";
const GOOGLE_ENDPOINT = "https://translate.googleapis.com/translate_a/single";
const OUTPUT_PLACEHOLDER = "Hasil terjemahan akan muncul di sini.";

const GOOGLE_LANGUAGE_LIST: Array<[string, string]> = [
  ["af", "Afrikaans"],
  ["ar", "Arabic"],
  ["bn", "Bengali"],
  ["zh-CN", "Chinese (Simplified)"],
  ["zh-TW", "Chinese (Traditional)"],
  ["cs", "Czech"],
  ["da", "Danish"],
  ["nl", "Dutch"],
  ["en", "English"],
  ["tl", "Filipino"],
  ["fi", "Finnish"],
  ["fr", "French"],
  ["de", "German"],
  ["el", "Greek"],
  ["he", "Hebrew"],
  ["hi", "Hindi"],
  ["hu", "Hungarian"],
  ["id", "Indonesian"],
  ["it", "Italian"],
  ["ja", "Japanese"],
  ["jv", "Javanese"],
  ["ko", "Korean"],
  ["ms", "Malay"],
  ["no", "Norwegian"],
  ["pl", "Polish"],
  ["pt", "Portuguese"],
  ["ro", "Romanian"],
  ["ru", "Russian"],
  ["es", "Spanish"],
  ["su", "Sundanese"],
  ["sv", "Swedish"],
  ["ta", "Tamil"],
  ["th", "Thai"],
  ["tr", "Turkish"],
  ["uk", "Ukrainian"],
  ["vi", "Vietnamese"],
];

const GOOGLE_LANGUAGES: Language[] = GOOGLE_LANGUAGE_LIST
  .map(([code, name]) => ({ code, name, targets: [] }))
  .sort((a, b) => a.name.localeCompare(b.name));

function requireElement<T extends HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`Markup halaman Translate tidak lengkap (#${id}).`);
  return element as T;
}

export function initTranslatePage(): void {
  const pageEl = document.querySelector<HTMLElement>(".p-translate");
  if (!pageEl) throw new Error("Markup halaman Translate tidak lengkap (.p-translate).");
  const page: HTMLElement = pageEl;

  const providerSelect = requireElement<HTMLSelectElement>("tr-provider");
  const providerNote = requireElement<HTMLElement>("tr-provider-note");
  const settingsToggle = requireElement<HTMLButtonElement>("tr-settings-toggle");
  const settingsPanel = requireElement<HTMLElement>("tr-settings-panel");
  const endpointInput = requireElement<HTMLInputElement>("tr-endpoint");
  const apiKeyInput = requireElement<HTMLInputElement>("tr-api-key");
  const sourceSelect = requireElement<HTMLSelectElement>("tr-source");
  const targetSelect = requireElement<HTMLSelectElement>("tr-target");
  const input = requireElement<HTMLTextAreaElement>("tr-input");
  const output = requireElement<HTMLElement>("tr-output");
  const status = requireElement<HTMLElement>("tr-status");
  const loadButton = requireElement<HTMLButtonElement>("tr-load");
  const submitButton = requireElement<HTMLButtonElement>("tr-submit");
  const swapButton = requireElement<HTMLButtonElement>("tr-swap");
  const copyButton = requireElement<HTMLButtonElement>("tr-copy");
  const clearButton = requireElement<HTMLButtonElement>("tr-clear");

  const readPreference = (key: string) => {
    try {
      return localStorage.getItem(key) ?? "";
    } catch (error) {
      console.warn("Preferensi Translate tidak dapat dibaca:", error);
      return "";
    }
  };
  const savePreference = (key: string, value: string) => {
    try {
      localStorage.setItem(key, value);
    } catch (error) {
      console.warn("Preferensi Translate tidak dapat disimpan:", error);
    }
  };

  const storedProvider = readPreference(PROVIDER_KEY);
  let provider: Provider = storedProvider === "libre" ? "libre" : DEFAULT_PROVIDER;
  providerSelect.value = provider;
  endpointInput.value = readPreference(ENDPOINT_KEY) || DEFAULT_ENDPOINT;

  let languages: Language[] = [];
  let loadedEndpoint = "";
  let languageRequest: Promise<void> | null = null;
  let translating = false;
  let hasResult = false;
  let lastDetectedSource = "";
  let copyResetTimer = 0;

  const setStatus = (message: string, state: "" | "ok" | "error" = "") => {
    status.textContent = message;
    if (state) status.dataset.state = state;
    else delete status.dataset.state;
  };

  const syncActionButtons = () => {
    clearButton.disabled = !input.value && !hasResult;
    copyButton.disabled = !hasResult;
  };

  const setOutput = (text: string | null) => {
    if (text) {
      hasResult = true;
      output.textContent = text;
      output.classList.remove("is-empty");
    } else {
      hasResult = false;
      output.textContent = OUTPUT_PLACEHOLDER;
      output.classList.add("is-empty");
    }
    syncActionButtons();
  };

  function baseUrl(): string {
    const url = new URL(endpointInput.value.trim());
    if (url.protocol !== "https:" && url.protocol !== "http:") {
      throw new Error("Endpoint harus menggunakan HTTP atau HTTPS.");
    }
    if (url.username || url.password || url.search || url.hash) {
      throw new Error("Endpoint tidak boleh berisi kredensial, query, atau hash.");
    }
    return `${url.origin}${url.pathname.replace(/\/+$/, "")}`;
  }

  function apiUrl(base: string, path: string): string {
    return new URL(path, `${base}/`).toString();
  }

  async function readJson(response: Response): Promise<unknown> {
    const raw = await response.text();
    let data: unknown;
    try {
      data = JSON.parse(raw);
    } catch {
      throw new Error(`Respons server tidak valid (HTTP ${response.status}).`);
    }
    if (!response.ok) {
      const error = data && typeof data === "object" && "error" in data
        ? String((data as { error: unknown }).error)
        : `HTTP ${response.status}`;
      throw new Error(error);
    }
    return data;
  }

  function fillSelect(select: HTMLSelectElement, values: Array<[string, string]>, placeholder?: [string, string]): void {
    const previous = select.value;
    select.replaceChildren();
    if (placeholder) select.add(new Option(placeholder[0], placeholder[1]));
    for (const [label, value] of values) select.add(new Option(label, value));
    if (values.some(([, value]) => value === previous)) select.value = previous;
  }

  function updateTargets(preferred = targetSelect.value): void {
    const selectedSource = sourceSelect.value;
    const supportedCodes = provider === "google" || selectedSource === "auto"
      ? null
      : new Set(languages.find((language) => language.code === selectedSource)?.targets ?? []);
    const available = languages.filter((language) => !supportedCodes || supportedCodes.has(language.code));
    fillSelect(targetSelect, available.map((language) => [`${language.name} (${language.code})`, language.code]));
    targetSelect.disabled = available.length === 0;
    if (available.some((language) => language.code === preferred)) {
      targetSelect.value = preferred;
    } else {
      const english = available.find((language) => language.code === "en");
      const indonesian = available.find((language) => language.code === "id");
      targetSelect.value = english?.code ?? indonesian?.code ?? available[0]?.code ?? "";
    }
    savePreference(TARGET_KEY, targetSelect.value);
  }

  function applyGoogleLanguages(): void {
    languages = GOOGLE_LANGUAGES;
    loadedEndpoint = "google";
    fillSelect(
      sourceSelect,
      languages.map((language) => [`${language.name} (${language.code})`, language.code]),
      ["Deteksi otomatis", "auto"],
    );
    sourceSelect.disabled = false;
    const preferredSource = readPreference(SOURCE_KEY) || "auto";
    sourceSelect.value = preferredSource === "auto" || languages.some((language) => language.code === preferredSource)
      ? preferredSource
      : "auto";
    updateTargets(readPreference(TARGET_KEY) || "en");
  }

  function applyProvider(next: Provider): void {
    provider = next;
    page.dataset.provider = next;
    providerNote.textContent = next === "google" ? "Google Translate" : "LibreTranslate";
    savePreference(PROVIDER_KEY, next);
    if (next === "google") {
      applyGoogleLanguages();
      setStatus("Siap menerjemahkan.");
    } else {
      languages = [];
      loadedEndpoint = "";
      sourceSelect.disabled = true;
      targetSelect.disabled = true;
      setStatus("Muat bahasa dari endpoint LibreTranslate sebelum menerjemahkan.");
    }
  }

  async function loadLanguages(): Promise<void> {
    if (provider === "google") {
      applyGoogleLanguages();
      return;
    }
    let base: string;
    try {
      base = baseUrl();
    } catch (error) {
      setStatus(`Endpoint tidak valid: ${error instanceof Error ? error.message : String(error)}`, "error");
      throw error;
    }
    if (loadedEndpoint === base && languages.length > 0) return;
    if (languageRequest) return languageRequest;

    loadButton.disabled = true;
    setStatus("Memuat daftar bahasa…");
    languageRequest = (async () => {
      const controller = new AbortController();
      const timeout = window.setTimeout(() => controller.abort(), 15000);
      try {
        const response = await fetch(apiUrl(base, "languages"), {
          signal: controller.signal,
          cache: "no-store",
        });
        const data = await readJson(response);
        if (!Array.isArray(data)) throw new Error("Daftar bahasa dari server tidak valid.");
        const nextLanguages = data
          .filter((entry): entry is Record<string, unknown> => !!entry && typeof entry === "object")
          .map((entry) => ({
            code: typeof entry.code === "string" ? entry.code : "",
            name: typeof entry.name === "string" ? entry.name : "",
            targets: Array.isArray(entry.targets) ? entry.targets.filter((code): code is string => typeof code === "string") : [],
          }))
          .filter((language) => language.code && language.name)
          .sort((a, b) => a.name.localeCompare(b.name));
        if (nextLanguages.length === 0) throw new Error("Server tidak menyediakan bahasa yang didukung.");

        languages = nextLanguages;
        loadedEndpoint = base;
        fillSelect(sourceSelect, languages.map((language) => [`${language.name} (${language.code})`, language.code]), ["Deteksi otomatis", "auto"]);
        sourceSelect.disabled = false;
        const preferredSource = readPreference(SOURCE_KEY) || "auto";
        sourceSelect.value = preferredSource === "auto" || languages.some((language) => language.code === preferredSource)
          ? preferredSource
          : "auto";
        updateTargets(readPreference(TARGET_KEY));
        setStatus(`${languages.length} bahasa tersedia.`, "ok");
      } finally {
        window.clearTimeout(timeout);
      }
    })();

    try {
      await languageRequest;
    } catch (error) {
      languages = [];
      loadedEndpoint = "";
      sourceSelect.disabled = true;
      targetSelect.disabled = true;
      setStatus(`Gagal memuat bahasa: ${error instanceof Error ? error.message : String(error)}`, "error");
      throw error;
    } finally {
      languageRequest = null;
      loadButton.disabled = false;
    }
  }

  async function translateWithGoogle(text: string, source: string, target: string): Promise<{ translatedText: string; detectedLanguage?: string }> {
    const query = new URLSearchParams({
      client: "gtx",
      sl: source,
      tl: target,
      dt: "t",
      q: text,
    });
    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 30000);
    try {
      const response = await fetch(`${GOOGLE_ENDPOINT}?${query.toString()}`, {
        signal: controller.signal,
        cache: "no-store",
      });
      const data = await readJson(response);
      if (!Array.isArray(data) || !Array.isArray(data[0])) {
        throw new Error("Respons Google Translate tidak valid.");
      }
      const segments = (data[0] as unknown[])
        .map((segment) => (Array.isArray(segment) && typeof segment[0] === "string" ? segment[0] : ""))
        .join("");
      if (!segments) throw new Error("Hasil terjemahan kosong.");
      const detected = typeof data[2] === "string" ? data[2] : undefined;
      return { translatedText: segments, detectedLanguage: detected };
    } finally {
      window.clearTimeout(timeout);
    }
  }

  async function translateWithLibre(text: string, source: string, target: string): Promise<{ translatedText: string; detectedLanguage?: string }> {
    await loadLanguages();
    const base = baseUrl();
    const body = new URLSearchParams({
      q: text,
      source,
      target,
      format: "text",
    });
    if (apiKeyInput.value.trim()) body.set("api_key", apiKeyInput.value.trim());

    const controller = new AbortController();
    const timeout = window.setTimeout(() => controller.abort(), 30000);
    try {
      const response = await fetch(apiUrl(base, "translate"), {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded;charset=UTF-8" },
        body,
        signal: controller.signal,
      });
      const data = await readJson(response) as TranslationResponse;
      if (typeof data.translatedText !== "string") throw new Error("Hasil terjemahan dari server tidak valid.");
      const detected = data.detectedLanguage && typeof data.detectedLanguage.language === "string"
        ? data.detectedLanguage.language
        : undefined;
      return { translatedText: data.translatedText, detectedLanguage: detected };
    } finally {
      window.clearTimeout(timeout);
    }
  }

  async function translate(): Promise<void> {
    if (translating) return;
    if (!input.value.trim()) {
      setStatus("Masukkan teks yang ingin diterjemahkan.", "error");
      input.focus();
      return;
    }
    translating = true;
    submitButton.disabled = true;
    try {
      if (provider === "libre") await loadLanguages();
      if (!targetSelect.value) throw new Error("Pilih bahasa tujuan terlebih dahulu.");
      setStatus("Menerjemahkan…");
      const source = sourceSelect.value || "auto";
      const target = targetSelect.value;
      const result = provider === "google"
        ? await translateWithGoogle(input.value, source, target)
        : await translateWithLibre(input.value, source, target);
      setOutput(result.translatedText);
      lastDetectedSource = source === "auto" && result.detectedLanguage ? result.detectedLanguage : "";
      const detected = lastDetectedSource ? ` · terdeteksi: ${lastDetectedSource}` : "";
      setStatus(`Terjemahan selesai${detected}.`, "ok");
    } catch (error) {
      setStatus(`Gagal menerjemahkan: ${error instanceof Error ? error.message : String(error)}`, "error");
    } finally {
      translating = false;
      submitButton.disabled = false;
    }
  }

  applyProvider(provider);
  setOutput(null);

  settingsToggle.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    const open = settingsPanel.hidden;
    settingsPanel.hidden = !open;
    settingsToggle.setAttribute("aria-expanded", String(open));
  });
  providerSelect.addEventListener("change", () => {
    applyProvider(providerSelect.value === "libre" ? "libre" : "google");
  });
  loadButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    void loadLanguages().catch(() => undefined);
  });
  submitButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    void translate();
  });
  clearButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    input.value = "";
    lastDetectedSource = "";
    setOutput(null);
    setStatus("Siap menerjemahkan.");
    input.focus();
  });
  copyButton.addEventListener("click", async (event) => {
    event.preventDefault();
    event.stopPropagation();
    if (!hasResult || !output.textContent) return;
    try {
      await navigator.clipboard.writeText(output.textContent);
      copyButton.textContent = "Tersalin";
      window.clearTimeout(copyResetTimer);
      copyResetTimer = window.setTimeout(() => {
        copyButton.textContent = "Salin";
      }, 1500);
      setStatus("Hasil terjemahan disalin.", "ok");
    } catch {
      setStatus("Gagal menyalin ke clipboard.", "error");
    }
  });
  swapButton.addEventListener("click", (event) => {
    event.preventDefault();
    event.stopPropagation();
    const effectiveSource = sourceSelect.value === "auto" ? lastDetectedSource : sourceSelect.value;
    if (!languages.length || !effectiveSource || !targetSelect.value || !languages.some((l) => l.code === effectiveSource)) {
      setStatus("Pilih bahasa asal dan tujuan sebelum menukar bahasa.", "error");
      return;
    }
    const previousTarget = targetSelect.value;
    sourceSelect.value = previousTarget;
    updateTargets(effectiveSource);
    savePreference(SOURCE_KEY, sourceSelect.value);
    if (hasResult && output.textContent) {
      const prevInput = input.value;
      input.value = output.textContent;
      setOutput(prevInput || null);
    }
    lastDetectedSource = "";
    syncActionButtons();
  });
  input.addEventListener("input", () => {
    syncActionButtons();
  });
  input.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
      event.preventDefault();
      void translate();
    }
  });
  sourceSelect.addEventListener("change", () => {
    lastDetectedSource = "";
    savePreference(SOURCE_KEY, sourceSelect.value);
    updateTargets();
  });
  targetSelect.addEventListener("change", () => savePreference(TARGET_KEY, targetSelect.value));
  endpointInput.addEventListener("change", () => {
    savePreference(ENDPOINT_KEY, endpointInput.value.trim());
    if (provider !== "libre") return;
    languages = [];
    loadedEndpoint = "";
    sourceSelect.disabled = true;
    targetSelect.disabled = true;
    setStatus("Endpoint berubah. Muat daftar bahasa sebelum menerjemahkan.");
  });
}
