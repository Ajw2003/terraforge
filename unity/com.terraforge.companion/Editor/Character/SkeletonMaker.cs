using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Turns a skeleton plan into Unity bones and a skinned mesh, works out skin weights the way
    /// TerraForge does (tf_anim::weights), makes Humanoid avatars, and sets up characters that
    /// already have a skeleton.
    /// </summary>
    public static class SkeletonMaker
    {
        public const string Folder = "Assets/TerraForge/Characters";

        /// <summary>The mesh a model shows, and where it sits: its own, or its one mesh part.</summary>
        public static (GameObject holder, Mesh mesh, int parts) FindMesh(GameObject go)
        {
            if (go == null) return (null, null, 0);
            var own = go.GetComponent<MeshFilter>();
            if (own != null && own.sharedMesh != null) return (go, own.sharedMesh, 1);
            var skinned = go.GetComponent<SkinnedMeshRenderer>();
            if (skinned != null && skinned.sharedMesh != null) return (go, skinned.sharedMesh, 1);
            var filters = go.GetComponentsInChildren<MeshFilter>().Where(f => f.sharedMesh != null).ToArray();
            if (filters.Length == 1) return (filters[0].gameObject, filters[0].sharedMesh, 1);
            return (null, null, filters.Length);
        }

        /// <summary>Does this object already move with bones?</summary>
        public static bool HasBones(GameObject go) =>
            go != null && go.GetComponentsInChildren<SkinnedMeshRenderer>().Any(s => s.bones != null && s.bones.Length > 0);

        // ---------- making the skeleton ----------

        /// <summary>Make bones from the plan, and swap the mesh for a skinned copy. Returns what happened.</summary>
        public static string Build(TerraForgeRig rig)
        {
            var go = rig.gameObject;
            var mesh = rig.sourceMesh;
            if (mesh == null) return "The model's mesh is missing, so the skeleton can't be made.";
            if (!mesh.isReadable) return $"Unity can't read the mesh {mesh.name}. Tick Read/Write in its model's import settings, then try again.";
            if (rig.plan.Count == 0) return "Guess the joints first.";

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            if (PrefabUtility.IsPartOfPrefabInstance(go))
            {
                var root = PrefabUtility.GetOutermostPrefabInstanceRoot(go);
                PrefabUtility.UnpackPrefabInstance(root, PrefabUnpackMode.Completely, InteractionMode.UserAction);
            }

            // Keep the plain mesh as an asset, so the skeleton can be taken off again.
            EnsureFolder(Folder);
            if (!AssetDatabase.Contains(mesh))
            {
                var keep = UnityEngine.Object.Instantiate(mesh);
                keep.name = mesh.name;
                AssetDatabase.CreateAsset(keep, AssetDatabase.GenerateUniqueAssetPath($"{Folder}/{Safe(go.name)} mesh.asset"));
                Undo.RecordObject(rig, "Make skeleton");
                rig.sourceMesh = keep;
                mesh = keep;
            }

            // Take the look off the plain mesh.
            Material[] materials = new Material[0];
            var shape = go.GetComponent<TerraForgeShape>();
            if (shape != null) Undo.DestroyObjectImmediate(shape);
            var meshRenderer = go.GetComponent<MeshRenderer>();
            if (meshRenderer != null) { materials = meshRenderer.sharedMaterials; Undo.DestroyObjectImmediate(meshRenderer); }
            var filter = go.GetComponent<MeshFilter>();
            if (filter != null) Undo.DestroyObjectImmediate(filter);

            // Bones: each starts where its dot is, with no turn, so its axes match the object's.
            var bones = new Transform[rig.plan.Count];
            for (int i = 0; i < rig.plan.Count; i++)
            {
                var b = rig.plan[i];
                var bone = new GameObject(b.name).transform;
                Undo.RegisterCreatedObjectUndo(bone.gameObject, "Make skeleton");
                Transform parent = b.parent >= 0 ? bones[b.parent] : go.transform;
                bone.SetParent(parent, false);
                Vector3 parentHead = b.parent >= 0 ? rig.plan[b.parent].head : Vector3.zero;
                bone.localPosition = b.head - parentHead;
                bone.localRotation = Quaternion.identity;
                bone.localScale = Vector3.one;
                bones[i] = bone;
            }
            // End markers, so Unity's tools draw the last bone of each limb to its end.
            for (int i = 0; i < rig.plan.Count; i++)
            {
                if (rig.plan[i].tipChild >= 0) continue;
                var end = new GameObject(rig.plan[i].name + "_end").transform;
                Undo.RegisterCreatedObjectUndo(end.gameObject, "Make skeleton");
                end.SetParent(bones[i], false);
                end.localPosition = rig.plan[i].tip - rig.plan[i].head;
            }

            // The skinned copy of the mesh.
            var skin = UnityEngine.Object.Instantiate(mesh);
            skin.name = mesh.name + " (skinned)";
            skin.boneWeights = Weights(skin, rig);
            var bind = new Matrix4x4[bones.Length];
            for (int i = 0; i < bones.Length; i++)
                bind[i] = Matrix4x4.Translate(-rig.plan[i].head);
            skin.bindposes = bind;
            EnsureFolder(Folder);
            string path = AssetDatabase.GenerateUniqueAssetPath($"{Folder}/{Safe(go.name)} skin.asset");
            AssetDatabase.CreateAsset(skin, path);

            var smr = Undo.AddComponent<SkinnedMeshRenderer>(go);
            smr.sharedMesh = skin;
            smr.sharedMaterials = materials;
            smr.bones = bones;
            smr.rootBone = bones[0];
            smr.updateWhenOffscreen = false;
            smr.localBounds = skin.bounds;

            Undo.RecordObject(rig, "Make skeleton");
            rig.built = true;
            rig.bones = bones.ToList();
            rig.boneNames = rig.plan.Select(b => string.IsNullOrEmpty(b.humanName) ? b.name : b.humanName).ToList();
            rig.StoreRest();
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Make skeleton");
            EditorUtility.SetDirty(rig);
            return $"Made a skeleton of {bones.Length} bones and saved the skinned mesh as {path}. Select a bone and turn it to pose, or use a ready-made pose.";
        }

        /// <summary>Which bones move each corner, closer bones pulling harder, smoothed across the surface.</summary>
        static BoneWeight[] Weights(Mesh mesh, TerraForgeRig rig)
        {
            var positions = mesh.vertices;
            int n = positions.Length, boneCount = rig.plan.Count;
            var segA = new Vector3[boneCount];
            var segB = new Vector3[boneCount];
            for (int i = 0; i < boneCount; i++) { segA[i] = rig.plan[i].head; segB[i] = rig.TipOf(i); }
            Vector3 lo = mesh.bounds.min, hi = mesh.bounds.max;
            float scale = Mathf.Max(Mathf.Max(hi.x - lo.x, hi.y - lo.y, hi.z - lo.z), 1e-3f);
            int rootBone = rig.plan.FindIndex(b => b.parent < 0);
            float centerX = rootBone >= 0 ? segA[rootBone].x : (lo.x + hi.x) * 0.5f;
            float margin = 0.02f * scale;
            float eps = Mathf.Pow(0.01f * scale, 2f);

            // In Unity's space the character's left is -X.
            bool Allowed(int bone, float x)
            {
                switch (rig.plan[bone].side)
                {
                    case RigSide.Left: return x < centerX + margin;
                    case RigSide.Right: return x > centerX - margin;
                    default: return true;
                }
            }

            // Corners in the same spot (seams) get the same weights.
            float cell = Mathf.Max(scale * 1e-5f, 1e-7f);
            var map = new Dictionary<(long, long, long), int>();
            var groupOf = new int[n];
            var groupPos = new List<Vector3>();
            for (int v = 0; v < n; v++)
            {
                var p = positions[v];
                var key = ((long)Mathf.Round(p.x / cell), (long)Mathf.Round(p.y / cell), (long)Mathf.Round(p.z / cell));
                if (!map.TryGetValue(key, out int g)) { g = groupPos.Count; groupPos.Add(p); map[key] = g; }
                groupOf[v] = g;
            }
            int groups = groupPos.Count;

            var raw = new List<(int bone, float w)>[groups];
            for (int g = 0; g < groups; g++)
            {
                var p = groupPos[g];
                var ws = new List<(int, float)>();
                for (int b = 0; b < boneCount; b++)
                {
                    if (!Allowed(b, p.x)) continue;
                    float d = RigFit.DistanceToSegment(p, segA[b], segB[b]);
                    ws.Add((b, 1f / Mathf.Pow(d * d + eps, 2f)));
                }
                if (ws.Count == 0) for (int b = 0; b < boneCount; b++) ws.Add((b, 1f));
                raw[g] = Top(ws, 6);
            }

            var neighbours = new HashSet<int>[groups];
            for (int g = 0; g < groups; g++) neighbours[g] = new HashSet<int>();
            var tris = mesh.triangles;
            for (int t = 0; t + 2 < tris.Length; t += 3)
            {
                int a = groupOf[tris[t]], b = groupOf[tris[t + 1]], c = groupOf[tris[t + 2]];
                void Join(int x, int y) { if (x != y) { neighbours[x].Add(y); neighbours[y].Add(x); } }
                Join(a, b); Join(b, c); Join(c, a);
            }
            int passes = Mathf.RoundToInt(Mathf.Clamp01(rig.softness) * 6f);
            for (int pass = 0; pass < passes; pass++)
            {
                var next = new List<(int bone, float w)>[groups];
                for (int g = 0; g < groups; g++)
                {
                    if (neighbours[g].Count == 0) { next[g] = raw[g]; continue; }
                    var sum = new Dictionary<int, float>();
                    foreach (var (b, w) in raw[g]) sum[b] = (sum.TryGetValue(b, out var s) ? s : 0f) + w * 0.5f;
                    float share = 0.5f / neighbours[g].Count;
                    foreach (int nb in neighbours[g])
                        foreach (var (b, w) in raw[nb]) sum[b] = (sum.TryGetValue(b, out var s) ? s : 0f) + w * share;
                    var ws = sum.Where(kv => Allowed(kv.Key, groupPos[g].x)).Select(kv => (kv.Key, kv.Value)).ToList();
                    next[g] = ws.Count == 0 ? raw[g] : Top(ws, 6);
                }
                raw = next;
            }

            var result = new BoneWeight[n];
            for (int v = 0; v < n; v++)
            {
                var top = Top(raw[groupOf[v]].ToList(), 4);
                var bw = new BoneWeight();
                if (top.Count > 0) { bw.boneIndex0 = top[0].bone; bw.weight0 = top[0].w; }
                if (top.Count > 1) { bw.boneIndex1 = top[1].bone; bw.weight1 = top[1].w; }
                if (top.Count > 2) { bw.boneIndex2 = top[2].bone; bw.weight2 = top[2].w; }
                if (top.Count > 3) { bw.boneIndex3 = top[3].bone; bw.weight3 = top[3].w; }
                result[v] = bw;
            }
            return result;
        }

        static List<(int bone, float w)> Top(List<(int, float)> ws, int keep)
        {
            var sorted = ws.OrderByDescending(x => x.Item2).ThenBy(x => x.Item1).Take(keep).ToList();
            float sum = sorted.Sum(x => x.Item2);
            return sorted.Select(x => (x.Item1, sum > 0f ? x.Item2 / sum : 0f)).ToList();
        }

        /// <summary>Take the skeleton off and put the plain mesh back.</summary>
        public static string Remove(TerraForgeRig rig)
        {
            var go = rig.gameObject;
            var smr = go.GetComponent<SkinnedMeshRenderer>();
            if (smr == null || rig.sourceMesh == null) return "There is no skeleton made here to take off.";
            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            var materials = smr.sharedMaterials;
            var animator = go.GetComponent<Animator>();
            if (animator != null) Undo.DestroyObjectImmediate(animator);
            foreach (var b in rig.bones.Where(b => b != null && b.parent == go.transform).ToList())
                Undo.DestroyObjectImmediate(b.gameObject);
            Undo.DestroyObjectImmediate(smr);
            var filter = Undo.AddComponent<MeshFilter>(go);
            filter.sharedMesh = rig.sourceMesh;
            var mr = Undo.AddComponent<MeshRenderer>(go);
            mr.sharedMaterials = materials;
            Undo.RecordObject(rig, "Remove skeleton");
            rig.built = false;
            rig.bones.Clear();
            rig.boneNames.Clear();
            rig.restPosition.Clear();
            rig.restRotation.Clear();
            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Remove skeleton");
            return "Took the skeleton off. The joint dots are still there to move and make again.";
        }

        // ---------- characters that already have a skeleton ----------

        /// <summary>Set up the TerraForge character on a model that already has bones (Humanoid or not).</summary>
        public static TerraForgeRig Adopt(GameObject go)
        {
            var rig = go.GetComponent<TerraForgeRig>();
            if (rig == null) rig = Undo.AddComponent<TerraForgeRig>(go);
            Undo.RecordObject(rig, "Use as a character");
            rig.built = true;
            rig.bones.Clear();
            rig.boneNames.Clear();
            var animator = go.GetComponentInChildren<Animator>();
            if (animator != null && animator.isHuman)
            {
                foreach (HumanBodyBones hb in Enum.GetValues(typeof(HumanBodyBones)))
                {
                    if (hb == HumanBodyBones.LastBone) continue;
                    var t = animator.GetBoneTransform(hb);
                    if (t == null) continue;
                    rig.bones.Add(t);
                    rig.boneNames.Add(hb.ToString());
                }
            }
            else
            {
                var all = go.GetComponentsInChildren<SkinnedMeshRenderer>().SelectMany(s => s.bones ?? new Transform[0]).Where(b => b != null).Distinct().ToList();
                foreach (var b in all)
                {
                    rig.bones.Add(b);
                    rig.boneNames.Add(HumanNames.Humanoid(b.name) ?? b.name);
                }
            }
            rig.body = GuessBody(rig);
            rig.StoreRest();
            EditorUtility.SetDirty(rig);
            return rig;
        }

        public static RigBody GuessBody(TerraForgeRig rig)
        {
            if (rig.boneNames.Contains("LeftFrontUpperLeg")) return RigBody.FourLegs;
            int human = rig.boneNames.Count(n => HumanNames.Bones.Contains(n));
            if (human >= 10) return RigBody.TwoLegs;
            return rig.bones.Count <= 1 ? RigBody.OnePiece : RigBody.Chain;
        }

        // ---------- Humanoid ----------

        /// <summary>The model file an object comes from, if it is an FBX or similar that Unity imports.</summary>
        public static ModelImporter ImporterOf(GameObject go)
        {
            var source = PrefabUtility.GetCorrespondingObjectFromOriginalSource(go);
            string path = source != null ? AssetDatabase.GetAssetPath(source) : "";
            return string.IsNullOrEmpty(path) ? null : AssetImporter.GetAtPath(path) as ModelImporter;
        }

        /// <summary>Switch an imported model to Humanoid, so Unity's Humanoid clips play on it.</summary>
        public static string MakeImportedHumanoid(ModelImporter importer)
        {
            importer.animationType = ModelImporterAnimationType.Human;
            importer.avatarSetup = ModelImporterAvatarSetup.CreateFromThisModel;
            importer.SaveAndReimport();
            var avatar = AssetDatabase.LoadAllAssetsAtPath(importer.assetPath).OfType<Avatar>().FirstOrDefault();
            if (avatar != null && avatar.isValid && avatar.isHuman)
                return $"{Path.GetFileName(importer.assetPath)} is now Humanoid. Unity matched its bones.";
            return $"{Path.GetFileName(importer.assetPath)} is set to Humanoid, but Unity couldn't match all its bones. Select the model file and press Configure in the Inspector's Rig tab to fix them.";
        }

        /// <summary>Make a Humanoid avatar for a skeleton made here, and give the character an Animator using it.</summary>
        public static string MakeBuiltHumanoid(TerraForgeRig rig)
        {
            var go = rig.gameObject;
            var names = HumanTrait.BoneName;
            var human = new List<HumanBone>();
            for (int i = 0; i < rig.plan.Count && i < rig.bones.Count; i++)
            {
                string want = rig.plan[i].humanName;
                if (string.IsNullOrEmpty(want) || rig.bones[i] == null) continue;
                string unityName = names.FirstOrDefault(n => n.Replace(" ", "") == want);
                if (unityName == null) continue;
                human.Add(new HumanBone { boneName = rig.bones[i].name, humanName = unityName, limit = new HumanLimit { useDefaultValues = true } });
            }
            var skeleton = go.GetComponentsInChildren<Transform>(true).Select(t => new SkeletonBone
            {
                name = t.name,
                position = t.localPosition,
                rotation = t.localRotation,
                scale = t.localScale,
            }).ToArray();
            var description = new HumanDescription
            {
                human = human.ToArray(),
                skeleton = skeleton,
                upperArmTwist = 0.5f,
                lowerArmTwist = 0.5f,
                upperLegTwist = 0.5f,
                lowerLegTwist = 0.5f,
                armStretch = 0.05f,
                legStretch = 0.05f,
                feetSpacing = 0f,
                hasTranslationDoF = false,
            };
            var avatar = AvatarBuilder.BuildHumanAvatar(go, description);
            if (avatar == null || !avatar.isValid || !avatar.isHuman)
                return "Unity couldn't make a Humanoid avatar from this skeleton. Check that the arms and legs dots are on the right sides, then make the skeleton again.";
            avatar.name = go.name + " avatar";
            EnsureFolder(Folder);
            string path = AssetDatabase.GenerateUniqueAssetPath($"{Folder}/{Safe(go.name)} avatar.asset");
            AssetDatabase.CreateAsset(avatar, path);
            var animator = go.GetComponent<Animator>();
            if (animator == null) animator = Undo.AddComponent<Animator>(go);
            Undo.RecordObject(animator, "Make Humanoid");
            animator.avatar = avatar;
            return $"Made a Humanoid avatar ({path}) and put it on the character's Animator. Unity's Humanoid clips, like Mixamo's, now play on it.";
        }

        // ---------- helpers ----------

        public static string Safe(string name)
        {
            foreach (char c in Path.GetInvalidFileNameChars()) name = name.Replace(c, '_');
            return string.IsNullOrWhiteSpace(name) ? "Character" : name;
        }

        public static void EnsureFolder(string folder)
        {
            if (AssetDatabase.IsValidFolder(folder)) return;
            string parent = Path.GetDirectoryName(folder).Replace('\\', '/');
            EnsureFolder(parent);
            AssetDatabase.CreateFolder(parent, Path.GetFileName(folder));
        }
    }
}
