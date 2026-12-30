import type { ResolvedLanguage } from "./language";
export { LANGUAGE_OPTIONS, resolveLanguage, type ResolvedLanguage } from "./language";
import en from "./i18n/en.json";
import es from "./i18n/es.json";
import fr from "./i18n/fr.json";
import zh from "./i18n/zh.json";
import hi from "./i18n/hi.json";
import ar from "./i18n/ar.json";
import bn from "./i18n/bn.json";
import pt from "./i18n/pt.json";
import ru from "./i18n/ru.json";
import ko from "./i18n/ko.json";
import fa from "./i18n/fa.json";

export type Texts = typeof en;
const TEXTS: Record<ResolvedLanguage, Texts> = {
  en,
  es,
  fr,
  zh,
  hi,
  ar,
  bn,
  pt,
  ru,
  ko,
  fa,
};

export function textsFor(language: ResolvedLanguage): Texts {
  return TEXTS[language];
}
