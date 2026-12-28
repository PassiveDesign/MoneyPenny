import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../components";
import { api } from "../lib/api";
import { AppShell } from "./AppShell";

vi.mock("../lib/api", async (orig) => {
  const real = await orig<typeof import("../lib/api")>();
  return {
    ...real,
    api: {
      ...real.api,
      dashboard: vi.fn(),
      listAccounts: vi.fn(),
      accountBalances: vi.fn(),
      listCategories: vi.fn(),
      legacyDataNotice: vi.fn(),
      dismissLegacyDataNotice: vi.fn(),
    },
  };
});
const m = vi.mocked(api);

const OLD = "/home/sam/.local/share/com.example.old-app";

beforeEach(() => {
  vi.resetAllMocks();
  // The page under the notice is not under test: leave it loading.
  const pending = new Promise<never>(() => {});
  m.dashboard.mockReturnValue(pending);
  m.listAccounts.mockReturnValue(pending);
  m.accountBalances.mockReturnValue(pending);
  m.listCategories.mockReturnValue(pending);
});

function renderShell() {
  const user = userEvent.setup();
  const view = render(
    <ToastProvider>
      <AppShell version="1.0.0" minPasswordChars={8} onLock={vi.fn()} />
    </ToastProvider>,
  );
  return { user, ...view };
}

describe("AppShell old-data notice", () => {
  it("shows where the old data is until it is dismissed", async () => {
    m.legacyDataNotice.mockResolvedValue(OLD);
    m.dismissLegacyDataNotice.mockResolvedValue(undefined);
    const first = renderShell();
    expect(await screen.findByText(OLD)).toBeInTheDocument();

    await first.user.click(screen.getByRole("button", { name: "Dismiss" }));
    await waitFor(() => expect(screen.queryByText(OLD)).toBeNull());
    expect(m.dismissLegacyDataNotice).toHaveBeenCalledTimes(1);

    // Next unlock: the backend reports nothing to show.
    first.unmount();
    m.legacyDataNotice.mockResolvedValue(null);
    renderShell();
    await waitFor(() => expect(m.legacyDataNotice).toHaveBeenCalledTimes(2));
    expect(screen.queryByText(OLD)).toBeNull();
    expect(screen.queryByRole("button", { name: "Dismiss" })).toBeNull();
  });
});

describe("AppShell pages", () => {
  it("opens each page at its top", async () => {
    m.legacyDataNotice.mockResolvedValue(null);
    const { user } = renderShell();
    const main = screen.getByRole("main");
    main.scrollTop = 500;
    await user.click(screen.getByRole("button", { name: "Accounts" }));
    expect(main.scrollTop).toBe(0);
  });
});
