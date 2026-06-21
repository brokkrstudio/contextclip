import { useState } from "react";
import {
  Clipboard,
  Shield,
  Layers,
  SlidersHorizontal,
  Check,
  ArrowRight,
} from "lucide-react";
import { useAppStore } from "@/stores/useAppStore";
import { Button } from "@/components/ui/button";
import { ShortcutRecorder } from "../settings/ShortcutRecorder";
import { Kbd } from "@/components/ui/misc";
import { cn } from "@/lib/utils";
import type { SensitiveBehavior } from "@/types";

type PresetKey = "balanced" | "privacy" | "everything" | "custom";

interface Preset {
  key: PresetKey;
  label: string;
  description: string;
  icon: typeof Shield;
  settings: Record<string, unknown>;
}

// Presets are suggestions only — every value remains editable in Settings.
const PRESETS: Preset[] = [
  {
    key: "balanced",
    label: "Balanced",
    description: "Capture most things. Hide previews of sensitive items.",
    icon: Layers,
    settings: {
      sensitive_detection: true,
      sensitive_behavior: "mask" as SensitiveBehavior,
      capture_images: true,
      retention_days: 30,
    },
  },
  {
    key: "privacy",
    label: "Privacy-focused",
    description: "Shorter retention, no images, sensitive items hidden.",
    icon: Shield,
    settings: {
      sensitive_detection: true,
      sensitive_behavior: "mask" as SensitiveBehavior,
      capture_images: false,
      retention_days: 7,
    },
  },
  {
    key: "everything",
    label: "Capture everything",
    description: "Keep it all, mark sensitive items but show them.",
    icon: Clipboard,
    settings: {
      sensitive_detection: true,
      sensitive_behavior: "mark" as SensitiveBehavior,
      capture_images: true,
      retention_days: 0,
    },
  },
  {
    key: "custom",
    label: "Custom",
    description: "Start from defaults and fine-tune later in Settings.",
    icon: SlidersHorizontal,
    settings: {},
  },
];

export function OnboardingFlow() {
  const settings = useAppStore((s) => s.settings);
  const updateSetting = useAppStore((s) => s.updateSetting);
  const setView = useAppStore((s) => s.setView);

  const [step, setStep] = useState(0);
  const [preset, setPreset] = useState<PresetKey>("balanced");
  const [shortcut, setShortcut] = useState(
    settings?.shortcut_smart_paste ?? "Control+Shift+V",
  );

  const applyAndFinish = async () => {
    const chosen = PRESETS.find((p) => p.key === preset);
    if (chosen) {
      for (const [key, value] of Object.entries(chosen.settings)) {
        await updateSetting(key, value);
      }
    }
    await updateSetting("shortcut_smart_paste", shortcut);
    await updateSetting("onboarding_complete", true);
    setView("library");
  };

  return (
    <div className="flex h-full items-center justify-center bg-background p-6">
      <div className="w-full max-w-lg">
        {/* progress dots */}
        <div className="mb-8 flex justify-center gap-1.5">
          {[0, 1, 2, 3].map((i) => (
            <div
              key={i}
              className={cn(
                "h-1.5 rounded-full transition-all",
                i === step ? "w-6 bg-primary" : "w-1.5 bg-border",
              )}
            />
          ))}
        </div>

        {step === 0 && (
          <StepShell
            title="Welcome to ContextClip"
            subtitle="Your clipboard, with context. Find what you copied without remembering where it went — fully on your machine."
          >
            <div className="flex justify-center py-4">
              <div className="flex size-16 items-center justify-center rounded-2xl bg-primary">
                <Clipboard className="size-8 text-primary-foreground" />
              </div>
            </div>
            <Footer>
              <Button onClick={() => setStep(1)}>
                Get started <ArrowRight />
              </Button>
            </Footer>
          </StepShell>
        )}

        {step === 1 && (
          <StepShell
            title="Choose a starting point"
            subtitle="A suggestion to get going. You can change anything later — you decide what gets saved."
          >
            <div className="grid grid-cols-2 gap-2.5">
              {PRESETS.map((p) => {
                const Icon = p.icon;
                const active = preset === p.key;
                return (
                  <button
                    key={p.key}
                    onClick={() => setPreset(p.key)}
                    className={cn(
                      "flex flex-col items-start gap-1.5 rounded-lg border p-3 text-left transition-colors",
                      active
                        ? "border-primary bg-secondary"
                        : "border-border hover:bg-accent",
                    )}
                  >
                    <Icon className="size-4" />
                    <span className="text-sm font-medium">{p.label}</span>
                    <span className="text-xs text-muted-foreground">
                      {p.description}
                    </span>
                  </button>
                );
              })}
            </div>
            <Footer>
              <Button variant="ghost" onClick={() => setStep(0)}>
                Back
              </Button>
              <Button onClick={() => setStep(2)}>
                Continue <ArrowRight />
              </Button>
            </Footer>
          </StepShell>
        )}

        {step === 2 && (
          <StepShell
            title="Set your smart-paste shortcut"
            subtitle="Press this anywhere to bring up the top suggestions from your clipboard history."
          >
            <div className="flex justify-center py-4">
              <ShortcutRecorder value={shortcut} onChange={setShortcut} />
            </div>
            <Footer>
              <Button variant="ghost" onClick={() => setStep(1)}>
                Back
              </Button>
              <Button onClick={() => setStep(3)}>
                Continue <ArrowRight />
              </Button>
            </Footer>
          </StepShell>
        )}

        {step === 3 && (
          <StepShell
            title="You're all set"
            subtitle="Copy something and it'll appear in your library. Private by default — no account, no cloud, no telemetry."
          >
            <ul className="space-y-2 py-2 text-sm">
              <CheckLine>Captures clipboard history locally</CheckLine>
              <CheckLine>Organizes clips automatically</CheckLine>
              <CheckLine>
                Smart paste with <Kbd>{shortcut.replace(/\+/g, " + ")}</Kbd>
              </CheckLine>
            </ul>
            <Footer>
              <Button variant="ghost" onClick={() => setStep(2)}>
                Back
              </Button>
              <Button onClick={() => void applyAndFinish()}>
                Open ContextClip
              </Button>
            </Footer>
          </StepShell>
        )}
      </div>
    </div>
  );
}

function StepShell({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle: string;
  children: React.ReactNode;
}) {
  return (
    <div className="animate-fade-in">
      <h1 className="text-center text-xl font-semibold tracking-tight">
        {title}
      </h1>
      <p className="mx-auto mt-2 max-w-md text-center text-sm text-muted-foreground">
        {subtitle}
      </p>
      <div className="mt-6">{children}</div>
    </div>
  );
}

function Footer({ children }: { children: React.ReactNode }) {
  return <div className="mt-8 flex justify-between">{children}</div>;
}

function CheckLine({ children }: { children: React.ReactNode }) {
  return (
    <li className="flex items-center gap-2">
      <Check className="size-4 text-emerald-500" />
      <span>{children}</span>
    </li>
  );
}
