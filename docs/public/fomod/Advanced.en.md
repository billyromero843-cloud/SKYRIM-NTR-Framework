# Advanced: resume a quest at the last completed scene

**0.5.0 · FOMOD** · [中文](Advanced.md) · [Getting started](README.en.md)

Right-click the mod in MO2 and choose **Open in Explorer**. Open `NTR-Extras/Author-Kit/quest-editor/index.html`. The three projects below are in the same folder. Save a copy, use a unique pack ID and test on a separate save.

## 1. Where do the paths meet?

Import `crossroads.quest.json`. Choose English and set **Package → defaultLocale** to `en-US`. Open **Game actions → Flowchart → route**. Downward arrows continue the sequence. Gold arrows jump to a label.

![Both routes in Crossroads lead to report](images/en/branch.png)

Climbing sets `ridge=true`. Following the river jumps to `bank` and sets `ridge=false`. Both routes call `describe` at `report`, then increment `visits`. Open the subscene to see how a false `when` jumps to `low`.

Try connecting the river answer directly to `report`. It skips `ridge=false`, so players who previously climbed might hear the hilltop line at the river. Undo the change. Test both choices in sequence on the same save.

## 2. Follow a button into a scene

Import `meeting.quest.json`. The original project has two independent buttons. Export an MO2 ZIP, extract it and open `SKSE/Plugins/NTRFrameworkPacks/demo.meeting/`:

- `manifest.json`: follow `meet` in F8 panels to the `action.meet` rule and the `visit` scene.
- `scenes/scene_visit.json`: wait for the player to enter an inn, spawn a visitor by a door, approach, turn and speak. Movement needs the travel adapter.
- `scenes/scene_optional.json`: `optional` creates another temporary visitor. The optional performance requires eligible adult participants and player confirmation.
- `scenes/actors.json`: templates for spawning. Set up actors again when a new scene begins.

## 3. Exercise: connect the two scenes

In your copy, create an integer variable `stage` with initial value 0. Apply the conditions to both buttons and their respective launch rules. Rename the second button “Resume”.

| Condition or event | Effect |
| --- | --- |
| `stage == 0` | Offer only `meet`. |
| `scene.visit.done` | Set `stage=1` to unlock Resume. |
| `stage == 1` | Offer only `optional`. |
| `scene.optional.skipped`, `.unavailable`, `.failed` | Explain the outcome, keep stage 1 and allow another attempt. |
| `scene.optional.done` | Set stage 2, complete the objective and hide both buttons. |

Without SexLab, keep the spawn step and replace the performance with dialogue from the new visitor. Save and reload at stage 1 to confirm that the first meeting stays complete. Reload after stage 2 to check for duplicate completion.

## 4. Direct two people at once

Import `rally.quest.json`. Both scouts approach in the first parallel group. After both arrive, one turns toward the player while the other watches the speaker. A group supports up to five actors and two simultaneous travel requests. Test on level ground. Inspect the logs for `scene.rally.failed` and `scene.rally.unavailable`. After an interruption, confirm that temporary actors are gone before retrying.

Drop the extracted `NTRFrameworkPacks` folder onto `Check-Packs.cmd` in the kit. After validation, test both branches, retries and save loading in game.
