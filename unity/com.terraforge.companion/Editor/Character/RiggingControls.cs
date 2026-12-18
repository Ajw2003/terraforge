using System;
using System.Collections.Generic;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Adds Unity Animation Rigging hand and foot targets to a character. The package is optional, so
    /// its types are found by name and filled in through their saved settings.
    /// </summary>
    public static class RiggingControls
    {
        static Type Find(string name) => Type.GetType($"UnityEngine.Animations.Rigging.{name}, Unity.Animation.Rigging");

        public static string Add(TerraForgeRig rig)
        {
            Type builderType = Find("RigBuilder"), rigType = Find("Rig"), ikType = Find("TwoBoneIKConstraint");
            if (builderType == null || rigType == null || ikType == null) return "Animation Rigging isn't in this project yet.";
            var limbs = Poses.Reachers(rig);
            if (limbs.Count == 0) return "This character has no hands or feet with two bones above them to control.";

            Undo.IncrementCurrentGroup();
            int group = Undo.GetCurrentGroup();
            var animator = rig.GetComponentInChildren<Animator>();
            if (animator == null) animator = Undo.AddComponent<Animator>(rig.gameObject);
            var host = animator.gameObject;
            var builder = host.GetComponent(builderType);
            if (builder == null) builder = Undo.AddComponent(host, builderType);

            var controls = new GameObject("Controls");
            Undo.RegisterCreatedObjectUndo(controls, "Add hand and foot controls");
            controls.transform.SetParent(host.transform, false);
            var rigComponent = Undo.AddComponent(controls, rigType);

            var missing = new List<string>();
            foreach (var (label, end) in limbs)
            {
                Transform mid = end.parent, root = mid.parent;
                var target = new GameObject(label + " target").transform;
                Undo.RegisterCreatedObjectUndo(target.gameObject, "Add hand and foot controls");
                target.SetParent(controls.transform, false);
                target.SetPositionAndRotation(end.position, end.rotation);

                var line = end.position - root.position;
                var off = mid.position - root.position;
                var bend = line.sqrMagnitude > 1e-10f ? off - line.normalized * Vector3.Dot(off, line.normalized) : off;
                if (bend.sqrMagnitude < 1e-8f) bend = (label.Contains("hand") ? -1f : 1f) * rig.transform.forward;
                var hint = new GameObject(label + " bend").transform;
                Undo.RegisterCreatedObjectUndo(hint.gameObject, "Add hand and foot controls");
                hint.SetParent(controls.transform, false);
                hint.position = mid.position + bend.normalized * Mathf.Max(line.magnitude * 0.5f, 0.05f);

                var holder = new GameObject(label + " reach");
                Undo.RegisterCreatedObjectUndo(holder, "Add hand and foot controls");
                holder.transform.SetParent(controls.transform, false);
                var ik = Undo.AddComponent(holder, ikType);
                var so = new SerializedObject(ik);
                void Set(string prop, UnityEngine.Object value)
                {
                    var p = so.FindProperty("m_Data." + prop);
                    if (p == null) { missing.Add(prop); return; }
                    p.objectReferenceValue = value;
                }
                void SetFloat(string prop, float value)
                {
                    var p = so.FindProperty("m_Data." + prop);
                    if (p != null) p.floatValue = value;
                }
                Set("m_Root", root);
                Set("m_Mid", mid);
                Set("m_Tip", end);
                Set("m_Target", target);
                Set("m_Hint", hint);
                SetFloat("m_TargetPositionWeight", 1f);
                SetFloat("m_TargetRotationWeight", 1f);
                SetFloat("m_HintWeight", 1f);
                so.ApplyModifiedProperties();
            }

            var builderSo = new SerializedObject(builder);
            var layers = builderSo.FindProperty("m_RigLayers");
            if (layers != null && layers.isArray)
            {
                int k = layers.arraySize;
                layers.InsertArrayElementAtIndex(k);
                var layer = layers.GetArrayElementAtIndex(k);
                var rigProp = layer.FindPropertyRelative("m_Rig");
                var active = layer.FindPropertyRelative("m_Active");
                if (rigProp != null) rigProp.objectReferenceValue = rigComponent;
                if (active != null) active.boolValue = true;
                builderSo.ApplyModifiedProperties();
            }
            else missing.Add("m_RigLayers");

            Undo.CollapseUndoOperations(group);
            Undo.SetCurrentGroupName("Add hand and foot controls");
            Selection.activeGameObject = controls;
            if (missing.Count > 0)
                return "Added the controls, but this Animation Rigging version stores some settings differently (" + string.Join(", ", missing.Distinct()) + "). Check each reach in the Inspector.";
            return $"Added {limbs.Count} controls under {host.name}/Controls. In Play mode or Timeline, move a target and the limb reaches for it; move a bend object to aim the elbow or knee.";
        }
    }
}
