/** Every text in English (#154): the table Portuguese follows, key for key. */

import { settings } from "./en/settings";
import { island } from "./en/island";
import { github } from "./en/github";
import { agents } from "./en/agents";
import { bots } from "./en/bots";
import { more } from "./en/more";

export const en = { ...settings, ...island, ...github, ...agents, ...bots, ...more };

export type Messages = typeof en;
