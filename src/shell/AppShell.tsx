import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { AccountsPage } from "../pages/AccountsPage";
import { BudgetPage } from "../pages/BudgetPage";
import { DashboardPage } from "../pages/DashboardPage";
import { ReportsPage } from "../pages/ReportsPage";
import { CategoriesPage } from "../pages/CategoriesPage";
import { ImportPage } from "../pages/ImportPage";
import { PlaceholderPage } from "../pages/PlaceholderPage";
import { SettingsPage } from "../pages/SettingsPage";
import { TransactionsPage } from "../pages/TransactionsPage";
import { useIdleLock } from "../lib/useIdleLock";
import { usePageShortcuts } from "../lib/usePageShortcuts";
import { LegacyDataNotice } from "./LegacyDataNotice";
import { ALL_PAGES, pageById, PageId } from "./pages";
import { StatusBar } from "./StatusBar";
import { TopBar } from "./TopBar";

/** Lock the vault after this long without input. */
export const IDLE_LOCK_MS = 15 * 60 * 1000;

type Props = { version: string; minPasswordChars: number; onLock: () => void };

/** Main window once the vault is unlocked: top bar, current page, status bar. */
export function AppShell({ version, minPasswordChars, onLock }: Props) {
  const [current, setCurrent] = useState<PageId>("dashboard");
  // Account to pre-filter Transactions with when arriving from Import.
  const [txAccount, setTxAccount] = useState<number | null>(null);
  // Bumped after a restore so every page remounts and reloads its data.
  const [dataVersion, setDataVersion] = useState(0);

  function navigate(id: PageId) {
    setTxAccount(null);
    setCurrent(id);
  }

  function openAccount(id: number) {
    setTxAccount(id);
    setCurrent("transactions");
  }

  // Ctrl/Cmd+1…8 jumps to a page in top-bar order. Stable so the listener is
  // installed once rather than re-bound on every render.
  const goToIndex = useCallback((index: number) => {
    const target = ALL_PAGES[index];
    if (!target) return;
    setTxAccount(null);
    setCurrent(target.id);
  }, []);
  usePageShortcuts(goToIndex, ALL_PAGES.length);

  const page = pageById(current);

  // Every page scrolls in the same <main>, so start each one at its top.
  const content = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [current]);

  // Lock after 15 minutes without input, so a left-open window doesn't sit
  // unlocked. Ctrl+L locks immediately.
  useIdleLock(onLock, IDLE_LOCK_MS);

  // Ctrl+L (Cmd+L on macOS) locks the app from anywhere.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "l") {
        e.preventDefault();
        onLock();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onLock]);

  return (
    <div className="shell">
      <TopBar current={current} onNavigate={navigate} onLock={onLock} />
      <main className="content" ref={content}>
        <header className="page-header">
          <h1>{page.label}</h1>
        </header>
        <LegacyDataNotice />
        <section className="page-body" key={dataVersion}>
          {/* Real pages replace the placeholder here as roadmap tasks land. */}
          {current === "dashboard" ? (
            <DashboardPage onNavigate={navigate} onOpenAccount={openAccount} />
          ) : current === "settings" ? (
            <SettingsPage
              minChars={minPasswordChars}
              onDataReplaced={() => {
                setDataVersion((v) => v + 1);
                navigate("dashboard");
              }}
            />
          ) : current === "accounts" ? (
            <AccountsPage />
          ) : current === "transactions" ? (
            <TransactionsPage key={txAccount ?? "all"} initialAccountId={txAccount} />
          ) : current === "reports" ? (
            <ReportsPage />
          ) : current === "budgets" ? (
            <BudgetPage />
          ) : current === "categories" ? (
            <CategoriesPage />
          ) : current === "import" ? (
            <ImportPage onViewTransactions={openAccount} />
          ) : (
            <PlaceholderPage page={page} />
          )}
        </section>
      </main>
      <StatusBar version={version} />
    </div>
  );
}
