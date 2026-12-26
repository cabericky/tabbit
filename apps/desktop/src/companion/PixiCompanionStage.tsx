import { useEffect, useRef } from "react";
import { AnimatedSprite, Application, Assets, type Spritesheet } from "pixi.js";
import type { CharacterState, CharacterType } from "@tabbit/types";

interface PixiCompanionStageProps {
  state: CharacterState;
  animationSpeed: number;
  characterType?: CharacterType;
  size?: number;
}

const CHARACTER_TINTS: Record<CharacterType, number> = {
  classic: 0xffffff,
  mint: 0xcdf7e8,
  sunset: 0xffe0c2,
  midnight: 0xcbd5ff,
};

const STATE_BASE_SPEEDS: Record<CharacterState, number> = {
  IDLE: 0.06,
  WALKING: 0.1,
  HAPPY: 0.11,
  CONCERNED: 0.08,
  WARNING: 0.14,
  RUNNING: 0.16,
  BREAK: 0.06,
  SLEEPING: 0.05,
  CELEBRATING: 0.12,
};

/** Renders the pixelated Tabbit sprite sheet inside an independent PixiJS stage. */
export function PixiCompanionStage({
  state,
  animationSpeed,
  characterType = "classic",
  size = 152,
}: PixiCompanionStageProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const spriteRef = useRef<AnimatedSprite | null>(null);
  const sheetRef = useRef<Spritesheet | null>(null);
  const stateRef = useRef<CharacterState>(state);
  const speedRef = useRef<number>(animationSpeed);
  const typeRef = useRef<CharacterType>(characterType);

  stateRef.current = state;
  speedRef.current = animationSpeed;
  typeRef.current = characterType;

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;

    let cancelled = false;
    let pixiApp: Application | null = null;
    let elapsed = 0;

    async function mountStage() {
      const app = new Application();
      await app.init({
        width: size,
        height: size,
        backgroundAlpha: 0,
        antialias: false,
        resolution: window.devicePixelRatio || 1,
        autoDensity: true,
      });

      if (cancelled || !containerRef.current) {
        app.destroy(true, { children: true });
        return;
      }

      pixiApp = app;
      app.canvas.style.width = `${size}px`;
      app.canvas.style.height = `${size}px`;
      app.canvas.style.imageRendering = "pixelated";
      containerRef.current.appendChild(app.canvas);

      const sheet = await Assets.load<Spritesheet>("/sprites/tabbit-sheet.json");
      if (cancelled) return;

      sheet.textureSource.scaleMode = "nearest";
      sheetRef.current = sheet;

      const initialTextures = sheet.animations[stateRef.current] ?? sheet.animations.IDLE;
      const sprite = new AnimatedSprite(initialTextures);
      sprite.anchor.set(0.5);
      sprite.x = size / 2;
      sprite.y = size / 2 + 6;
      sprite.scale.set(4);
      sprite.tint = CHARACTER_TINTS[typeRef.current] ?? 0xffffff;
      sprite.animationSpeed = STATE_BASE_SPEEDS[stateRef.current] * speedRef.current;
      sprite.play();

      spriteRef.current = sprite;
      app.stage.addChild(sprite);

      app.ticker.add((ticker) => {
        if (!spriteRef.current) return;
        const currentState = stateRef.current;
        if (currentState === "WALKING" || currentState === "RUNNING") {
          const factor = currentState === "RUNNING" ? 0.08 : 0.04;
          elapsed += ticker.deltaTime * factor * speedRef.current;
          const offset = Math.sin(elapsed) * 14;
          spriteRef.current.x = size / 2 + offset;
          spriteRef.current.scale.x = Math.cos(elapsed) >= 0 ? 4 : -4;
        } else {
          elapsed = 0;
          spriteRef.current.x = size / 2;
          spriteRef.current.scale.x = 4;
        }
      });
    }

    mountStage().catch(() => {
      // Stage cleanup handles partial mounts gracefully.
    });

    return () => {
      cancelled = true;
      spriteRef.current = null;
      sheetRef.current = null;
      if (pixiApp) {
        pixiApp.destroy(true, { children: true });
        pixiApp = null;
      }
    };
  }, [size]);

  useEffect(() => {
    const sprite = spriteRef.current;
    const sheet = sheetRef.current;
    if (!sprite || !sheet) return;

    const nextTextures = sheet.animations[state] ?? sheet.animations.IDLE;
    sprite.textures = nextTextures;
    sprite.tint = CHARACTER_TINTS[characterType] ?? 0xffffff;
    sprite.animationSpeed = STATE_BASE_SPEEDS[state] * animationSpeed;
    sprite.gotoAndPlay(0);
  }, [state, animationSpeed, characterType]);

  return (
    <div
      ref={containerRef}
      style={{ width: size, height: size }}
      className="flex items-center justify-center"
      aria-label={`Tabbit companion in ${state} state`}
    />
  );
}
