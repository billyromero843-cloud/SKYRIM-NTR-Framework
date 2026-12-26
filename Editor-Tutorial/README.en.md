# Build a branching story in the quest editor

**0.5.0** · [中文](README.md) · [Starter project](projects/ferry-start.quest.json) · [Finished project](projects/ferry-finished.quest.json) · [Advanced: trace a two-scene pack](Advanced.en.md)

In *A Message from the Ferry*, the player presses F8 to hear a message. A messenger appears nearby, turns to the player and speaks. The player can keep the boat and get an immediate ending, or lend it and hear back an hour later. If the messenger cannot appear, the player can retry.

To play first, import the **finished project** and skip to section 5. To build the quest yourself, import the **starter project**. It contains the package details and nine bilingual text entries. Section 6 has independent examples for casting, movement, meetings, relationships, timers, notes and optional scenes.

## 1. Open the editor

1. This folder contains the guide, screenshots and five projects. Select the editor in the FOMOD, right-click the mod in MO2, choose **Open in Explorer** and go to `NTR-Extras/Author-Kit/`. For a standalone kit, extract it first. Open `quest-editor/index.html` in a browser. In a source checkout, open `tools/quest-editor/index.html`. The editor works offline. You can build this quest without compiling a DLL or Papyrus scripts.
2. Click **English** in the header. Click **Import** and select `ferry-start.quest.json` in this tutorial’s `projects/` folder. Look for `learn.ferry · 1.1.0` on the left and an empty **Rules** list. **New** loads a different sample, *The Signal*. To compare your work, open the editor in a second tab and import `ferry-finished.quest.json` there.
3. Pick a page on the left, click **＋ Add** or a card in the middle, then edit its fields on the right. Press Tab or click outside an input to apply changes. Scroll the right column to see more fields. **Undo** holds 60 edits. Download JSON before refreshing, closing or switching projects. On **Source**, click **Apply JSON** before leaving the page.
4. Open **Package**. To see English dialogue and names in the flowchart as shown in the screenshots, set `defaultLocale` to `en-US`. The header button only changes the editor interface. For your own release, set a unique `id` such as `lin.harbor`, a `version` such as `1.0.0`, `author` and `defaultLocale`. Then change `title` in **Texts**. The ID identifies the installation folder and saved quest state. Install only one version of a given ID.

Follow one click through the editor: the player sees **Lend the boat**, the panel’s `label` points to the text key `yes`, its `action` is `lend`, and the rule listens for `action.lend`. **Only the trigger gets the `action.` prefix.** For local IDs, start with an ASCII letter and use letters, digits and underscores. After renaming an ID, check the expressions and references that use it.

## 2. Define the line, story stage, objective and messenger

Click **＋ Add** once on each page below. Replace the generated ID, usually `key1`, with the ID in the table. To edit existing text, select its card.

| Page | ID | Fields |
|---|---|---|
| Texts | `line` | `zh-CN`: 渡船漏水了。能借你的小船送最后一批旅客过河吗？ `en-US`: The ferry is leaking. May we borrow your boat for the last crossing? |
| Variables | `phase` | Choose `type` = `int` first. Set `initial` = `0`, `scope` = `global`, `min` = `0`, `max` = `4`. Changing the type resets the initial value and bounds. |
| Objectives | `reply` | Set **Label key** to `goal`. The starter already defines “Decide whether to lend the ferryman your boat.” |
| Roles | `courier` | Choose **Source** = `identity`. Check that `identity` is `courier`. This gives the role a stable identity. The next section creates the actor. |

`phase` is an integer shared by the whole quest: `0` awaiting the message, `1` awaiting a decision, `2` boat on loan, `3` boat returned, `4` boat kept. **Stages 3 and 4 are alternative endings.** The `reply` objective tracks whether the player answered. A rule must make it `active` before it appears.

## 3. Build the first playable scene

Open **Game actions → ＋ Add** and set **ID · scene** to `meet`. With that card selected, add the following four steps using the action buttons above the cards. **＋ Add** creates another scene; **＋ Dialogue** and the other named buttons append steps to the selected scene.

| Step | Click | Fields on the right |
|---|---|---|
| 1 | ＋ Wait for expression | Enter `!world.combat` with a timeout of `0.1` game hours. Outside combat this passes immediately. A timeout takes the failure route before the messenger spawns. |
| 2 | ＋ Spawn temporary NPC | Set **Bind role** to `courier`. Keep temporary ID `guest1`, base `Skyrim.esm:01750C` and destination **Player**. Keep display key `npcName1`. Enter `渡口信使` for `zh-CN` and `Ferry messenger` for `en-US`. |
| 3 | ＋ Face actor | **Actor** = `courier · guest1`, **Target actor** = **Player**. |
| 4 | ＋ Dialogue | **Actor** = `courier · guest1`, **Line** = `line`, **Duration (seconds)** = `4`. |

Click a step in the middle to find its fields. Use ↑ ↓ to reorder steps. Spawn the messenger before using him. The framework removes the temporary actor when the scene ends, so the player will answer in F8. For a returning character, see section 6.

Click **Add F8 launch button** near the top of the right column. This creates a text key `play1`, a panel row and an `action.play1` rule. Once a rule starts the scene, its return link appears here as `← action.play1`. If you get a different number, use the generated name throughout.

Open **Flowchart** and follow the four steps. Click step two to inspect the binding, then return with **Step list**.

![The four steps in meet and the courier binding](images/en/meet.png)

## 4. Connect buttons, scenes and effects

### 4.1 Configure three buttons

In **Texts**, select `play1` and enter `听取口信` and `Hear the message`. Open **F8 panels**, edit the existing row, then add two rows. Choose **Widget** = `action` on all three. Enter the conditions without surrounding quotes.

| Player sees | `label` | `action` | `visible` |
|---|---|---|---|
| Hear the message | `play1` | `play1` | `phase == 0` |
| Lend the boat | `yes` | `lend` | `phase == 1` |
| Keep the boat | `no` | `keep` | `phase == 1` |

![The Lend the boat button has label yes, action lend and visibility phase == 1](images/en/choice.png)

### 4.2 Wait until the messenger finishes speaking

1. Select **Rules → action.play1**. Enter `phase == 0` under **Optional condition**. Keep one effect: `scene`, with **Scene** = `meet`. Click **Edit actions →** to return to the scene.
2. Scroll down to **Result → follow-up rule** and click **＋ scene.meet.done**. In the new rule, enter `phase == 0`. **Replace** the default `log` effect with `set`. Enter `phase` for `target` and `1` for `value`. Click **＋ Add effect** three times to append:
   - `objective`: set `id` to `reply` and `status` to `active`.
   - `log`: enter `question`. Players can reread the entry on the quest page.
   - `notify`: enter `question` to show an immediate reminder.
3. Go back to **Game actions → meet → Result → follow-up rule**. Click **＋ scene.meet.failed**. Enter `phase == 0`, change the default effect to `notify` and enter `retry`. Leaving the stage unchanged keeps the launch button available. A `↳` link opens an existing rule.

**Why three rules?** A `scene` effect queues the scene. If you also change `phase` in `action.play1`, the choices become available as soon as the button is pressed, even if the spawn fails. Changing it in `scene.meet.done` waits for the entire conversation to finish.

![The completion rule sets phase to 1 and activates reply, with log and notify listed on its card](images/en/done.png)

### 4.3 Add the endings

In **Rules**, click **＋ Add** for each row below. Replace `signal.newRule` with the trigger in the first column. Change the first default effect, then add the remaining effects in order. Each semicolon separates two effects. Select `set`, `fork` and similar names from the **Effect** dropdown.

| Trigger | Optional condition | Effects in order |
|---|---|---|
| `action.lend` | `phase == 1` | `set`: target `phase`, value `2`; `objective`: id `reply`, status `done`; `log`: `waiting`; `fork`: task `answer`, hours `1` |
| `action.keep` | `phase == 1` | `set`: target `phase`, value `4`; `objective`: id `reply`, status `done`; `log`: `refused`; `notify`: `refused` |
| `task.answer` | `phase == 2` | `set`: target `phase`, value `3`; `log`: `safe`; `notify`: `safe` |

`fork` starts a background timer. The player can keep exploring. After **one simulated hour**, `task.answer` fires. Either choice leaves stage 1, hiding both buttons. Keeping the boat starts no timer, so the return message never arrives on that route.

**Checkpoint:** one scene, four steps, three buttons and six rules. Click **Check**. If it reports `→ action.lend`, check that the panel action is `lend` and the rule trigger is `action.lend`. To watch the stage during testing, add a `debugPhase` text key in both languages and a temporary panel row with **Widget** = `value`, `label` = `debugPhase`, `value` = `phase` and an empty `visible`. Remove the row when done.

## 5. Save, install and test

| Operation | Output | Use |
|---|---|---|
| **Project JSON ↓** | `learn.ferry.quest.json`, including editable steps | Keep this source file for **Import**. Without scenes, the button reads **JSON ↓** and saves a standalone `manifest.json`. |
| **MO2 ZIP ↓** | `learn.ferry.zip`, containing a manifest, scene graph and actor definitions | Give players this file. The editor cannot import the ZIP or its compiled multi-file manifest directly. |
| Extract the ZIP | `SKSE/Plugins/NTRFrameworkPacks/learn.ferry/manifest.json` and `scenes/` | Validate these files. Renaming a project to `manifest.json` skips the scene compilation step. |

1. Download both formats. Extract the ZIP into an empty folder. Drag the extracted `NTRFrameworkPacks` directory onto `Check-Packs.cmd` in the author kit. **Double-clicking the script checks the bundled samples only.** Alternatively, open PowerShell in the author kit and substitute your actual location:

   ```powershell
   .\packcheck.exe "D:\FerryTest\SKSE\Plugins\NTRFrameworkPacks" --json
   ```

   Confirm `ok: true` and look for `learn.ferry` in `packs`. On errors, read `file`, `line`, `pointer` and `hint`, correct the project and export again. The author kit’s `Testing.md` has more examples.
2. Match Steam Skyrim to SKSE: 1.5.97 → 2.0.20, 1.6.640 → 2.2.3, 1.6.1170 → 2.2.6. Use the matching Address Library, Magelight UI 1.7.1+ with API v4 and the 0.5.0 framework. Install the exported quest ZIP as a separate MO2 mod alongside the framework. If you kept the ID `learn.ferry`, skip the matching example in the installer to avoid conflicts. The ferry exercise requires neither travel nor SexLab.
3. Launch SKSE through MO2 on a separate test save. Turn on **F8 → General → Enable framework**. Under **Content packs**, enable *A Message from the Ferry*. Close F8, allow a world update and reopen **Quest · A Message from the Ferry**. Close F8 after starting a scene so the game can advance.
4. Test in an open area. Save in a new slot before choosing so you can try both routes. Changing the package version suspends an existing quest. Back up your test save before using **Restart story** on that pack: it clears progress and removes the pack’s persistent quest NPCs.

| Action | Expected result |
|---|---|
| Open F8, click **Hear the message**, close F8 | Only the launch action is available initially. The messenger appears, turns, speaks and is removed. |
| Reopen F8 and save in a new slot | The objective, question and two choices appear. The launch button disappears. |
| Keep the boat and advance an hour | The objective is complete. The journal mentions the old bridge. No boat return message arrives. |
| Reload before the choice and lend the boat | The objective is complete and the journal says to wait. After at least one simulated hour the boat returns once. Advance again or reload after settlement to check that the message and choices stay gone. |
| Acknowledge a failed spawn | The stage stays at 0. Move to open ground and retry. |

## 6. Common scenes

Save a copy before experimenting. Define new text keys in **Texts** first. Each new scene needs a caller: use **Add F8 launch button** or choose the `scene` effect in an existing rule.

### Cast a follower or a specific character

- **Any follower:** Add `guide` in **Roles**. Set **Source** to `nearby`, `filter` to `follower`, `radius` to `600`. In **Game actions → Dialogue**, choose **Nearby · guide**. Give the launch rule the condition `near.guide`. A second rule with the same trigger and `!near.guide` can remind the player to bring a follower.
- **Serana specifically:** Enter `Dawnguard.esm:002B74` in `Plugin:FormID, …`. Clear `filter` unless she must also be a follower. Separate multiple allowed references with commas. Naming a role `serana` alone does not identify her. For a single step, you can also select **Placed reference…** in its actor field.
- **A new actor:** Use an `NPC_` base such as `Skyrim.esm:01750C` for spawning. Use an `ACHR` placed reference for an existing person. In xEdit check the record type, local hex ID without the load-order prefix, and winning override. Avoid children, essential, protected and unique actors. The exercise’s preset has a specific exception. `packcheck` does not inspect game plugins.

### Bring someone back, move them and dismiss them

Import [Keeper of the Old Bridge](projects/resident.quest.json). In `intro`, **Spawn persistent quest NPC** uses stable ID `keeper` and binds `watchman`. In `conversation`, use **Move NPC → Face actor → Dialogue**. Select `watchman · keeper` for all three steps and the player as the move destination. Run `intro`, save and reload, then run `conversation` in the same cell.

Temporary actors exist only after their spawn step in that scene. Persistent actors survive scene changes. For either kind, **Move NPC** repositions an available actor directly within the cell shared by the player, actor and destination. A role can bind to one spawn step. Binding pauses its nearby selector; unbinding restores it. To send a persistent actor away, add `dismissNpc` to a completion rule, choose `keeper` and wait for cleanup before saving. Disabling a pack leaves its persistent actors in place.

### Have a visitor walk over or wait for the player

Import [The Visitor at the Door](projects/meeting.quest.json) and inspect `visit`:

1. **Wait for location:** Player, inn `LOC_INN`, timeout 2 game hours. This checks a location category and can match several inns.
2. **Spawn temporary NPC:** Choose a nearby door and bind `traveler`. Test inside an inn near an accessible door.
3. **Send NPC to destination:** Send `traveler` to the player. Set arrival radius `180`, max vertical distance `100`, timeout `90` **real seconds**. Pathfinding requires the travel adapter. For travel between cells, use a valid placed destination reference.
4. **Wait for proximity:** Check `traveler` against the player, radius `200`, vertical distance `120`, timeout `0.25` **game hours**. For a player walking to a marker, choose the player as actor and a nearby seat or placed reference as destination.
5. **Face actor:** Turn the visitor toward the player. Use **Look at actor** for a gaze cue.
6. **Dialogue:** Choose `line` for 4 seconds. For alternating speakers, add consecutive dialogue steps with a separate actor and text key on each.

A long wait holds the single foreground scene. To let the player roam freely, listen for `enter.guide` on an existing role, require `phase == 0` and run `meet`. Advance the stage on completion to prevent repeated entrances from replaying it. Keep a manual entry if the player is already in range. `leave.guide` can trigger a departure notice.

### Change a relationship and branch on its value

In the ferry exercise, add `boat` as a role with source `identity`. Add integer variable `trust`, scope `pair`, initial `40`, min `0`, max `100`. Append `set` to `action.lend` with `target` = `courier.boat.trust` and `value` = `courier.boat.trust + 15`. The value persists after cleanup. The reverse relationship `boat.courier.trust` stays at 40.

Create a bilingual `bond` key. Add a `value` panel with `label` = `bond`, `value` = `courier.boat.trust` and meter maximum `100`. To unlock a message, add a `change.trust` rule with condition `courier.boat.trust >= 50` and `notify` a new text key `ally`. For a single person’s score instead, choose scope `actor` and use `guide.trust`. Guard dynamic role reads with `near.guide && guide.trust >= 50`.

### Deliver a note after two investigations

Import [Two Lights at North Tower](projects/beacon.quest.json). In **Rules → action.send**, notice how `sent` becomes `true` before starting the timers to block repeat clicks. Follow the effects in order:

1. Add two `fork` effects with tasks `river` and `tower`, lasting `1` and `2` hours. Add `task.river` and `task.tower` rules to increment `clues`.
2. Add `join` with `tasks` = `river, tower` and `signal` = `ready`. When both timers finish, `signal.ready` fires. Canceling either timer also cancels this join.
3. In `signal.ready`, use `place` with `id` = `letter`, title key `letter` and body key `body`. Both `note.letter` and the backup button `action.copy` use `emit` with `read`. The shared `signal.read` rule records the letter, removes it and activates the next objective.

Use **Delay** for a short pause in game hours. Use `fork` for a later event, giving each running timer a unique name. Timers can overlap; foreground scenes run one at a time.

### Let players skip an optional scene

Inspect `optional` in *The Visitor at the Door*. For **Start SexLab scene**, select distinct, loaded adult actors. The player must confirm before the request is sent. At the bottom of the scene, create a rule for each result:

| Event | Suggested response |
|---|---|
| `scene.optional.done` | Record completion and advance after the running and ended receipts. The end receipt does not identify why playback ended. |
| `scene.optional.skipped` | The player skipped or dismissed the prompt. Log the skip and continue along an alternate route. |
| `scene.optional.unavailable` | Explain that the adapter is unavailable and offer a dialogue route. Travel can also return this result. |
| `scene.optional.failed` | After the failure prompt is acknowledged, leave the stage unchanged and allow a retry. |

A skip, unavailable adapter or failed step ends the sequence early. To share follow-up dialogue, use `emit` with `continueStory` in the relevant branches, then launch a second scene from `signal.continueStory`. A prompt timeout can suppress the result event, so keep a retry available.

## 7. Troubleshooting

| Symptom | Check first |
|---|---|
| Import fails or edits disappear | Use a project or standalone `quest` manifest with inline texts, up to 1 MiB. Apply source edits and download again. For legacy `story` packs or compiled graphs, see `Authoring-Guide.md` in the author kit. |
| Validation passes but the quest is missing | Check the MO2 data root, framework and pack switches, and conflicting copies with the same ID. Restart Skyrim after replacing a ZIP. Close F8 once to let the world update. |
| A button does nothing | Trace panel `action` to `action.ID`. Check conditions, the scene caller and actor presence. Compare with `==` and assign with `set`. Later rules for the same event see earlier writes. |
| Objectives complete early or choices overlap | Check for stage changes in the launch rule. Give exclusive options the same entry stage and leave that stage on either choice. |
| The wrong NPC appears or nobody arrives | Check base versus placed IDs, cell, clear ground, combat, door, navmesh and adapter availability. A follower filter alone picks by distance. |
| No log file | `log` writes to the F8 quest journal. File logging defaults to off. Enable **F8 → General → Debug mode**, then select **Standard** or **Detail** in **Runtime logs**. Reproduce the issue and search `NTRFramework.jsonl` in the game folder for your pack and scene IDs. |

Before release, test success, failure and retry, and every ending. Save and reload during a wait to check for duplicate messages, actors or rewards. Offline checks cover manifests and expressions. Verify actors, paths and adapter receipts in Skyrim.
