// Arayüz metinleri. Varsayılan dil İngilizce; Türkçe ayarlardan seçilir.
// Yeni metin eklerken iki dili birlikte doldur: tip denetimi eksik anahtarı yakalar.

export type Lang = "en" | "tr";

const en = {
  tagline: "Wing, propeller and propulsion system analysis.",
  whatDesigning: "What are you designing?",
  fixedName: "Fixed wing",
  fixedDesc: "Airfoil, wing and aircraft analysis; stability and flight performance with propulsion.",
  multiName: "Multirotor",
  multiDesc: "Motor, propeller and battery matching; flight time and thrust-to-weight.",
  vtolName: "VTOL",
  vtolDesc: "Vertical take-off, transition and cruise; energy budget across the mission.",
  recent: "Recent projects",
  recentEmpty: "No saved projects yet. Choose a vehicle type to start a new project.",
  backToStart: "Start screen",
  underConstruction: "This module is under construction. Airfoil analysis arrives in Phase 2.",
  units: "Units: SI",
  atmosphere: "Atmosphere: ISA, sea level",
  settings: "Settings",
  language: "Language",
  close: "Close",
  airfoil: "Airfoil",
  source: "Source",
  loadFile: "Load .dat file",
  nacaDesignation: "NACA designation (4 or 5 digits)",
  thicknessMode: "Thickness distribution",
  thicknessPerp: "Normal to camber line (NACA Report 460)",
  thicknessVert: "Vertical (XFOIL-compatible)",
  closedTe: "Closed trailing edge",
  panels: "Panel nodes",
  geometry: "Geometry",
  thickness: "Max. thickness",
  camber: "Max. camber",
  teGap: "Trailing-edge gap",
  exportDat: "Export .dat",
  analysisInviscid: "Inviscid analysis",
  alpha: "Angle of attack α [°]",
  inviscidNote: "Potential flow, no boundary layer. Viscous analysis (drag, stall) comes next.",
  upper: "Upper surface",
  inviscidShort: "inviscid",
  lower: "Lower surface",
  navWing: "Wing",
  navPlane: "Aircraft",
  navPropulsion: "Propulsion",
  navPerformance: "Performance",
  phase: "Phase",
};

const tr: typeof en = {
  tagline: "Kanat, pervane ve itki sistemi analizi.",
  whatDesigning: "Ne tasarlıyorsun?",
  fixedName: "Sabit kanat",
  fixedDesc: "Profil, kanat ve uçak analizi; stabilite ve itki ile uçuş performansı.",
  multiName: "Multirotor",
  multiDesc: "Motor, pervane ve batarya eşleştirme; uçuş süresi ve itki/ağırlık.",
  vtolName: "VTOL",
  vtolDesc: "Dikey kalkış, geçiş ve seyir; görev boyunca enerji bütçesi.",
  recent: "Son projeler",
  recentEmpty: "Henüz kayıtlı proje yok. Bir araç tipi seçerek yeni proje başlat.",
  backToStart: "Giriş ekranı",
  underConstruction: "Bu modül yapım aşamasında. Profil analizi Faz 2'de eklenecek.",
  units: "Birimler: SI",
  atmosphere: "Atmosfer: ISA, deniz seviyesi",
  settings: "Ayarlar",
  language: "Dil",
  close: "Kapat",
  airfoil: "Profil",
  source: "Kaynak",
  loadFile: ".dat dosyası yükle",
  nacaDesignation: "NACA tanımı (4 veya 5 hane)",
  thicknessMode: "Kalınlık dağılımı",
  thicknessPerp: "Kamber çizgisine dik (NACA Report 460)",
  thicknessVert: "Düşey (XFOIL uyumlu)",
  closedTe: "Kapalı firar kenarı",
  panels: "Panel düğümü",
  geometry: "Geometri",
  thickness: "Maks. kalınlık",
  camber: "Maks. kamber",
  teGap: "Firar kenarı açıklığı",
  exportDat: ".dat olarak dışa aktar",
  analysisInviscid: "Viskoz olmayan analiz",
  alpha: "Hücum açısı α [°]",
  inviscidNote: "Potansiyel akış, sınır tabakası yok. Viskoz analiz (sürükleme, stall) sırada.",
  upper: "Üst yüzey",
  inviscidShort: "viskoz olmayan",
  lower: "Alt yüzey",
  navWing: "Kanat",
  navPlane: "Uçak",
  navPropulsion: "İtki",
  navPerformance: "Performans",
  phase: "Faz",
};

export const STRINGS = { en, tr };
export type Strings = typeof en;

const KEY = "gr343.lang";

export function loadLang(): Lang {
  try {
    const v = localStorage.getItem(KEY);
    return v === "tr" ? "tr" : "en";
  } catch {
    return "en";
  }
}

export function saveLang(lang: Lang) {
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    /* depolama yoksa yalnızca bu oturum için geçerli */
  }
}
