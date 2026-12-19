using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Physics from TerraForge's "Export objects for Unity": each object kind's <c>physics</c> record in
    /// objects.json (version 2, described in docs/PHYSICS.md) turned into Unity colliders, a Rigidbody
    /// and a physics material on every object of that kind in the scene.
    /// </summary>
    public static class PhysicsImporter
    {
        /// <summary>One object kind's physics from objects.json, with the asset of this scene it matched.</summary>
        public class ExportPhysics
        {
            public string key;
            public string name;
            public string matchedAsset;
            public bool solid;
            public bool triggerZone;
            /// <summary>stays_still, pushed_by_physics or moved_by_logic.</summary>
            public string moves = "stays_still";
            public float weightKg = 10f;
            public float bounce = 0.1f;
            public float grip = 0.6f;
            /// <summary>box, ball, capsule, hull or mesh.</summary>
            public string shape = "box";
            /// <summary>In TerraForge's axes. <see cref="Center"/> gives Unity's.</summary>
            public Vector3 center;
            public Vector3 size = Vector3.one;
            public float radius = 0.5f;
            public float height = 2f;

            /// <summary>Unity = (-x, y, z), as everywhere else in the package.</summary>
            public Vector3 Center => new Vector3(-center.x, center.y, center.z);

            public string Summary()
            {
                string what = triggerZone ? "Trigger zone" : moves == "pushed_by_physics" ? "Pushed by physics" : moves == "moved_by_logic" ? "Moved by logic" : "Stays still";
                return $"{what}, {shape}";
            }
        }

        /// <summary>
        /// Read objects.json and match each object kind with physics to an asset of this scene: same id,
        /// the key without its "builtin:" part, or the same name.
        /// </summary>
        public static List<ExportPhysics> FromObjectsExport(TerraForgeScene root, string objectsJsonPath, out string problem)
        {
            problem = null;
            var list = new List<ExportPhysics>();
            object doc;
            try { doc = MiniJson.Parse(File.ReadAllText(objectsJsonPath)); }
            catch (Exception e) { problem = "objects.json could not be read: " + e.Message; return list; }
            if (!(doc is Dictionary<string, object> d) || !(d.TryGetValue("objects", out object objs) && objs is List<object> arr))
            {
                problem = "This file has no objects list. Pick the objects.json in TerraForge's unity_objects folder.";
                return list;
            }
            foreach (var o in arr.OfType<Dictionary<string, object>>())
            {
                if (!o.TryGetValue("physics", out object po) || !(po is Dictionary<string, object> p)) continue;
                var shape = p.TryGetValue("shape", out object so) && so is Dictionary<string, object> s ? s : new Dictionary<string, object>();
                var e = new ExportPhysics
                {
                    key = Str(o, "key"),
                    name = Str(o, "name"),
                    solid = Bool(p, "solid"),
                    triggerZone = Bool(p, "trigger_zone"),
                    moves = Str(p, "moves"),
                    weightKg = Num(p, "weight_kg", 10f),
                    bounce = Num(p, "bounce", 0.1f),
                    grip = Num(p, "grip", 0.6f),
                    shape = Str(shape, "kind"),
                    center = Vec(shape, "center", Vector3.zero),
                    size = Vec(shape, "size", Vector3.one),
                    radius = Num(shape, "radius", 0.5f),
                    height = Num(shape, "height", 2f),
                };
                string bare = e.key.StartsWith("builtin:") ? e.key.Substring("builtin:".Length) : e.key;
                AssetInfo a = root.assets.FirstOrDefault(x => x.id == e.key)
                    ?? root.assets.FirstOrDefault(x => x.id == bare)
                    ?? root.assets.FirstOrDefault(x => !string.IsNullOrEmpty(e.name) && string.Equals(x.name, e.name, StringComparison.OrdinalIgnoreCase));
                e.matchedAsset = a?.id;
                list.Add(e);
            }
            return list;
        }

        /// <summary>
        /// Give every object of the matched asset its collider, Rigidbody and physics material, replacing
        /// the colliders and Rigidbody it had. Undoable. Returns how many objects changed.
        /// </summary>
        public static int Apply(TerraForgeScene root, ExportPhysics p)
        {
            if (root.objectsParent == null || p.matchedAsset == null) return 0;
            // One physics material for the kind, shared by every copy, as in TerraForge.
            var mat = NeedsMaterial(p) ? Material(p) : null;
            int count = 0;
            foreach (var o in root.objectsParent.GetComponentsInChildren<TerraForgeObject>(true))
            {
                if (o.asset != p.matchedAsset) continue;
                ApplyTo(o.gameObject, p, mat);
                count++;
            }
            return count;
        }

        /// <summary>Bounce and grip other than Unity's own, or something that rolls and slides.</summary>
        static bool NeedsMaterial(ExportPhysics p) =>
            !p.triggerZone && (p.moves == "pushed_by_physics" || Mathf.Abs(p.bounce) > 1e-4f || Mathf.Abs(p.grip - 0.6f) > 1e-4f);

        /// <summary><paramref name="mat"/> is a PhysicsMaterial (PhysicMaterial before Unity 6), or null.</summary>
        public static void ApplyTo(GameObject go, ExportPhysics p, UnityEngine.Object mat)
        {
            foreach (var c in go.GetComponentsInChildren<Collider>(true))
                Undo.DestroyObjectImmediate(c);
            foreach (var r in go.GetComponentsInChildren<Rigidbody>(true))
                Undo.DestroyObjectImmediate(r);

            bool pushed = !p.triggerZone && p.moves == "pushed_by_physics";
            bool byLogic = !p.triggerZone && p.moves == "moved_by_logic";
            var made = new List<Collider>();
            switch (p.shape)
            {
                case "ball":
                {
                    var c = Undo.AddComponent<SphereCollider>(go);
                    c.center = p.Center;
                    c.radius = p.radius;
                    made.Add(c);
                    break;
                }
                case "capsule":
                {
                    var c = Undo.AddComponent<CapsuleCollider>(go);
                    c.center = p.Center;
                    c.radius = p.radius;
                    c.height = p.height;
                    c.direction = 1;
                    made.Add(c);
                    break;
                }
                case "hull":
                case "mesh":
                {
                    // Unity needs a wrapped (convex) mesh for anything that moves or is a trigger.
                    bool convex = p.shape == "hull" || pushed || byLogic || p.triggerZone;
                    foreach (var f in go.GetComponentsInChildren<MeshFilter>(true))
                    {
                        if (f.sharedMesh == null) continue;
                        var c = Undo.AddComponent<MeshCollider>(f.gameObject);
                        c.sharedMesh = f.sharedMesh;
                        c.convex = convex;
                        made.Add(c);
                    }
                    break;
                }
                default:
                {
                    var c = Undo.AddComponent<BoxCollider>(go);
                    c.center = p.Center;
                    c.size = p.size;
                    made.Add(c);
                    break;
                }
            }

            foreach (var c in made)
                c.isTrigger = p.triggerZone;

            if (pushed || byLogic)
            {
                var body = Undo.AddComponent<Rigidbody>(go);
                body.mass = Mathf.Max(0.001f, p.weightKg);
                body.isKinematic = byLogic;
            }

#if UNITY_6000_0_OR_NEWER
            if (mat is PhysicsMaterial pm)
#else
            if (mat is PhysicMaterial pm)
#endif
                foreach (var c in made)
                    c.sharedMaterial = pm;
        }

#if UNITY_6000_0_OR_NEWER
        static PhysicsMaterial Material(ExportPhysics p)
        {
            var m = new PhysicsMaterial($"{p.name} (TerraForge)");
#else
        static PhysicMaterial Material(ExportPhysics p)
        {
            var m = new PhysicMaterial($"{p.name} (TerraForge)");
#endif
            m.bounciness = Mathf.Clamp01(p.bounce);
            m.dynamicFriction = Mathf.Clamp01(p.grip);
            m.staticFriction = Mathf.Clamp01(p.grip);
            return m;
        }

        static string Str(Dictionary<string, object> d, string k) => d.TryGetValue(k, out object v) && v is string s ? s : "";
        static bool Bool(Dictionary<string, object> d, string k) => d.TryGetValue(k, out object v) && v is bool b && b;
        static float Num(Dictionary<string, object> d, string k, float fallback) =>
            d.TryGetValue(k, out object v) && v is double x ? (float)x : fallback;

        static Vector3 Vec(Dictionary<string, object> d, string k, Vector3 fallback)
        {
            if (!d.TryGetValue(k, out object v) || !(v is List<object> l) || l.Count < 3) return fallback;
            float At(int i) => l[i] is double x ? (float)x : 0f;
            return new Vector3(At(0), At(1), At(2));
        }
    }
}
