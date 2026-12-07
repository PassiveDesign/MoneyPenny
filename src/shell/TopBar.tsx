import { shortcutLabel } from "../lib/usePageShortcuts";
import { PageId, PAGES, SETTINGS_PAGE } from "./pages";

type Props = {
  current: PageId;
  onNavigate: (id: PageId) => void;
  onLock: () => void;
};

/** The bar across the top: name, one tab per page, and Lock. Bedrock UI's
 *  shell, so MoneyPenny sits beside TwinKeep as one family. */
export function TopBar({ current, onNavigate, onLock }: Props) {
  const tabs = [...PAGES, SETTINGS_PAGE];
  return (
    <header className="top">
      <div className="logo" aria-label="MoneyPenny">
        money<span>penny</span>
      </div>
      <nav className="tabs" aria-label="Main">
        {tabs.map((p, index) => (
          <button
            key={p.id}
            type="button"
            title={`${p.label} (${shortcutLabel(index)})`}
            aria-current={p.id === current ? "page" : undefined}
            aria-selected={p.id === current}
            aria-keyshortcuts={`Control+${index + 1}`}
            onClick={() => onNavigate(p.id)}
          >
            {p.label}
          </button>
        ))}
      </nav>
      <div className="bar-actions">
        <button type="button" onClick={onLock} title="Lock (Ctrl+L)" aria-keyshortcuts="Control+L">
          Lock<kbd aria-hidden="true">Ctrl L</kbd>
        </button>
      </div>
    </header>
  );
}
