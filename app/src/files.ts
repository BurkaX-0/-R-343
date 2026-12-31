// Dosya kaydetme: masaüstünde yerel "farklı kaydet" penceresi, tarayıcıda indirme.
export async function saveText(text: string, name: string, type = "text/plain"): Promise<boolean> {
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<boolean>("save_text", { name, text });
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  return true;
}
