using System;
using System.Collections.Generic;
using UnityEngine;

namespace TerraForge
{
    /// <summary>What kind of body a character has. Picks the skeleton plan and the ready-made poses.</summary>
    public enum RigBody { TwoLegs, FourLegs, Chain, OnePiece }

    /// <summary>Which side of the body a bone is on. Left is the character's own left.</summary>
    public enum RigSide { Middle, Left, Right }

    /// <summary>One bone of the skeleton plan, before the skeleton is made.</summary>
    [Serializable]
    public class RigPlanBone
    {
        public string name;
        public string label;
        public int parent = -1;
        public RigSide side;
        /// <summary>The bone whose start is this bone's end, or -1 when the bone has its own end dot.</summary>
        public int tipChild = -1;
        /// <summary>Unity's Humanoid name for this bone, or empty.</summary>
        public string humanName = "";
        /// <summary>Start of the bone, in the object's own space.</summary>
        public Vector3 head;
        /// <summary>End of the bone (only used when tipChild is -1), in the object's own space.</summary>
        public Vector3 tip;
    }

    /// <summary>
    /// A TerraForge character: the skeleton plan (dots for each joint) while it is being placed, then
    /// the bones it is posed with and their rest pose. Added by the Characters page of the TerraForge
    /// window. It does nothing in a built game.
    /// </summary>
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Character")]
    public class TerraForgeRig : MonoBehaviour
    {
        public RigBody body = RigBody.TwoLegs;
        [Range(2, 32)] public int chainBones = 8;
        [Range(0f, 1f)] public float softness = 0.5f;
        public bool mirror = true;

        [Header("Skeleton plan")]
        public List<RigPlanBone> plan = new List<RigPlanBone>();
        public float centerX;

        [Header("Skeleton")]
        public bool built;
        public Mesh sourceMesh;
        /// <summary>Bones used for posing, with the name poses look them up by (Unity Humanoid names where known).</summary>
        public List<Transform> bones = new List<Transform>();
        public List<string> boneNames = new List<string>();
        public List<Vector3> restPosition = new List<Vector3>();
        public List<Quaternion> restRotation = new List<Quaternion>();

        /// <summary>End of plan bone i, wherever it comes from.</summary>
        public Vector3 TipOf(int i) => plan[i].tipChild >= 0 ? plan[plan[i].tipChild].head : plan[i].tip;

        /// <summary>The bone answering to a pose name, or null.</summary>
        public Transform Find(string poseName)
        {
            for (int i = 0; i < bones.Count && i < boneNames.Count; i++)
                if (boneNames[i] == poseName && bones[i] != null) return bones[i];
            return null;
        }

        /// <summary>Keep the current pose of every bone as the rest pose.</summary>
        public void StoreRest()
        {
            restPosition.Clear();
            restRotation.Clear();
            foreach (var b in bones)
            {
                restPosition.Add(b != null ? b.localPosition : Vector3.zero);
                restRotation.Add(b != null ? b.localRotation : Quaternion.identity);
            }
        }
    }
}
