# Physical iPhone practice capture

This is an opt-in, local XCUITest for the existing Release build 0.48.0 (24) on one iPhone 16 Pro with the Russian interface and standard display scaling. It restarts the installed app. Finish any active match first. The first launch, regional confirmation and any required account setup must already be complete.

Use a Mac with Xcode, XcodeGen, Python 3, FFmpeg and ffprobe, a trusted USB cable and an unlocked phone with Developer Mode enabled. Use existing signing credentials and a provisioning profile that covers the separate UI test runner. The script builds and installs the test runner and compiles a Mac recorder. It never builds or reinstalls the game. The runner remains installed for reuse. No provisioning update, backend change or upload is part of this workflow.

Silence notifications, keep other apps closed and use a disposable practice profile. Screen contents, visible names and device playback audio are recorded. The recorder selects the multiplexed USB display. It does not select the camera or microphone. Keep the output private until reviewed.

From this directory, use an unused output folder and your own signing settings.

```sh
python3 -B -m unittest test_capture
python3 -B run.py "$HOME/Movies/omoba-take-01" \
  --team "$DEVELOPMENT_TEAM" --runner "$PRACTICE_TEST_BUNDLE"
```

The script checks the installed version and device, launches OMOBA and uses on-device text recognition to check the Russian UI. It opens offline practice, selects the first hero, handles the tutorial when present, buys the first recommended blade using match gold, checks its purchase state, steers past the base tower, and exercises attacks and abilities. The match is still in progress at the end. Exit the app after viewing the final state.

The private output folder contains the original MP4, test log and Xcode result bundle. Xcode attachments include screen images and identifiers. Review the opening transition and any notifications before sharing a copy. The test is sensitive to screen layout, language and the English Xcode log format. Revalidate the coordinates and screen checks before changing any device or build guard.

`python3 verify.py /path/to/practice.mp4` rechecks decoding, stream timing, sustained turquoise river visibility large magenta frames and sustained patches of bright pink at two samples per second. These color checks are specific to this map. Inspect the footage to confirm actual hits, readable labels and sound. The script does not assert a win or a particular bot outcome. It does not exercise account creation, deletion, matchmaking, communication, real payments or any other online flow.

## Test the updated gallery and Cyrillic overhead names

For a separately signed **local Release preview** of 0.48.0 with the CLI package build number 1, use an isolated identifier ending in `.OMOBAPracticePreview`. Install the matching game package separately. The runner never signs or installs a game. Run the command above with `--preview-bundle "$PREVIEW_BUNDLE_ID"` added. Keep the production app, preview and test runner identifiers distinct.

Preview mode selects the Russian language and offline practice through the game's existing launch switches. It locates the practice button by its rendered label and expects at least six card labels and a readable Warrior choice. The archived production build 24 retains its own selection step for comparison.

After the preview test, the Mac samples one frame per second starting at 35 seconds. On-device screenshots and recordings can contain identifiers. The sampled images are temporary. Local Vision OCR must find a level and Cyrillic name above a red health bar and blue mana bar. The extra checks exclude the target panel and kill feed. Failure to find an example can also mean that no enemy was close enough, mana was empty, or the text was obscured. Review the frames before diagnosing a missing font. This check covers one visible example in Russian.
