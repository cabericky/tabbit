import { useEffect, useRef, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { CharacterSnapshot, CompanionSettings } from "@tabbit/types";
import { PixiCompanionStage } from "@/companion/PixiCompanionStage";
import {
  getCharacterSnapshot,
  getCompanionSettings,
  listenCharacterState,
  listenCompanionSettings,
  setCompanionPosition,
} from "@/services/tauriClient";

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function CompanionApp() {
  const [snapshot, setSnapshot] = useState<CharacterSnapshot>({
    name: "Tabbit",
    characterType: "classic",
    state: "IDLE",
    experience: 0,
    level: 1,
    message: "Ready to help you focus today!",
    customization: { accentColor: "#38a885" },
  });
  const [settings, setSettings] = useState<CompanionSettings>({
    visible: true,
    alwaysOnTop: true,
    positionX: null,
    positionY: null,
    animationSpeed: 1.0,
  });
  const [dismissedMessage, setDismissedMessage] = useState<string | null>(null);
  const moveSaveTimerRef = useRef<number | null>(null);

  useEffect(() => {
    let mounted = true;
    Promise.all([getCharacterSnapshot(), getCompanionSettings()])
      .then(([snap, comp]) => {
        if (!mounted) return;
        setSnapshot(snap);
        setSettings(comp);
      })
      .catch(() => {});

    const unlistenStatePromise = listenCharacterState((next) => {
      setSnapshot(next);
      setDismissedMessage(null);
    });
    const unlistenSettingsPromise = listenCompanionSettings((next) => {
      setSettings(next);
    });

    let unlistenMovePromise: Promise<() => void> | null = null;
    if (isTauriRuntime()) {
      const win = getCurrentWebviewWindow();
      unlistenMovePromise = win.onMoved(({ payload }) => {
        if (moveSaveTimerRef.current !== null) {
          window.clearTimeout(moveSaveTimerRef.current);
        }
        moveSaveTimerRef.current = window.setTimeout(() => {
          setCompanionPosition(payload.x, payload.y).catch(() => {});
        }, 250);
      });
    }

    return () => {
      mounted = false;
      if (moveSaveTimerRef.current !== null) {
        window.clearTimeout(moveSaveTimerRef.current);
      }
      unlistenStatePromise.then((fn) => fn()).catch(() => {});
      unlistenSettingsPromise.then((fn) => fn()).catch(() => {});
      unlistenMovePromise?.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const handleStartDrag = (event: React.PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !isTauriRuntime()) return;
    getCurrentWebviewWindow()
      .startDragging()
      .catch(() => {});
  };

  const activeMessage =
    snapshot.message && snapshot.message !== dismissedMessage
      ? snapshot.message
      : null;

  return (
    <div className="flex h-screen w-screen flex-col items-center justify-end bg-transparent p-2">
      {activeMessage ? (
        <div className="relative mb-1 max-w-[196px] rounded-xl border border-slate-300/90 bg-white/95 px-3 py-1.5 text-center text-xs font-medium text-slate-800 shadow-md">
          <button
            type="button"
            onClick={() => setDismissedMessage(activeMessage)}
            className="absolute -right-1.5 -top-1.5 flex h-4 w-4 items-center justify-center rounded-full bg-slate-700 text-[10px] text-white opacity-80 hover:opacity-100"
            aria-label="Dismiss message"
          >
            ×
          </button>
          <p className="leading-snug">{activeMessage}</p>
        </div>
      ) : null}

      <div
        onPointerDown={handleStartDrag}
        title={`${snapshot.name} · Drag to move`}
        className="cursor-grab active:cursor-grabbing"
      >
        <PixiCompanionStage
          state={snapshot.state}
          animationSpeed={settings.animationSpeed}
          characterType={snapshot.characterType}
          size={152}
        />
      </div>
    </div>
  );
}
