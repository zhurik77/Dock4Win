import type { UpdateInfo } from "./config";
import type es from "./i18n/es.json";

type Texts = typeof es;

interface UpdateBannerProps {
  t: Texts;
  info: UpdateInfo;
  opening: boolean;
  failed: boolean;
  onOpen: () => void;
  onLater: () => void;
}

/** Later dismisses the notification until Settings is reopened. */
export function UpdateBanner({ t, info, opening, failed, onOpen, onLater }: UpdateBannerProps) {
  const detail = opening ? t.updatesInstalling : failed ? t.updateInstallError : t.updateBannerBody;

  return (
    <section className="update" role="status" aria-live="polite">
      <span className="update-icon" aria-hidden="true">
        &#8599;
      </span>
      <div className="update-text">
        <p className="update-title">{t.updateBannerTitle.replace("{version}", info.version)}</p>
        <p className={failed ? "update-detail update-detail-error" : "update-detail"}>{detail}</p>
      </div>
      <div className="update-actions">
        <button type="button" className="push" onClick={onLater}>
          {t.updateLater}
        </button>
        <button type="button" className="push push-primary" disabled={opening} onClick={onOpen}>
          {failed ? t.updateRetry : t.updateNow}
        </button>
      </div>
    </section>
  );
}
