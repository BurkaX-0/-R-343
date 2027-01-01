// Klavye: Ctrl+1…7 sayfa değiştirir; oklar seçenek ve sekme gruplarında gezdirir.
import { useEffect, useRef } from "preact/hooks";

const GROUP = '[role="radiogroup"], [role="tablist"]';

/** Ok, Home ve End tuşlarıyla gruptaki öbür seçeneğe geçer */
function moveInGroup(e: KeyboardEvent): boolean {
  const from = e.target as HTMLElement;
  const group = from.closest?.<HTMLElement>(GROUP);
  if (!group || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return false;
  const items = [...group.querySelectorAll<HTMLElement>('[role="radio"], [role="tab"]')];
  const at = items.findIndex((x) => x.contains(from));
  const d = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
  const to = e.key === "Home" ? 0 : e.key === "End" ? items.length - 1 : d ? (at + d + items.length) % items.length : -1;
  if (at < 0 || to < 0) return false;
  // Dosya düğmesine yalnız odaklanılır: tıklamak dosya penceresini açar
  const file = items[to].querySelector<HTMLElement>('input[type="file"]');
  (file ?? items[to]).focus();
  if (!file) items[to].click();
  return true;
}

/** `go` sayfayı açar; sıra sol menüdekiyle aynıdır */
export function usePageKeys<T>(pages: T[], go: (page: T) => void) {
  const now = useRef({ pages, go });
  now.current = { pages, go };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented) return;
      if (moveInGroup(e)) return e.preventDefault();
      // Alt dışarıda: Türkçe klavyede AltGr, Ctrl+Alt olarak gelir
      const n = /^(?:Digit|Numpad)([1-9])$/.exec(e.code);
      if (!n || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
      e.preventDefault();
      const page = now.current.pages[Number(n[1]) - 1];
      if (page === undefined || (e.target as HTMLElement).closest?.(".settings")) return;
      now.current.go(page);
      // Odak gizlenen sayfada kalmasın; ekran okuyucu da yeni sayfanın adını okur
      requestAnimationFrame(() => document.querySelector<HTMLElement>('.tabs [aria-current="page"]')?.focus());
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
