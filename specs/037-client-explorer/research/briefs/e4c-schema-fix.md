Slots: none.

# Brief: plan-E4C-SCHEMA-FIX: the schema-side disagreements fixed, and docs-check taught the hand-written forms (037 B18)

Role: implementer, plan-E4C-SCHEMA-FIX. Time box: 3 hours. At 2.75 hours, commit and end with a handoff.

IDA: none.

## Where you work

- **Only** in the explorer worktree `D:/ddon-client-explorer-wt/e4c-schema-fix` (branch `e4c-schema-fix`, from the explorer's `main` at dcb7bb1). `D:/ddon-data-s2` is read only (main 88b929f32 holds E4B's docs fixes). Never modify `C:/ddon-dwarf-reconstructor-rust`. Never push.
- The repository's `AGENTS.md` is the rule set; its gate is `cargo xtask check` (the reconstructor's `target/tools/bin` first on PATH for typos). Unit tests plus conformance on `DDON_CLIENT_DIR=D:/DDON_02030004/nativePC/rom`.

## The work

E4's report (`docs/research/e4/disagreements.md` in the explorer) and E4B's handoff leave these on the schema's side:
1. **Types:** the u32 bit-field rows give their widths (33 rows; EFL_HEADER's five among them); `rSoundBank::Header::mMagic` is `s32` as DWARF says; `cSpotItemData` reads `u8` where the member is `bool`; rows that name a temporary or a header field instead of the member it fills name the member.
2. **Order:** rSoundRequest's `Element` lists `mpBank` and `mpPackage` in member order (their offsets PC 0x58/0x5c, PS4 0x58/0x60).
3. **docs-check reads the hand-written forms:** a Meaning cell starting "*Not in the file:*" (a page-only member the docs mark is not a disagreement); a read order a layout page's Read column or the Inner workings prose states; a load that reads its own members before its base's (rLayout's 27 cSetInfo*).
4. Every byte-for-byte round trip stays as it is; rerun `docs-check --docs D:/ddon-data-s2/docs --sources D:/ddon-data-s2` before and after.

## Done

- docs-check's counts before and after by kind and side; each item done or left with its reason.
- `cargo xtask check` passes, with signed commits.
- Your final message: the counts and what is left.
