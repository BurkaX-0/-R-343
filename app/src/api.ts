// Hesap çekirdeğine tek giriş noktası.
// Masaüstünde Tauri `call` komutu; tarayıcıda geliştirme sunucusu (/api).

declare global {
  const __APP_VERSION__: string;
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

let inflight = 0;
/** Süren hesap kalmayınca döner (yazdırmadan önce). Kısa sessizlik, ertelenmiş çağrıları da kapsar. */
export async function settled(quietMs = 600, limitMs = 180000): Promise<void> {
  const t0 = Date.now();
  let quiet = Date.now();
  while (Date.now() - quiet < quietMs && Date.now() - t0 < limitMs) {
    await new Promise((r) => setTimeout(r, 50));
    if (inflight > 0) quiet = Date.now();
  }
}

export async function call<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  inflight++;
  try {
    return await send<T>(cmd, args);
  } finally {
    inflight--;
  }
}

async function send<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>("call", { cmd, args });
  }
  const res = await fetch(`/api/${cmd}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(args),
  });
  // Sunucu kapalıyken ara sunucu boş ya da düz metin yanıt verir
  const body = await res.json().catch(() => {
    throw new Error("Failed to fetch");
  });
  if (!res.ok) throw new Error(body.error ?? res.statusText);
  return body as T;
}

export interface AirfoilData {
  name: string;
  x: number[];
  y: number[];
  maxThickness: number;
  maxThicknessX: number;
  maxCamber: number;
  maxCamberX: number;
  teGap: number;
}

export interface InviscidResult {
  alpha: number;
  cl: number;
  cm: number;
  cp: number[];
  /** Kritik basınç katsayısı (Mach > 0) */
  cpCritical?: number | null;
  /** Yerel akış sesüstü (Cp < Cp*) */
  supersonic?: boolean;
}

export interface SurfaceData {
  x: number[];
  ue: number[];
  theta: number[];
  dstar: number[];
  cf: number[];
  hk: number[];
}

export interface PolarPoint {
  alpha: number;
  cl: number;
  cd: number;
  cdf: number;
  cdp: number;
  cm: number;
  xtrUpper: number;
  xtrLower: number;
  converged: boolean;
  iterations: number;
}

export interface ViscousResult extends PolarPoint {
  cpCritical?: number | null;
  supersonic?: boolean;
  cp: number[];
  cpInviscid: number[];
  upper: SurfaceData;
  lower: SurfaceData;
  wake: SurfaceData;
}
