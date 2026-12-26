# Advanced: where should a two-part quest resume?

[中文](Advanced.md) · [Back to the tutorial](README.en.md) · **0.5.0**

In `demo.wives.ntr` 1.1.0, imagine that the first part finished and the player skipped the second. After loading and choosing Resume, the scene must set up its actors again, bypass completed work and count a round only when the entire sequence finishes.

The original is a separate adult pack with themes of sexual violence. This technical walkthrough omits its dialogue. Both exercises use public projects from the author kit: `quest-editor/crossroads.quest.json` and `rally.quest.json`. If you have `demo.wives.ntr.quest.json`, import it in another tab for comparison.

## 1. Trace a branch you can run

Import *Crossroads*. To match the screenshot, switch the editor to **English** and set **Package → defaultLocale** to `en-US`. Open **Game actions → Flowchart** and select `route`. Follow downward arrows for ordinary steps and gold arrows for jumps. Click a node to inspect its settings.

![Crossroads: the second option jumps to bank and both routes converge at report](images/en/branch.png)

1. **Climb** sets `ridge = true` and jumps to `report`. **Follow the river** takes the gold line to `bank`, sets `ridge = false` and continues to `report`. Both call `describe` and increment `visits` once.
2. Click **Open subscene**. A `when` continues on true and jumps on false. A false `ridge` jumps to `low` for the river line.
3. Return to `route`. Use **Connect** on the second step and choose `report`. This bypasses `ridge = false`. After climbing once, the river route could now produce the hilltop line. Click **Undo** and verify the edge points to `bank`. A structural check can miss this bug. Play both paths in sequence on the **same test save**.

## 2. Trace an exported file back to the editor

```text
Workspace/
├── demo.wives.ntr.quest.json       editable source kept separately
└── demo.wives.ntr.zip              install archive, starting with SKSE
    └── SKSE/Plugins/NTRFrameworkPacks/demo.wives.ntr/
        ├── manifest.json          texts, variables, roles, panels, rules and paths
        └── scenes/
            ├── actors.json        five temporary actor definitions across both scenes
            ├── scene_ambush.json  opening scene, 44 authored steps
            └── scene_train.json   follow-up scene, 22 authored steps
```

`graphs` lists both `scene_*.json` paths; `resources` lists `scenes/actors.json`. All are relative to the manifest. Export adds binding, confirmation, receipt and failure nodes. Look up a logged `stepN` in the exported graph, then match the action and actor in the project. Card numbers can differ.

If the button appears but nothing starts, find `action=start` under **F8 panels**, then `action.start` under **Rules**. Check the guard and `scene=ambush`, then open **Game actions → ambush**. A `scene` effect queues work. Settle it in `scene.ambush.done`. Reopen the project JSON to edit a compiled multi-file pack.

## 3. Identify actors and stage simultaneous arrivals

Under **Roles**, `falada` and `nierya` are the original local IDs. Their `references` are the placed actors `Skyrim.esm:01C1A5` and `Skyrim.esm:01C1A9`, with `female` filtering and radius `400`. These select the specific actors nearby. The marriage is a story premise; the pack **does not test vanilla marriage status**.

Both panel and rule check `near.falada && near.nierya && !world.combat` plus stage conditions. Both scenes start with two **Wait for proximity** steps against the player: radius 400, maximum vertical distance 120 and 0.05 game hours per step. These catch a departure after the click. Neither role needs a temporary spawn.

**Second exercise:** import *Rally at the Pass*. Open the first **Parallel actions** group. Both scouts travel towards the player. The second group starts after both arrivals. Compare `ambush`: `b1` and `b2` travel while `b3` turns. A group supports five actors and two travel requests. `train` spawns only two actors. Reusing local names in another scene creates fresh instances after cleanup.

## 4. Separate individual checkpoints from round completion

| Checkpoint | Editor field | On return |
| --- | --- | --- |
| Opening | `stage == 0`, `cleared == false` | `start` is available nearby outside combat. Defeat, timeout, leaving and interference award no rounds. |
| Protection succeeds | `scene.ambush.victory` sets `rescued=true` | `protect` completes, `fall` is hidden. No restart button even though stage stays 0. |
| Opening resolved | `cleared=true`, `stage < 2` | `resume` rebuilds the scene. `when !cleared` is false, jumping to `parts` without another battle. |
| First part finished | `nierya_done=true` fires `change.nierya_done` | Stage 1, `protect` failed, `fall` active. `when !nierya_done` jumps to `second`. |
| Second part finished | `falada_done=true`, both flags set, then `scene.ambush.done` | Stage 2, `times` changes from 0 to 1. The flags alone cannot settle the scene. |
| Further rounds | `again` starts; `continue_train` resumes after `train_first=true` | Both `train_first` and `train_second` plus `scene.train.done` clear the round flags, increment `times` and set stage 3. The objective completes on first entry to stage 3. Replays remain possible. |

Choosing resistance starts three temporary attackers against the player. Three unblocked hits or health at 40% request disengagement, with a 45-second real-time limit. Continue after a successful disengagement. Victory has its own ending. The player gets no temporary protection. Use a disposable save.

For your own quest, place **Set variable** after each completed step. Create forward labels `second` and `finish` before connecting conditions. Handle `skipped`, `unavailable` and `failed` separately. The original adapter steps require adult actors, player confirmation and actual running and ended receipts. Skipping preserves earlier flags and allows a retry. You can practice the same pattern with ordinary dialogue.

## 5. Test checklist

From the kit folder run `.\packcheck.exe "D:\TestMod\SKSE\Plugins\NTRFrameworkPacks" --json`. Check `ok:true`, ID, version and warnings. On a separate test save verify:

- [ ] No entry with one actor missing. A closer namesake cannot stand in.
- [ ] Victory hides follow-up actions. Timeout allows retry without changing `times`.
- [ ] Complete part one and skip part two: `stage=1`, `times=0`. Save separately, reload and resume. Combat and part one stay skipped. Completion gives `stage=2`, `times=1`.
- [ ] Interrupt and resume the next round: `stage=3`, `times=2`. One more completion gives 3 rounds and still only one ending entry.
- [ ] No temporary actors remain after failed travel. Loading in combat or during a parallel wait takes the error route. Acknowledge the prompt and inspect available actions, inventory, health and positions.

[Report an issue](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose) with pack version, scene, step, variable values and a redacted log excerpt.
