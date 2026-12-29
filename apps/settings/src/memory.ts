export type Memory = {
  totalMib: number;
  availableMib: number;
  dockPrivateMib: number;
  winrustInstalled: boolean;
  top: { name: string; privateMib: number }[];
};

const record = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object";
function count(v: unknown) {
  if (typeof v !== "number" || !Number.isSafeInteger(v) || v < 0) throw Error("Invalid memory counter");
  return v;
}

export function parseMemory(v: unknown): Memory {
  if (!record(v) || !Array.isArray(v.top) || v.top.length > 5 || typeof v.winrustInstalled !== "boolean") {
    throw Error("Invalid memory snapshot");
  }
  const totalMib = count(v.totalMib), availableMib = count(v.availableMib);
  if (!totalMib || availableMib > totalMib) throw Error("Invalid physical RAM");
  const top = v.top.map(item => {
    if (!record(item) || typeof item.name !== "string" || !item.name || item.name.length > 260 ||
        /[\\/:]/.test(item.name)) throw Error("Invalid application name");
    return { name: item.name, privateMib: count(item.privateMib) };
  });
  return { totalMib, availableMib, dockPrivateMib: count(v.dockPrivateMib), winrustInstalled: v.winrustInstalled, top };
}

export function formatMib(mib: number, ru: boolean) {
  if (mib < 1024) return mib + (ru ? " МиБ" : " MiB");
  return (mib / 1024).toLocaleString(ru ? "ru-RU" : "en-US", { maximumFractionDigits: 1 }) + (ru ? " ГиБ" : " GiB");
}

export const level = (n?: number | null) =>
  n != null && Number.isInteger(n) && n >= 0 && n <= 100 ? n + "%" : "—";
