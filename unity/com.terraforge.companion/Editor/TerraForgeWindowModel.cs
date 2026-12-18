using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.UIElements;
using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// The Model page: TerraForge's Add shape list with its settings and modifiers, bringing in
    /// glTF, FBX and OBJ files, Move, Turn and Resize with World or Local and snap (Unity's own
    /// handles), an In the scene list, and Edit shape through ProBuilder when it is installed.
    /// </summary>
    public partial class TerraForgeWindow
    {
        const string ModelsFolder = "Assets/TerraForge/Models";
        const string ProBuilderPackage = "com.unity.probuilder";
        const string GltfPackage = "com.unity.cloud.gltfast";

        static bool ProBuilderInstalled =>
            Type.GetType("UnityEngine.ProBuilder.ProBuilderMesh, Unity.ProBuilder") != null;

        static bool GltfInstalled =>
            Type.GetType("GLTFast.GltfImport, glTFast") != null;

        string ModelSignature() => ProBuilderInstalled + "|" + GltfInstalled;

        VisualElement ModelPage()
        {
            var p = TfUi.Pal;
            var page = new VisualElement();

            // ---- add a shape ----
            var add = TfUi.Card();
            add.Add(TfUi.Text("Add a shape", TfUi.HeadingSize, p.text, bold: true));
            add.Add(TfUi.Hint("The shape appears where the Scene view is looking, sitting on the ground, and is selected so you can move it straight away."));
            add.Add(TfUi.Space(6));
            var tiles = new VisualElement { style = { flexDirection = FlexDirection.Row, flexWrap = Wrap.Wrap } };
            foreach (ShapeKind kind in Enum.GetValues(typeof(ShapeKind)))
            {
                var k = kind;
                var b = TfUi.Button(TerraForgeShape.Label(k), $"Adds a {TerraForgeShape.Label(k).ToLowerInvariant()} to the scene. You can undo this.", () => status = AddShape(k),
                    TfButtonStyle.Normal, ShapeIcon(k));
                b.style.width = new Length(31, LengthUnit.Percent);
                b.style.flexGrow = 1;
                b.style.minHeight = 30f;
                TfUi.Margin(b, 0, 6, 6, 0);
                tiles.Add(b);
            }
            add.Add(tiles);
            page.Add(add);
            page.Add(TfUi.Space(6));

            // ---- the selected shape ----
            var selectedBox = new VisualElement();
            page.Add(selectedBox);
            TerraForgeShape shown = null;
            void FillSelected()
            {
                var shape = Selection.activeGameObject != null ? Selection.activeGameObject.GetComponent<TerraForgeShape>() : null;
                if (shape == shown && (shape == null) == (selectedBox.childCount == 0)) return;
                shown = shape;
                selectedBox.Clear();
                if (shape != null) selectedBox.Add(ShapeSettings(shape));
            }
            FillSelected();
            Action onSelection = FillSelected;
            Selection.selectionChanged += onSelection;
            page.RegisterCallback<DetachFromPanelEvent>(_ => Selection.selectionChanged -= onSelection);

            page.Add(MoveSection());
            page.Add(BringInSection());
            page.Add(SceneListSection(page));
            page.Add(EditShapeSection());
            var paint = TfUi.Card();
            paint.Add(TfUi.Text("Paint on the model", TfUi.HeadingSize, p.text, bold: true));
            paint.Add(TfUi.Hint("Paint colour, roughness, metal, bumps and glow onto the selected model in layers, like the app's Paint texture tool."));
            paint.Add(TfUi.Space(6));
            var paintRow = TfUi.Row();
            paintRow.Add(TfUi.Button("Paint on models", "Opens the Paint on models page for the selected model.", () => GoTo(Page.ModelPaint), TfButtonStyle.Normal, TfIcon.Brush));
            paint.Add(paintRow);
            page.Add(paint);
            return page;
        }

        static TfIcon ShapeIcon(ShapeKind k)
        {
            switch (k)
            {
                case ShapeKind.UvSphere:
                case ShapeKind.IcoSphere:
                case ShapeKind.Torus:
                case ShapeKind.Circle:
                    return TfIcon.Sphere;
                default:
                    return TfIcon.Cube;
            }
        }

        // ---------- shapes ----------

        VisualElement ShapeSettings(TerraForgeShape shape)
        {
            var so = new SerializedObject(shape);
            var section = new TfSection("model", "shape", TfKind.Shape, "Selected shape: " + shape.name,
                () => TerraForgeShape.Label(shape.kind) + (shape.repeatCount > 1 ? $", repeated {shape.repeatCount} times" : ""), true);
            var body = section.Body;
            SerializedProperty P(string name) => so.FindProperty(name);
            void Changed() => section.Refresh();
            switch (shape.kind)
            {
                case ShapeKind.Cube:
                case ShapeKind.Plane:
                    body.Add(TfUi.Slider(P("size"), "Size (m)", "Width of each side, in metres.", 0.05f, 50f, Changed));
                    break;
                case ShapeKind.Grid:
                    body.Add(TfUi.Slider(P("size"), "Size (m)", "Width of the grid, in metres.", 0.05f, 100f, Changed));
                    body.Add(TfUi.SliderInt(P("cutsX"), "Cuts across", "How many strips the grid has from side to side.", 1, 128));
                    body.Add(TfUi.SliderInt(P("cutsZ"), "Cuts along", "How many strips the grid has from front to back.", 1, 128));
                    break;
                case ShapeKind.Circle:
                    body.Add(TfUi.Slider(P("radius"), "Radius (m)", "Distance from the middle to the edge.", 0.05f, 50f, Changed));
                    body.Add(TfUi.SliderInt(P("points"), "Points", "How many corners go round the edge. More is rounder.", 3, 128));
                    body.Add(TfUi.Toggle(P("filled"), "Filled", "On: a flat disc. Off: only the ring of points, for building on."));
                    break;
                case ShapeKind.Cylinder:
                case ShapeKind.Cone:
                    body.Add(TfUi.Slider(P("radius"), shape.kind == ShapeKind.Cone ? "Bottom radius (m)" : "Radius (m)", "Distance from the middle to the side, in metres.", 0.05f, 50f, Changed));
                    if (shape.kind == ShapeKind.Cone)
                        body.Add(TfUi.Slider(P("topRadius"), "Top radius (m)", "0 makes a point; more cuts the top off flat.", 0f, 50f, Changed));
                    body.Add(TfUi.Slider(P("height"), "Height (m)", "From the bottom to the top, in metres.", 0.05f, 100f, Changed));
                    body.Add(TfUi.SliderInt(P("sides"), "Sides", "How many flat faces go round. More is rounder.", 3, 128));
                    break;
                case ShapeKind.UvSphere:
                    body.Add(TfUi.Slider(P("radius"), "Radius (m)", "Distance from the middle to the surface.", 0.05f, 50f, Changed));
                    body.Add(TfUi.SliderInt(P("segments"), "Segments", "How many strips go round, like the segments of an orange.", 3, 128));
                    body.Add(TfUi.SliderInt(P("rings"), "Rings", "How many rings go from top to bottom.", 2, 64));
                    break;
                case ShapeKind.IcoSphere:
                    body.Add(TfUi.Slider(P("radius"), "Radius (m)", "Distance from the middle to the surface.", 0.05f, 50f, Changed));
                    body.Add(TfUi.SliderInt(P("subdivisions"), "Detail", "Each step cuts every triangle into four. 0 is 20 triangles, 5 is over 20,000.", 0, 5));
                    break;
                case ShapeKind.Torus:
                    body.Add(TfUi.Slider(P("radius"), "Radius (m)", "From the middle of the ring to the middle of the tube.", 0.05f, 50f, Changed));
                    body.Add(TfUi.Slider(P("tubeRadius"), "Tube radius (m)", "How thick the tube is.", 0.01f, 25f, Changed));
                    body.Add(TfUi.SliderInt(P("segments"), "Segments", "How many pieces go round the ring.", 3, 128));
                    body.Add(TfUi.SliderInt(P("tubeSegments"), "Tube segments", "How many pieces go round the tube.", 3, 64));
                    break;
            }
            body.Add(TfUi.Toggle(P("smoothShading"), "Smooth shading", "Smooth blends the light across corners. Off shows every face flat.", Changed));

            body.Add(TfUi.Space(6));
            body.Add(TfUi.Text("Modifiers", TfUi.BodySize, TfUi.Pal.text, bold: true));
            body.Add(TfUi.Hint("Modifiers change the shape without losing its settings. Turn one off to get the shape back."));
            var mirror = TfUi.Row(12);
            TfUi.Add(mirror,
                TfUi.Toggle(P("mirrorX"), "Mirror X", "Copies the shape to the other side, left to right.", Changed),
                TfUi.Toggle(P("mirrorY"), "Mirror Y", "Copies the shape to the other side, top to bottom.", Changed),
                TfUi.Toggle(P("mirrorZ"), "Mirror Z", "Copies the shape to the other side, front to back.", Changed));
            body.Add(mirror);
            body.Add(TfUi.SliderInt(P("repeatCount"), "Repeat in a row (Array)", "How many copies stand in a row. 1 = no copies.", 1, 50));
            var bySize = new Vector3Field("Each copy moves (× size)") { tooltip = "Each copy moves by the shape's own size times this. 1, 0, 0 puts copies side by side." };
            bySize.BindProperty(P("repeatBySize"));
            body.Add(bySize);
            var byMetres = new Vector3Field("Plus (m)") { tooltip = "Each copy also moves by this many metres, for gaps between them." };
            byMetres.BindProperty(P("repeatByMetres"));
            body.Add(byMetres);
            body.Add(TfUi.SliderInt(P("subdivideLevels"), "Smooth by subdividing", "Each level cuts every face into four. 0 = off.", 0, 4));
            body.Add(TfUi.Toggle(P("subdivideSmooth"), "Round it off", "On: corners round off as the faces are cut. Off: the shape stays the same with more faces.", Changed));
            body.Add(TfUi.Hint("Round edges, Add thickness, Join or cut, and Use fewer faces are in ProBuilder (Edit shape, below): save the shape as a mesh first."));

            body.Add(TfUi.Space(6));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Save as a mesh asset", "Keeps this shape as a plain mesh in Assets/TerraForge/Models, so you can edit it with ProBuilder or use it in a prefab. Its settings are no longer kept. You can undo this.", () => status = BakeShape(shape), TfButtonStyle.Normal, TfIcon.Files),
                TfUi.Button("Back to its first settings", "Puts every setting back to how a new shape starts. You can undo this.", () =>
                {
                    Undo.RecordObject(shape, "Reset shape");
                    shape.Preset(shape.kind);
                    shape.Rebuild();
                    so.Update();
                    section.Refresh();
                    status = "Put the shape back to its first settings. You can undo this.";
                }, TfButtonStyle.Quiet));
            body.Add(row);
            return section;
        }

        static Transform ModelsParent(bool make)
        {
            var scene = CurrentSceneStatic();
            Transform root = scene != null ? scene.transform : null;
            Transform found = root != null ? root.Find("Models") : GameObject.Find("/Models")?.transform;
            if (found != null || !make) return found;
            var go = new GameObject("Models");
            Undo.RegisterCreatedObjectUndo(go, "Make the Models group");
            if (root != null) Undo.SetTransformParent(go.transform, root, "Make the Models group");
            return go.transform;
        }

        static TerraForgeScene CurrentSceneStatic()
        {
            var all = TerraForgeFind.All<TerraForgeScene>();
            return all.Length > 0 ? all[0] : null;
        }

        /// <summary>Where a new shape or model goes: where the Scene view looks, on the ground.</summary>
        static Vector3 PlacePoint()
        {
            var view = SceneView.lastActiveSceneView;
            Vector3 at = view != null ? view.pivot : Vector3.zero;
            if (GroundY(at, out float y)) at.y = y;
            return at;
        }

        static bool GroundY(Vector3 at, out float y)
        {
            y = 0f;
            var scene = CurrentSceneStatic();
            Terrain t = scene != null && scene.terrain != null ? scene.terrain : Terrain.activeTerrain;
            if (t == null || t.terrainData == null) return false;
            Vector3 local = at - t.transform.position, size = t.terrainData.size;
            if (local.x < 0 || local.z < 0 || local.x > size.x || local.z > size.z) return false;
            y = t.SampleHeight(at) + t.transform.position.y;
            return true;
        }

        /// <summary>Lifts or lowers an object so the bottom of what it draws touches the ground.</summary>
        static bool SitOnGround(GameObject go)
        {
            var renderers = go.GetComponentsInChildren<Renderer>();
            if (renderers.Length == 0) return false;
            Bounds b = renderers[0].bounds;
            foreach (var r in renderers) b.Encapsulate(r.bounds);
            if (!GroundY(b.center, out float y)) return false;
            go.transform.position += Vector3.up * (y - b.min.y);
            return true;
        }

        static string AddShape(ShapeKind kind)
        {
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            var go = new GameObject(TerraForgeShape.Label(kind));
            Undo.RegisterCreatedObjectUndo(go, "Add " + TerraForgeShape.Label(kind));
            var parent = ModelsParent(true);
            if (parent != null) go.transform.SetParent(parent, false);
            go.transform.position = PlacePoint();
            var shape = go.AddComponent<TerraForgeShape>();
            shape.Preset(kind);
            shape.Rebuild();
            go.GetComponent<MeshRenderer>().sharedMaterial = DefaultMaterial();
            go.AddComponent<MeshCollider>();
            SitOnGround(go);
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Add " + TerraForgeShape.Label(kind));
            Selection.activeGameObject = go;
            return $"Added a {TerraForgeShape.Label(kind).ToLowerInvariant()}. Its settings are on this page while it is selected. You can undo this.";
        }

        /// <summary>The render pipeline's own default material, the one Unity's built-in cubes get.</summary>
        static Material DefaultMaterial()
        {
            var temp = GameObject.CreatePrimitive(PrimitiveType.Cube);
            var mat = temp.GetComponent<MeshRenderer>().sharedMaterial;
            UnityEngine.Object.DestroyImmediate(temp);
            return mat;
        }

        static string BakeShape(TerraForgeShape shape)
        {
            EnsureFolder(ModelsFolder);
            var mesh = new Mesh { name = shape.name };
            shape.Build().Fill(mesh, shape.smoothShading);
            string path = AssetDatabase.GenerateUniqueAssetPath($"{ModelsFolder}/{Safe(shape.name)}.asset");
            AssetDatabase.CreateAsset(mesh, path);
            var go = shape.gameObject;
            var filter = go.GetComponent<MeshFilter>();
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            Undo.DestroyObjectImmediate(shape);
            Undo.RecordObject(filter, "Save shape as a mesh");
            filter.sharedMesh = mesh;
            var col = go.GetComponent<MeshCollider>();
            if (col != null) { Undo.RecordObject(col, "Save shape as a mesh"); col.sharedMesh = mesh; }
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Save shape as a mesh");
            EditorGUIUtility.PingObject(mesh);
            return $"Saved the shape as {path}. Undo brings its settings back; the mesh file stays.";
        }

        static string Safe(string name)
        {
            foreach (char c in Path.GetInvalidFileNameChars()) name = name.Replace(c, '_');
            return string.IsNullOrWhiteSpace(name) ? "Shape" : name;
        }

        static void EnsureFolder(string folder)
        {
            if (AssetDatabase.IsValidFolder(folder)) return;
            string parent = Path.GetDirectoryName(folder).Replace('\\', '/');
            EnsureFolder(parent);
            AssetDatabase.CreateFolder(parent, Path.GetFileName(folder));
        }

        // ---------- move, turn, resize ----------

        VisualElement MoveSection()
        {
            var section = new TfSection("model", "move", TfKind.Motion, "Move, turn and resize",
                () => (Tools.pivotRotation == PivotRotation.Local ? "Local" : "World") + (EditorSnapSettings.gridSnapEnabled ? ", snap on" : ", snap off"));
            var body = section.Body;
            body.Add(TfUi.Hint("These pick Unity's own handles in the Scene view, the same as the W, E and R keys. Drag a handle to change the selected objects. Edit > Undo takes each change back."));
            var tools = TfUi.Row();
            TfUi.Add(tools,
                TfUi.Button("Move (W)", "Arrows that move the selection.", () => { Tools.current = Tool.Move; SceneView.RepaintAll(); }, TfButtonStyle.Normal, TfIcon.Arrow),
                TfUi.Button("Turn (E)", "Rings that turn the selection.", () => { Tools.current = Tool.Rotate; SceneView.RepaintAll(); }, TfButtonStyle.Normal, TfIcon.Circle),
                TfUi.Button("Resize (R)", "Boxes that make the selection bigger or smaller.", () => { Tools.current = Tool.Scale; SceneView.RepaintAll(); }, TfButtonStyle.Normal, TfIcon.Cube));
            body.Add(tools);
            body.Add(TfUi.Space(4));
            body.Add(TfUi.Choice("Handles follow", "World: the handles line up with the scene. Local: they line up with the object, so Move goes along its own front.",
                new List<string> { "World", "Local" }, Tools.pivotRotation == PivotRotation.Local ? 1 : 0, i => { Tools.pivotRotation = i == 1 ? PivotRotation.Local : PivotRotation.Global; section.Refresh(); SceneView.RepaintAll(); }));
            body.Add(TfUi.Toggle("Snap moves to the grid", "Moves jump in steps of the size below instead of sliding freely.", EditorSnapSettings.gridSnapEnabled, v => { EditorSnapSettings.gridSnapEnabled = v; section.Refresh(); }));
            body.Add(TfUi.Slider("Move step (m)", "How far each snap step moves.", 0.01f, 10f, EditorSnapSettings.move.x, v => EditorSnapSettings.move = new Vector3(v, v, v)));
            body.Add(TfUi.Slider("Turn step (°)", "How far each turn step goes when you hold Ctrl (Cmd on a Mac) while turning.", 1f, 90f, EditorSnapSettings.rotate, v => EditorSnapSettings.rotate = v));
            body.Add(TfUi.Slider("Resize step", "How much each resize step adds when you hold Ctrl (Cmd on a Mac) while resizing. 0.1 = a tenth.", 0.01f, 1f, EditorSnapSettings.scale, v => EditorSnapSettings.scale = v));
            body.Add(TfUi.Space(4));
            var row = TfUi.Row();
            TfUi.Add(row,
                TfUi.Button("Put selected on the ground", "Lifts or lowers each selected object so its bottom touches the ground. You can undo this.", () => status = DropSelected()),
                TfUi.Button("Show selected (F)", "Moves the Scene view to the selection.", () =>
                {
                    if (SceneView.lastActiveSceneView != null && Selection.activeGameObject != null) SceneView.lastActiveSceneView.FrameSelected();
                }, TfButtonStyle.Quiet, TfIcon.Focus));
            body.Add(row);
            return section;
        }

        static string DropSelected()
        {
            var scene = CurrentSceneStatic();
            var picked = Selection.gameObjects;
            if (picked.Length == 0) return "Nothing is selected. Click an object in the Scene view or the Hierarchy first.";
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup(), moved = 0;
            foreach (var go in picked)
            {
                Undo.RecordObject(go.transform, "Put on the ground");
                var tfo = go.GetComponent<TerraForgeObject>();
                if (tfo != null && scene != null)
                {
                    ObjectInfo info = tfo.ToInfo(scene);
                    info.ground_offset = 0f;
                    tfo.Apply(info, scene);
                    moved++;
                }
                else if (SitOnGround(go)) moved++;
            }
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Put on the ground");
            return moved == 0 ? "None of the selected objects is over the ground." : $"Put {moved} {(moved == 1 ? "object" : "objects")} on the ground. You can undo this.";
        }

        // ---------- bring in a model ----------

        VisualElement BringInSection()
        {
            var section = new TfSection("model", "import", TfKind.Files, "Bring in a model",
                () => GltfInstalled ? "glTF, FBX and OBJ" : "FBX and OBJ; glTF needs glTFast");
            var body = section.Body;
            body.Add(TfUi.Hint("Pick a .glb, .gltf, .fbx or .obj file. A file outside this project is copied into Assets/TerraForge/Models first, with its textures. The model is placed where the Scene view looks."));
            body.Add(TfUi.CheckRow(true, false, "FBX and OBJ", "Unity reads these by itself."));
            body.Add(TfUi.CheckRow(GltfInstalled, true, "glTF (.glb, .gltf)", GltfInstalled ? "glTFast is installed." : "Needs the glTFast package from Unity.",
                GltfInstalled ? null : TfUi.Button("Add glTFast", "Adds Unity's glTFast package to this project through the Package Manager.", () =>
                {
                    UnityEditor.PackageManager.Client.Add(GltfPackage);
                    status = "Adding glTFast. Unity reloads when it is in.";
                }, TfButtonStyle.Quiet)));
            var pick = TfUi.Button("Bring in a model…", "Pick a model file and place it in the scene. You can undo the placing.", () =>
            {
                string path = EditorUtility.OpenFilePanelWithFilters("Bring in a model", "", new[] { "Models", "glb,gltf,fbx,obj", "All files", "*" });
                if (!string.IsNullOrEmpty(path)) status = BringInModel(path);
            }, TfButtonStyle.Primary, TfIcon.Import);
            pick.style.alignSelf = Align.FlexStart;
            pick.style.marginTop = 6f;
            body.Add(pick);
            return section;
        }

        static readonly string[] SideFiles = { ".bin", ".mtl", ".png", ".jpg", ".jpeg", ".tga", ".webp", ".ktx2", ".bmp" };

        static string BringInModel(string path)
        {
            string ext = Path.GetExtension(path).ToLowerInvariant();
            if (ext != ".glb" && ext != ".gltf" && ext != ".fbx" && ext != ".obj")
                return "Unity can bring in .glb, .gltf, .fbx and .obj files. Pick one of those.";
            string full = Path.GetFullPath(path).Replace('\\', '/');
            string project = Path.GetFullPath(Application.dataPath).Replace('\\', '/');
            string assetPath;
            if (full.StartsWith(project + "/"))
                assetPath = "Assets" + full.Substring(project.Length);
            else
            {
                string folder = $"{ModelsFolder}/{Safe(Path.GetFileNameWithoutExtension(path))}";
                EnsureFolder(folder);
                string dir = Path.GetDirectoryName(full);
                File.Copy(full, Path.Combine(folder, Path.GetFileName(full)), true);
                // Textures and buffers beside .gltf and .obj files, when the folder is small enough to be the model's own.
                if (ext == ".gltf" || ext == ".obj" || ext == ".fbx")
                {
                    var extra = Directory.GetFiles(dir).Where(f => SideFiles.Contains(Path.GetExtension(f).ToLowerInvariant())).ToList();
                    if (extra.Count <= 64)
                        foreach (var f in extra) File.Copy(f, Path.Combine(folder, Path.GetFileName(f)), true);
                }
                assetPath = $"{folder}/{Path.GetFileName(full)}";
                AssetDatabase.Refresh();
            }
            AssetDatabase.ImportAsset(assetPath);
            var model = AssetDatabase.LoadAssetAtPath<GameObject>(assetPath);
            if (model == null)
            {
                if (ext == ".glb" || ext == ".gltf")
                    return GltfInstalled ? $"glTFast could not read {Path.GetFileName(path)}. The Console says why." : $"Copied {Path.GetFileName(path)} into the project. Unity needs glTFast to read it: press Add glTFast on this page, then bring it in again.";
                return $"Unity could not read {Path.GetFileName(path)}. The Console says why.";
            }
            var go = (GameObject)PrefabUtility.InstantiatePrefab(model);
            Undo.RegisterCreatedObjectUndo(go, "Bring in " + model.name);
            var parent = ModelsParent(true);
            if (parent != null) go.transform.SetParent(parent, true);
            go.transform.position = PlacePoint();
            SitOnGround(go);
            Selection.activeGameObject = go;
            return $"Brought in {model.name} from {assetPath}. You can undo the placing; the file stays in the project.";
        }

        // ---------- in the scene ----------

        VisualElement SceneListSection(VisualElement page)
        {
            var section = new TfSection("model", "list", TfKind.Parts, "In the scene", () => "Shapes, models and TerraForge objects");
            var body = section.Body;
            var search = new ToolbarSearchField();
            search.style.width = StyleKeyword.Auto;
            search.style.marginBottom = 4f;
            body.Add(search);
            var items = new List<GameObject>();
            var list = new ListView
            {
                itemsSource = items,
                fixedItemHeight = 24,
                selectionType = SelectionType.Multiple,
            };
            list.style.height = 260f;
            list.makeItem = () =>
            {
                var row = new VisualElement { style = { flexDirection = FlexDirection.Row, alignItems = Align.Center } };
                var label = TfUi.Text("", TfUi.BodySize, TfUi.Pal.text, wrap: false);
                label.style.flexGrow = 1;
                var kind = TfUi.Hint("");
                kind.style.marginRight = 6f;
                var eye = TfUi.Button("Hide", "Hides or shows it in the Scene view only. The game still has it.", () => { }, TfButtonStyle.Quiet);
                var lockButton = TfUi.Button("Lock", "Locks or unlocks it, so a click in the Scene view can't pick it by mistake.", () => { }, TfButtonStyle.Quiet);
                foreach (var b in new[] { eye, lockButton }) { b.style.minWidth = 0f; TfUi.Pad(b, 1, 6); }
                row.Add(label); row.Add(kind); row.Add(eye); row.Add(lockButton);
                return row;
            };
            list.bindItem = (e, i) =>
            {
                var go = i < items.Count ? items[i] : null;
                var labels = e.Query<Label>().ToList();
                var buttons = e.Query<Button>().ToList();
                if (go == null) { labels[0].text = "(gone)"; return; }
                labels[0].text = go.name;
                labels[1].text = go.GetComponent<TerraForgeShape>() != null ? "Shape" : go.GetComponent<TerraForgeObject>() != null ? "TerraForge object" : "Model";
                var vis = SceneVisibilityManager.instance;
                TfUi.SetLabel(buttons[0], vis.IsHidden(go) ? "Show" : "Hide");
                TfUi.SetLabel(buttons[1], vis.IsPickingDisabled(go) ? "Unlock" : "Lock");
                buttons[0].clickable = new Clickable(() => { vis.ToggleVisibility(go, true); list.RefreshItems(); });
                buttons[1].clickable = new Clickable(() => { vis.TogglePicking(go, true); list.RefreshItems(); });
            };
            list.selectionChanged += picked =>
            {
                var gos = picked.OfType<GameObject>().Where(g => g != null).ToArray();
                if (gos.Length == 0) return;
                Selection.objects = gos;
                EditorGUIUtility.PingObject(gos[0]);
            };
            body.Add(list);
            var countLine = TfUi.Hint("");
            body.Add(countLine);
            body.Add(TfUi.Hint("Click to select, Shift or Ctrl to pick several. Press F over the Scene view to look at the selection."));

            void Fill()
            {
                string q = (search.value ?? "").Trim().ToLowerInvariant();
                var models = ModelsParent(false);
                IEnumerable<GameObject> all = TerraForgeFind.All<TerraForgeShape>().Select(s => s.gameObject)
                    .Concat(TerraForgeFind.All<TerraForgeObject>().Select(o => o.gameObject));
                if (models != null)
                    all = all.Concat(models.Cast<Transform>().Select(t => t.gameObject));
                var found = all.Distinct().Where(g => q.Length == 0 || g.name.ToLowerInvariant().Contains(q)).OrderBy(g => g.name).ToList();
                items.Clear();
                items.AddRange(found);
                list.RefreshItems();
                int shapes = found.Count(g => g.GetComponent<TerraForgeShape>() != null);
                int objects = found.Count(g => g.GetComponent<TerraForgeObject>() != null);
                countLine.text = $"{found.Count:N0} listed: {shapes:N0} shapes, {objects:N0} TerraForge objects, {found.Count - shapes - objects:N0} models.";
            }
            search.RegisterValueChangedCallback(_ => Fill());
            Fill();
            bool changed = false;
            Action onChange = () => changed = true;
            EditorApplication.hierarchyChanged += onChange;
            page.RegisterCallback<DetachFromPanelEvent>(_ => EditorApplication.hierarchyChanged -= onChange);
            page.schedule.Execute(() => { if (changed) { changed = false; Fill(); } }).Every(500);
            return section;
        }

        /// <summary>
        /// ProBuilder 6 (Unity 6) has no tool window: editing faces, edges and points is a tool
        /// context in the Scene view. This finds that context's type, or null on ProBuilder 5.
        /// </summary>
        static Type ProBuilderEditContext()
        {
            Type found = null;
            foreach (var t in TypeCache.GetTypesDerivedFrom<UnityEditor.EditorTools.EditorToolContext>())
            {
                if (t.IsAbstract || !t.Assembly.GetName().Name.StartsWith("Unity.ProBuilder")) continue;
                // ProBuilder's main context moves points, edges and faces; prefer it over any other.
                if (t.Name.Contains("Position")) return t;
                if (found == null) found = t;
            }
            return found;
        }

        /// <summary>True when Unity's menus have this item, so a missing one never logs an error.</summary>
        static bool MenuExists(string path)
        {
            int slash = path.LastIndexOf('/');
            if (slash <= 0) return false;
            string leaf = path.Substring(slash + 1);
            foreach (var item in Unsupported.GetSubmenus(path.Substring(0, slash)))
                if (string.Equals(item, path, StringComparison.OrdinalIgnoreCase) ||
                    item.EndsWith("/" + leaf, StringComparison.OrdinalIgnoreCase) ||
                    string.Equals(item, leaf, StringComparison.OrdinalIgnoreCase))
                    return true;
            return false;
        }

        static string RunProBuilderMenu(string path, string what)
        {
            if (!MenuExists(path))
                return $"This ProBuilder version has no {path.Replace("/", " > ")}. Look under Tools > ProBuilder for {what}.";
            return EditorApplication.ExecuteMenuItem(path)
                ? $"Opened ProBuilder's {what}."
                : $"ProBuilder could not open {what} for this selection.";
        }

        /// <summary>
        /// Makes the selected meshes ProBuilder meshes when they aren't yet, then turns on ProBuilder's
        /// editing: the Scene view's ProBuilder tool context on ProBuilder 6, the ProBuilder window on 5.
        /// </summary>
        string EditSelectedWithProBuilder()
        {
            var meshes = Selection.gameObjects.Where(g => g.GetComponent<MeshFilter>() != null).ToArray();
            if (meshes.Length == 0)
                return "Select a model in the Scene view or the Hierarchy first.";
            if (meshes.Any(g => g.GetComponent<TerraForgeShape>() != null))
                return "Save the TerraForge shape as a mesh asset first (Selected shape, above), then edit it with ProBuilder.";
            var pbType = Type.GetType("UnityEngine.ProBuilder.ProBuilderMesh, Unity.ProBuilder");
            bool made = false;
            if (pbType != null && meshes.Any(g => g.GetComponent(pbType) == null))
            {
                const string builderize = "Tools/ProBuilder/Object/Pro Builderize";
                if (!MenuExists(builderize) || !EditorApplication.ExecuteMenuItem(builderize))
                    return "ProBuilder could not turn the selection into ProBuilder meshes. Use Tools > ProBuilder > Object > Pro Builderize.";
                made = true;
            }
            string first = made ? "The selection is now a ProBuilder mesh (Edit > Undo takes that back). " : "";
            var context = ProBuilderEditContext();
            if (context != null)
            {
                // After Pro Builderize the selection's new components settle on the next editor update.
                EditorApplication.delayCall += () =>
                {
                    if (SceneView.lastActiveSceneView != null) SceneView.lastActiveSceneView.Focus();
                    UnityEditor.EditorTools.ToolManager.SetActiveContext(context);
                };
                return first + "Editing with ProBuilder: pick Vertex, Edge or Face in the Scene view's Tool Settings overlay. Esc goes back.";
            }
            const string window = "Tools/ProBuilder/ProBuilder Window";
            if (MenuExists(window) && EditorApplication.ExecuteMenuItem(window))
                return first + "Opened the ProBuilder window. Keys 1 to 4 switch between objects, points, edges and faces.";
            return first + "Use the Tool Context control at the top of the Scene view's Tools overlay to start editing with ProBuilder.";
        }

        // ---------- edit shape ----------

        VisualElement EditShapeSection()
        {
            bool installed = ProBuilderInstalled;
            var section = new TfSection("model", "edit", TfKind.Shape, "Edit shape",
                () => installed ? "With ProBuilder" : "Needs ProBuilder");
            var body = section.Body;
            body.Add(TfUi.Hint("TerraForge's Edit shape tools (pick faces, edges or points, extrude, inset, bevel, cut, UVs) are in Unity's ProBuilder package. A TerraForge shape needs Save as a mesh asset first."));
            if (!installed)
            {
                var add = TfUi.Button("Add ProBuilder", "Adds Unity's ProBuilder package to this project through the Package Manager.", () =>
                {
                    UnityEditor.PackageManager.Client.Add(ProBuilderPackage);
                    status = "Adding ProBuilder. Unity reloads when it is in.";
                }, TfButtonStyle.Primary, TfIcon.Parts);
                add.style.alignSelf = Align.FlexStart;
                add.style.marginTop = 6f;
                body.Add(add);
                return section;
            }
            var row = TfUi.Row();
            row.style.marginTop = 6f;
            TfUi.Add(row,
                TfUi.Button("Edit faces, edges and points", "Makes the selected meshes ProBuilder meshes if they aren't yet, then turns on ProBuilder's editing in the Scene view.", () => status = EditSelectedWithProBuilder(), TfButtonStyle.Primary, TfIcon.Shape),
                TfUi.Button("New ProBuilder shape", "Starts ProBuilder's shape tool: drag in the Scene view to draw a box, cylinder, stairs and more.", () => status = RunProBuilderMenu("Tools/ProBuilder/Editors/New Shape", "the shape tool"), TfButtonStyle.Normal, TfIcon.Parts),
                TfUi.Button("Lay out UVs", "Opens ProBuilder's UV editor for the selected ProBuilder mesh.", () => status = RunProBuilderMenu("Tools/ProBuilder/Editors/Open UV Editor", "the UV editor"), TfButtonStyle.Quiet));
            body.Add(row);
            body.Add(TfUi.Hint(ProBuilderEditContext() != null
                ? "While editing: pick Vertex, Edge or Face in the Tool Settings overlay of the Scene view, or press G to switch. Right-click for extrude, inset, bevel and the rest. Esc goes back to moving objects."
                : "In ProBuilder, keys 1 to 4 switch between objects, points, edges and faces."));
            return section;
        }
    }
}
