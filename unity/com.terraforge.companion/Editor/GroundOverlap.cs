using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Finds ground and water that are not part of a TerraForge scene but lie over its ground:
    /// another terrain, a big mesh such as the water check's test ground, or lakes and rivers
    /// added on their own. Two grounds in one place hide each other: from above, the higher one
    /// covers the grass and objects of the lower one, and from close up (under it) it vanishes,
    /// because ground is only drawn from above.
    /// </summary>
    public static class GroundOverlap
    {
        /// <summary>How much of the TerraForge ground a mesh must cover to count as ground.</summary>
        const float MeshShare = 0.25f;

        /// <summary>The ground of every TerraForge scene in the open scenes, flat on x and z.</summary>
        public static List<Rect> SceneAreas()
        {
            var areas = new List<Rect>();
            foreach (var s in TerraForgeFind.All<TerraForgeScene>())
                if (s.terrain != null && s.terrain.terrainData != null)
                    areas.Add(TerrainArea(s.terrain));
            return areas;
        }

        /// <summary>Where a scene export's ground will go: Unity x from -SizeX to 0, z from 0 to SizeZ.</summary>
        public static Rect ExportArea(float sizeX, float sizeZ) => new Rect(-sizeX, 0f, sizeX, sizeZ);

        static Rect TerrainArea(Terrain t)
        {
            var p = t.GetPosition();
            var size = t.terrainData.size;
            return new Rect(p.x, p.z, size.x, size.z);
        }

        static Rect Flat(Bounds b) => new Rect(b.min.x, b.min.z, b.size.x, b.size.z);

        /// <summary>The part of a's area that b covers, from 0 to 1.</summary>
        public static float Covered(Rect a, Rect b)
        {
            float w = Mathf.Min(a.xMax, b.xMax) - Mathf.Max(a.xMin, b.xMin);
            float h = Mathf.Min(a.yMax, b.yMax) - Mathf.Max(a.yMin, b.yMin);
            if (w <= 0f || h <= 0f) return 0f;
            float area = a.width * a.height;
            return area <= 0f ? 0f : w * h / area;
        }

        static bool InTerraForgeScene(Component c, TerraForgeScene skip)
        {
            var owner = c.GetComponentInParent<TerraForgeScene>();
            return owner != null && owner != skip;
        }

        static bool Under(Component c, TerraForgeScene scene) =>
            scene != null && c.transform.IsChildOf(scene.transform);

        /// <summary>
        /// Top-level objects with ground or water over any of the areas. Objects inside a TerraForge
        /// scene are left out, except those of <paramref name="replacing"/>, which an import removes.
        /// </summary>
        public static List<GameObject> Find(List<Rect> areas, TerraForgeScene replacing = null)
        {
            var found = new List<GameObject>();
            if (areas.Count == 0) return found;
            void Add(Component c)
            {
                if (Under(c, replacing)) return;
                // Name the outermost object that isn't a TerraForge scene, so hiding it hides all of it.
                var top = c.transform;
                while (top.parent != null && top.parent.GetComponent<TerraForgeScene>() == null) top = top.parent;
                if (!found.Contains(top.gameObject)) found.Add(top.gameObject);
            }

            foreach (var t in TerraForgeFind.All<Terrain>())
            {
                if (t.terrainData == null || InTerraForgeScene(t, replacing) || IsTerraForgeGround(t)) continue;
                var r = TerrainArea(t);
                if (areas.Any(a => Covered(a, r) > 0f)) Add(t);
            }
            foreach (var w in TerraForgeFind.All<TerraForgeWater>())
            {
                if (InTerraForgeScene(w, replacing)) continue;
                var renderers = w.GetComponentsInChildren<Renderer>();
                if (renderers.Any(r => areas.Any(a => Covered(a, Flat(r.bounds)) > 0f))) Add(w);
            }
            foreach (var r in TerraForgeFind.All<MeshRenderer>())
            {
                if (!r.enabled || InTerraForgeScene(r, replacing) || r.GetComponentInParent<TerraForgeWater>() != null) continue;
                var flat = Flat(r.bounds);
                // Big and flat like ground: covers a good part of the TerraForge ground and is wider than tall.
                if (flat.width < r.bounds.size.y * 2f || flat.height < r.bounds.size.y * 2f) continue;
                if (areas.Any(a => Covered(a, flat) >= MeshShare)) Add(r);
            }
            return found;
        }

        static bool IsTerraForgeGround(Terrain t)
        {
            var owner = t.GetComponentInParent<TerraForgeScene>();
            return owner != null && owner.terrain == t;
        }

        /// <summary>What is in the way of the TerraForge scenes in the open scenes now.</summary>
        public static List<GameObject> InTheWay() => Find(SceneAreas());

        /// <summary>Names for a sentence: "Ground and TerraForge Water".</summary>
        public static string Names(List<GameObject> objects)
        {
            var names = objects.Select(o => "\"" + o.name + "\"").ToList();
            if (names.Count <= 1) return names.FirstOrDefault() ?? "";
            return string.Join(", ", names.Take(names.Count - 1)) + " and " + names.Last();
        }

        /// <summary>Turns the objects off (not deleted). Edit > Undo turns them back on.</summary>
        public static void Hide(List<GameObject> objects)
        {
            Undo.IncrementCurrentGroup();
            foreach (var o in objects)
            {
                if (o == null) continue;
                Undo.RecordObject(o, "Hide ground in the way");
                o.SetActive(false);
            }
            Undo.SetCurrentGroupName("Hide ground in the way");
        }

        /// <summary>
        /// Before an import: when other ground or water lies where the new ground goes, asks whether
        /// to import into a new Unity scene instead. False when the person cancels.
        /// </summary>
        public static bool ConfirmImport(ImportPlan plan, out string message)
        {
            message = null;
            if (Application.isBatchMode || plan.scene == null || !plan.scene.terrain.Present) return true;
            var inTheWay = Find(new List<Rect> { ExportArea(plan.scene.terrain.SizeX, plan.scene.terrain.SizeZ) }, plan.replaces);
            if (inTheWay.Count == 0) return true;
            int choice = EditorUtility.DisplayDialogComplex("Other ground is already here",
                $"This Unity scene already has {Names(inTheWay)} where the TerraForge ground goes. Two grounds in one place hide each other: " +
                "from further away the higher one covers the grass and objects, and from close up it disappears.\n\n" +
                "Import into a new, empty Unity scene, or hide what is in the way and import here.",
                "New scene", "Cancel", "Hide it and import here");
            if (choice == 1)
            {
                message = "Nothing changed.";
                return false;
            }
            if (choice == 2)
            {
                Hide(inTheWay);
                return true;
            }
            if (!EditorSceneManager.SaveCurrentModifiedScenesIfUserWantsTo())
            {
                message = "Nothing changed.";
                return false;
            }
            EditorSceneManager.NewScene(NewSceneSetup.DefaultGameObjects, NewSceneMode.Single);
            plan.replaces = null;
            return true;
        }
    }
}
