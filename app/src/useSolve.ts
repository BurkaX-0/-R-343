// Ertelenmiş hesap çağrısı: yalnız sekme görünürken, son istek geçerli.
import { useEffect, useRef, useState } from "preact/hooks";
import { call } from "./api";
import { apiError } from "./errors";
import { Strings } from "./i18n";

/** Girdi sayı değilse atılır; ileti dil değişince de doğru kalsın diye anahtar taşır */
export const badInput = (key: keyof Strings = "invalidNumbers") => new Error(`@${key}`);

export function useSolve<T>(t: Strings, cmd: string, build: () => Record<string, unknown> | Promise<Record<string, unknown>>, deps: unknown[], active = true) {
  const [out, setOut] = useState<{ res: T; args: Record<string, unknown> } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const req = useRef(0);
  const last = useRef("");
  useEffect(() => {
    if (!active) return;
    const id = ++req.current;
    const timer = setTimeout(async () => {
      try {
        setBusy(true);
        const a = await build();
        const key = JSON.stringify(a);
        if (id !== req.current) return;
        if (key === last.current) {
          setError(null);
          return;
        }
        const r = await call<T>(cmd, a);
        if (id !== req.current) return;
        last.current = key;
        setOut({ res: r, args: a });
        setError(null);
      } catch (e) {
        if (id === req.current) setError(e instanceof Error ? e.message : String(e));
      } finally {
        if (id === req.current) setBusy(false);
      }
    }, 350);
    return () => clearTimeout(timer);
  }, [...deps, active]);
  return {
    res: out?.res ?? null,
    /** Sonucun ait olduğu girdiler: ekrandaki alanlar o sırada değişmiş olabilir */
    args: out?.args ?? null,
    error: error == null ? null : apiError(t, error),
    /** Hata varken ekrandaki sonuç önceki girdilere aittir */
    stale: error != null && out != null,
    busy,
  };
}
