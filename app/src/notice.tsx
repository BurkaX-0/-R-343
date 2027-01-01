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

const num = (s: string) => Number(s.replace(",", ".").replace("−", "-"));
const bare = (s: string) => ` ${s.replace(/[[(].*$/, "").trim().toLocaleLowerCase(document.documentElement.lang)}`;

/** İletide adı geçen alan: kütüphanede bulunmayan profil ya da sınır dışındaki sayı */
function named(panel: Element, error: string): HTMLElement | null {
  const fields = [...panel.querySelectorAll<HTMLInputElement>(".inputs input")];
  const foil = /^"(.+?)"/.exec(error);
  if (foil) return fields.find((f) => f.value.trim() === foil[1]) ?? null;
  const range = /^(.+?) (?:out of range|sınır dışında)(?:.*: ([-−\d.]+)$| \(([-−\d.]+)\))?/.exec(error);
  if (!range) return null;
  const name = bare(range[1]);
  const near = fields.filter((f) => {
    const label = bare(f.closest("label.field")?.querySelector("span")?.textContent ?? "");
    return label.length > 2 && (name.includes(label) || label.includes(name));
  });
  const v = num(range[2] ?? range[3] ?? "");
  // Yüzde alanları çekirdeğe oran olarak gider
  return near.find((f) => num(f.value) === v || num(f.value) === v * 100) ?? (near.length === 1 ? near[0] : null);
}

/** Önce görünen sayfadaki, yoksa başka sayfadaki sorunlu alan */
function findBad(error: string): HTMLElement | null {
  const panels = [...document.querySelectorAll<HTMLElement>(".tab-panel")].sort((a, b) => Number(a.hidden) - Number(b.hidden));
  for (const p of panels) {
    const el = p.querySelector<HTMLElement>(".inputs .invalid");
    if (el) return el;
  }
  for (const p of panels) {
    const el = named(p, error);
    if (el) return el;
  }
  return null;
}

export function SolveError({ t, error, stale }: { t: Strings; error: string; stale?: boolean }) {
  const [where, setWhere] = useState<{ title: string; here: boolean } | null>(null);
  // Her çizimde bakılır: alan, sonradan açılan bir sayfada ortaya çıkabilir
  useEffect(() => {
    const p = findBad(error)?.closest<HTMLElement>(".tab-panel");
    const next = p ? { title: p.dataset.title ?? "", here: !p.hidden } : null;
    if (next?.title !== where?.title || next?.here !== where?.here) setWhere(next);
  });
  const elsewhere = !where && [t.invalidNumbers, t.wholeNumbers, t.wingInvalidNumber].includes(error);
  const show = () => {
    const el = findBad(error);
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
      {elsewhere && <p>{t.errElsewhere}</p>}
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
