// Ertelenmiş hesap çağrısı: yalnız sekme görünürken, son istek geçerli.
import { useEffect, useRef, useState } from "preact/hooks";
import { call } from "./api";

export function useSolve<T>(cmd: string, build: () => Record<string, unknown> | Promise<Record<string, unknown>>, deps: unknown[], active = true, invalid = "") {
  const [res, setRes] = useState<T | null>(null);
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
        if (key === last.current || id !== req.current) return;
        const r = await call<T>(cmd, a);
        if (id !== req.current) return;
        last.current = key;
        setRes(r);
        setError(null);
      } catch (e) {
        if (id !== req.current) return;
        last.current = "";
        const m = e instanceof Error ? e.message : String(e);
        setError(m === "number" ? invalid : m);
      } finally {
        if (id === req.current) setBusy(false);
      }
    }, 350);
    return () => clearTimeout(timer);
  }, [...deps, active]);
  return { res, error, busy };
}
