// Hesap hatası kutusu: ne oldu, nasıl düzelir, sorunlu alan nerede.
import { ComponentChildren } from "preact";
import { useEffect, useState } from "preact/hooks";
import { Strings } from "./i18n";

export const openHelp = () => window.dispatchEvent(new CustomEvent("gr-help"));
const goTo = (key: string) => window.dispatchEvent(new CustomEvent("gr-go", { detail: key }));

export function Notice({ title, children }: { title: string; children: ComponentChildren }) {
  return (
    <div class="notice" role="alert">
      <strong>{title}</strong>
      {children}
    </div>
  );
}

/** Önce görünen sayfadaki, yoksa başka sayfadaki geçersiz alan */
const findBad = () => document.querySelector<HTMLElement>(".tab-panel:not([hidden]) .inputs .invalid") ?? document.querySelector<HTMLElement>(".tab-panel .inputs .invalid");

export function SolveError({ t, error, stale }: { t: Strings; error: string; stale?: boolean }) {
  const [where, setWhere] = useState<{ title: string; here: boolean } | null>(null);
  useEffect(() => {
    const p = findBad()?.closest<HTMLElement>(".tab-panel");
    setWhere(p ? { title: p.dataset.title ?? "", here: !p.hidden } : null);
  }, [error]);
  const show = () => {
    const el = findBad();
    const p = el?.closest<HTMLElement>(".tab-panel");
    if (!el || !p) return;
    if (p.hidden) goTo(p.dataset.key ?? "");
    setTimeout(() => {
      for (let d = el.closest("details"); d; d = d.parentElement?.closest("details") ?? null) d.open = true;
      el.scrollIntoView({ block: "center" });
      el.focus();
    }, 50);
  };
  return (
    <Notice title={stale ? t.errNotUpdated : t.errNoResult}>
      <p>{error}</p>
      {stale && <p class="note">{t.staleResults}</p>}
      <div class="btnrow">
        {where && (
          <button class="plain" onClick={show}>
            {where.here ? t.errShowField : t.errGoPage(where.title)}
          </button>
        )}
        <button class="plain" onClick={openHelp}>
          {t.errPageHelp}
        </button>
      </div>
    </Notice>
  );
}

/** Sonuçların yanında beklenen fark. Ölçümle sınanmamış sonuçta bunu söyler;
 *  tıklanınca sayfa yardımı açılır. */
export function Bands({ t, items, untested }: { t: Strings; items?: string[]; untested?: string }) {
  return (
    <div class="bands">
      <span>{items ? t.bandTitle : t.bandUntestedTitle}</span>
      {(items ?? [untested!]).map((x) => (
        <button key={x} class={items ? "band" : "band open"} title={t.errPageHelp} onClick={openHelp}>
          {x}
        </button>
      ))}
    </div>
  );
}
