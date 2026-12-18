# Testing the Unity package in Unity 6

This checks that TerraForge's water and looks come out right in Unity. It takes about 15 minutes
the first time, most of it Unity importing. You need a Windows, Mac or Linux computer that runs
Unity 6.

The check opens a small test project, builds a scene from TerraForge's own export files (a
64 m square of ground with a lake in a bowl and a river down a valley), and saves seven pictures
of it: one per look, and one of the ink-style water. TerraForge rendered the same scene from the
same camera, so you can put the two side by side.

## 1. Install Unity 6

1. Install [Unity Hub](https://unity.com/download) if you don't have it, and sign in.
2. In Unity Hub, open **Installs** and press **Install Editor**.
3. Choose **Unity 6.3 LTS** (6000.3). Later Unity 6 versions work too (CI builds the package
   with Unity 6.6 on every change), and so does Unity 6.0 LTS. The test project was made with
   6000.3.31f1, but you don't need that exact version.
4. No extra modules are needed. Untick the build support modules if you want a smaller download.

## 2. Get the latest TerraForge code

Pull the latest `main` branch (or download it from GitHub as a zip and unzip it). The test
project is the folder `unity/TestProject` inside it. It uses the Unity package from
`unity/com.terraforge.companion` next to it, so keep the two folders together.

## 3. Open the test project

1. In Unity Hub, open **Projects**, press the arrow next to **Add** and choose
   **Add project from disk**.
2. Pick the folder `unity/TestProject` (the one that has `Assets`, `Packages` and
   `ProjectSettings` inside it). Don't pick `unity` or `unity/com.terraforge.companion`.
3. If the **Editor Version** column says the version is not installed, click it and choose the
   Unity 6 you installed.
4. Click the project to open it.
5. Unity may ask about the version:
   - "Change Editor version?" or "Opening project in non-matching Editor installation": choose
     **Change Version** or **Continue**.
   - A question about upgrading the project to a newer version: choose **Upgrade** or
     **Confirm**. Nothing is lost: only the test project's own settings change, and git
     ignores everything but the version file.
   - "Enter Safe Mode?": this means a script did not compile. Choose **Enter Safe Mode**, then
     go to section 10 below and send the Console errors.
6. The first open takes several minutes while Unity imports URP and the TerraForge package.

## 4. Check the Console is clean

1. Open the Console: **Window > General > Console** (or Ctrl+Shift+C, Cmd+Shift+C on a Mac).
2. Press **Clear**. Red messages that stay after Clear are real errors.
3. The three counters at the top right of the Console should show **0** red errors. Yellow
   warnings are fine unless they mention TerraForge.

## 5. The TerraForge menus

The **TerraForge** menu is in the menu bar at the top of the Unity window, next to **Window**
and **Help**. On a Mac it is in the menu bar at the top of the screen.

| Menu item | What it does |
| --- | --- |
| **TerraForge > Run water and look check** | The whole check. It sets up URP, builds the test scene, checks every TerraForge shader, saves the seven pictures and `report.txt`, then shows the folder they are in. Only in this test project. |
| **TerraForge > Set up URP for TerraForge** | Turns on **Depth Texture** and **Opaque Texture** in every URP settings asset the project uses (and makes one if there is none), sets the renderer to copy depth after opaque objects, and adds the **TerraForge Look** renderer feature. Water needs the first two to see the ground under it, and the looks need the feature. **Edit > Undo** takes it back. The check runs this for you. |
| **TerraForge > Open TerraForge window** | The package's main window (also under **Window > TerraForge**). Its pages cover every job: importing a scene, sky and weather, water, looks, the brushes, effects, pictures and Library models, each with its own step-by-step guide. Not needed for this check. |
| **TerraForge > Import the sample scene** | Copies the package's small sample scene into `Assets/Samples/TerraForge Companion` and imports it into the open scene, to practise on. The same button is on the window's **Start here** page. |
| **TerraForge > Tutorials and help** | Opens the window on **Start here**, which checks the project is ready and has a button for each job. All the guides are also in `unity/com.terraforge.companion/Documentation~/Tutorials.md`. |

## 6. Run the check

1. Choose **TerraForge > Run water and look check**.
2. Unity is busy for up to a minute while it renders. Then a window says **"The check passed."**
   or **"The check found problems."**, and a file browser opens on the results.
3. The Console also gets a line: "TerraForge water and look check: passed. See .../report.txt".

The results are in `unity/TestProject/CheckResults`, next to `Assets`. Unity's Project window
does not show this folder. To find it yourself, right-click **Assets** in the Project window,
choose **Show in Explorer** (**Reveal in Finder** on a Mac) and open `CheckResults` beside it.

## 7. Read report.txt

Open `CheckResults/report.txt`. It should show:

- **Unity and URP versions** at the top.
- **Colour space: Linear** (the check sets this).
- **Set up URP for TerraForge**: what it changed. On the first run this lists the URP assets
  it made or changed; on later runs, "nothing to change".
- **Water depth: available before the water draws.** Anything else means the water cannot
  see the ground under it.
- **Look feature path: render graph.** That is right for Unity 6. (Unity 6.0 to 6.2 say
  "Compatibility Mode" instead if you turned that on in the URP settings; Unity 6.3 and later
  always use the render graph.)
- **Shaders**: every line ends in **OK**. "ERRORS", "NOT FOUND" or "not supported" is a problem.
- **Pictures**: the seven files.
- **Errors and TerraForge warnings in the Console during the check: none.**
- **Result: PASSED.**

## 8. Compare the pictures

TerraForge's own pictures of the same scene are in `unity/TestProject/Reference`, with the same
numbers and names. `Reference/all-looks.jpg` shows all seven on one page. Open each picture in
`CheckResults` next to the one with the same name in `Reference`.

In every picture:

- The camera looks over a river at the bottom towards a round lake at the right, with the far
  edge of the ground square across the middle. If the lake is on the **left**, the scene is
  mirrored: that is a bug.
- The water is see-through near the shore. You can see the ground under the edge of the lake
  and the river, and the water gets darker towards the middle, where it is deeper. Water that
  is one flat colour all over, with no ground showing through, means the water gets no depth.
- No pink or black areas. Pink means a shader failed.

Picture by picture:

| Picture | What to look for |
| --- | --- |
| `1-Natural` | Plain lighting, no lines. Blue-grey sky, the lake blue-green with small waves and a white foam edge, the river greener, with foam along both banks. |
| `2-InkOnPaper` | Cream paper with grain over everything, including the sky. Thin dark ink lines along the far edges of the ground square. Fine diagonal pen hatching in the shaded parts, such as the river. Colours washed out towards grey. |
| `3-SoftToon` | Like Natural, but the light comes in a few flat bands instead of smooth shading, with thin soft outlines along the ground's edges. |
| `4-Watercolour` | Soft paper texture with a light wash, colours paler and blotchy, edges soft. Faint outlines. |
| `5-FlatAndGolden` | Warm, golden light, the ground a flat warm colour in broad bands. Few or no outlines. |
| `6-BoldCartoon` | Thick black outlines along the far edges of the ground square, strong flat colours, a darker and greyer ground, and a dark edge under the river's near bank. |
| `7-InkOnPaper-ink-water` | Ink on paper again, but the water is drawn as ink too: pale paper-coloured water with ink rings inside the lake and a few ink strokes on the river, instead of blue water. |

Some differences are expected, because Unity and TerraForge draw shadows and grain differently:

- Paper grain and hatching lines won't sit in exactly the same places.
- Shadows may be a little softer or sharper, and the light a little brighter or darker.
- The foam pattern on the water may differ in detail.

These are problems:

- Water missing, or water with no ground showing through near the shore.
- No ink lines at all in Ink on paper or Bold cartoon.
- No paper grain in Ink on paper or Watercolour.
- All seven pictures looking the same (the look is not being applied).
- Pink or black areas, or a black picture.

## 9. Look around (optional)

The check leaves its scene open (`Assets/WaterLookCheck.unity`). Open a new scene (**File > New Scene**)
before importing a TerraForge scene, so the check's own ground and water aren't in its way.

- In the **Hierarchy**, select **TerraForge Look**. In the Inspector, open the component's menu
  (the three dots), choose **Look** and pick another one. The Game view changes.
- Select **TerraForge Weather** and untick **Hold still**, then press **Play**: the waves move.
- Expand **Water check water**: each lake and river under it has a **TerraForge Water Body**
  component where you can change how it looks.

## 10. If something looks wrong

Send these:

1. `CheckResults/report.txt`.
2. The pictures from `CheckResults` that look wrong (or all seven).
3. The Console errors: click each red message, then copy the full text from the bottom half of
   the Console (select it and press Ctrl+C), or take a screenshot with the message selected.
4. Your Unity version: **Help > About Unity**, or the version shown next to the project in
   Unity Hub.

## How the reference pictures are made

`cargo run -p tf_render --example unity_reference --release -- <folder>` renders the test scene
in TerraForge with the same ground, water, weather, camera and picture size as the Unity check.
The scene comes from `tf_water::test_scene`, which also writes the test project's sample files
(`TF_UPDATE_UNITY=1 cargo test -p tf_water`). After changing the water or a look, render the
pictures again and save them as JPEG in `unity/TestProject/Reference`.
