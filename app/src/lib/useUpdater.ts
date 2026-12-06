import { useState, useEffect, useRef, useCallback } from "react";
import { check, type Update, type DownloadEvent } from "@tauri-apps/plugin-updater";

export type DownloadState =
  | "idle"
  | "downloading"
  | "installing"
  | "done"
  | "error"
  | "dismissed";

export interface UpdaterState {
  available: boolean;
  version?: string;
  notes?: string;
  downloadState: DownloadState;
  progress: number;
  error?: string;
  startUpdate: () => Promise<void>;
  dismissUpdate: () => void;
}

export function useUpdater(): UpdaterState {
  const [available, setAvailable] = useState(false);
  const [version, setVersion] = useState<string>();
  const [notes, setNotes] = useState<string>();
  const [downloadState, setDownloadState] = useState<DownloadState>("idle");
  const [progress, setProgress] = useState(0);
  const [error, setError] = useState<string>();

  const updateRef = useRef<Update | null>(null);
  const dismissedVersionRef = useRef<string>();
  const runningRef = useRef(false);

  useEffect(() => {
    let cancelled = false;

    async function checkUpdate() {
      try {
        await new Promise((r) => setTimeout(r, 3000));
        if (cancelled) return;

        const update = await check();
        if (cancelled) return;

        if (update) {
          updateRef.current = update;
          setAvailable(true);
          setVersion(update.version);
          setNotes(update.body ?? undefined);

          // Reset dismissed state if a newer version appeared
          if (
            dismissedVersionRef.current &&
            dismissedVersionRef.current !== update.version
          ) {
            setDownloadState("idle");
          }
        }
      } catch {
        // Updater not configured or network unavailable
      }
    }

    checkUpdate();
    return () => {
      cancelled = true;
    };
  }, []);

  const startUpdate = useCallback(async () => {
    if (!updateRef.current || runningRef.current) return;
    runningRef.current = true;

    const update = updateRef.current;
    let downloaded = 0;
    let total: number | undefined;

    try {
      setDownloadState("downloading");
      setProgress(0);

      await update.downloadAndInstall((event: DownloadEvent) => {
        switch (event.event) {
          case "Started":
            total = event.data.contentLength;
            break;
          case "Progress":
            downloaded += event.data.chunkLength;
            if (total && total > 0) {
              setProgress(Math.min(Math.round((downloaded / total) * 100), 99));
            }
            break;
          case "Finished":
            setDownloadState("installing");
            break;
        }
      });

      setDownloadState("done");
    } catch (e) {
      setDownloadState("error");
      setError(String(e));
    } finally {
      runningRef.current = false;
    }
  }, []);

  const dismissUpdate = useCallback(() => {
    setDownloadState("dismissed");
    dismissedVersionRef.current = version;
  }, [version]);

  return {
    available,
    version,
    notes,
    downloadState,
    progress,
    error,
    startUpdate,
    dismissUpdate,
  };
}
