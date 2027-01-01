// Dosya kaydetme: masaüstünde yerel "farklı kaydet" penceresi, tarayıcıda indirme.
export async function saveText(text: string, name: string, type = "text/plain"): Promise<boolean> {
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      return await invoke<boolean>("save_text", { name, text });
    } catch (e) {
      // Yazılamayan klasör, dolu disk, çıkarılmış bellek: sessiz kalmasın
      const tr = document.documentElement.lang === "tr";
      window.alert(`${tr ? "Dosya kaydedilemedi. Başka bir klasör seçin." : "The file could not be saved. Choose another folder."}\n\n${e}`);
      return false;
    }
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  return true;
}
