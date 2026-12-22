import { useEffect, useState } from "react";
import { Button, useToast } from "../components";
import { api, errorMessage } from "../lib/api";

/** Tells the user, until dismissed, that pre-rename data is still on disk. */
export function LegacyDataNotice() {
  const toast = useToast();
  const [path, setPath] = useState<string | null>(null);

  useEffect(() => {
    api
      .legacyDataNotice()
      .then(setPath)
      .catch((e) => toast.error(`Couldn't check for old data: ${errorMessage(e)}`));
  }, [toast]);

  if (!path) return null;

  async function dismiss() {
    try {
      await api.dismissLegacyDataNotice();
      setPath(null);
    } catch (e) {
      toast.error(`Couldn't dismiss: ${errorMessage(e)}`);
    }
  }

  return (
    <div className="warning legacy-notice" role="status">
      <span>
        Old data from before the rename is still on this computer, in <code>{path}</code>. MoneyPenny
        isn't using it and hasn't changed it.
      </span>
      <Button variant="ghost" onClick={() => void dismiss()}>
        Dismiss
      </Button>
    </div>
  );
}
