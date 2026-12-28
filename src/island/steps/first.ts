import { api } from "../../shared/ipc";
import { greet } from "../mascot/lively";
import { settingsAt } from "../settings/settings";
import { type Onboarding, type Steps, stepsDone } from "./count";
import { stepsBox } from "./steps";
import { isle } from "../state";
import { render } from "../draw";
import { unpinOwn } from "../updates/ask";

let updatesError: string | null = null;

/** All done: the box goes a moment after "All set". */
let stepsTimer: number | undefined;
const STEPS_DONE_MS = 2200;
/** The first steps' Claude Code row: its review, done or failed. */
let onboarding: Onboarding = { phase: "closed" };

// ---------------------------------------------------------------------------
// First steps (#264)

const stepsNow = (): Steps => ({ mascot: isle.mascot, hooks: isle.hooksInstalled, claude: onboarding, updates: isle.updates, updatesError, github: isle.github });
const allDone = (): boolean => {
  const [done, of] = stepsDone(stepsNow());
  return done === of;
};

/** The box, drawn with what is done now; all done, it goes a moment later and the mascot is glad. */
export function firstSteps(): HTMLElement {
  if (allDone() && stepsTimer === undefined) {
    stepsTimer = window.setTimeout(() => {
      stepsTimer = undefined;
      // A status that came meanwhile (the updates' own, say) may have left a step to do: then it stays.
      if (allDone()) closeSteps();
      else render();
    }, STEPS_DONE_MS);
    greet();
  }
  return stepsBox(stepsNow(), {
    review: () => {
      void openOnboarding();
    },
    install: (token) => void installHooks(token),
    cancel: () => {
      onboarding = { phase: "closed" };
      render();
    },
    answer: (enabled) => void answerUpdates(enabled),
    settings: (at) => void settingsAt(at),
    later: closeSteps,
  });
}

function closeSteps(): void {
  window.clearTimeout(stepsTimer);
  stepsTimer = undefined;
  isle.steps = false;
  onboarding = { phase: "closed" };
  unpinOwn();
  render();
}

export async function refreshHooksStatus(): Promise<void> {
  try {
    ({ installed: isle.hooksInstalled, outdated: isle.hooksOld } = await api.hooksStatus());
  } catch {
    isle.hooksInstalled = null; // unknown: do not nag
    isle.hooksOld = false;
  }
}

async function openOnboarding(): Promise<void> {
  try {
    const preview = await api.hooksPreview();
    if (preview.changes) onboarding = { phase: "review", preview };
    else {
      // Nothing to add: the hooks are there (put there outside Ferlo, or after the status was read).
      isle.hooksInstalled = true;
      onboarding = { phase: "closed" };
    }
  } catch (error) {
    onboarding = { phase: "error", message: String(error) };
  }
  render();
}

/** A double click on "Install" ran it twice: the second, on a file the first had changed, failed. */
let installing = false;

async function installHooks(token: string): Promise<void> {
  if (installing) return;
  installing = true;
  try {
    const result = await api.hooksInstall(token);
    onboarding = { phase: "done", backupPath: result.backup_path };
    isle.hooksInstalled = true;
  } catch (error) {
    onboarding = { phase: "error", message: String(error) };
  } finally {
    installing = false;
  }
  render();
}

// ---------------------------------------------------------------------------
// Updates

async function answerUpdates(enabled: boolean): Promise<void> {
  try {
    await api.updatesSetEnabled(enabled);
    updatesError = null;
  } catch (error) {
    updatesError = String(error);
  }
  render();
}

export async function startUpdate(now: boolean): Promise<void> {
  try {
    await api.updatesStart(now);
  } catch {
    // Only refused over a card, and the pill is not offered then.
  }
}
