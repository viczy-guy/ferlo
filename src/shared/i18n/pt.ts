/** Every text in Portuguese (#154): typed by the English table, so a missing key fails the check. */

import type { Messages } from "./en";
import { settings } from "./pt/settings";
import { island } from "./pt/island";
import { github } from "./pt/github";
import { agents } from "./pt/agents";
import { bots } from "./pt/bots";
import { more } from "./pt/more";

export const pt: Messages = { ...settings, ...island, ...github, ...agents, ...bots, ...more };
