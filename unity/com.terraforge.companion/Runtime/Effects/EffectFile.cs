using System;
using System.IO;
using UnityEngine;

namespace TerraForge
{
    // The particle effect export (format "terraforge.unity_effect", version 1), written by
    // File > Export effect for Unity in TerraForge. Field names match <name>.effect.json exactly
    // (crates/tf_fx/src/unity.rs), so JsonUtility reads it directly. Unlike the scene bundle,
    // everything here is already in Unity axes: Unity = (-x, y, z), angles in radians.

    [Serializable]
    public class EffectFile
    {
        public string format = Format;
        public int version = SupportedVersion;
        public string name = "";
        /// <summary>The effect root's local rotation (x, y, z, w).</summary>
        public float[] rotation = { 0f, 0f, 0f, 1f };
        public EffectSystem[] systems = new EffectSystem[0];
        /// <summary>Picture files next to the .effect.json, by name.</summary>
        public string[] textures = new string[0];
        /// <summary>Shape (.obj) files next to the .effect.json, by name.</summary>
        public string[] meshes = new string[0];
        /// <summary>What does not carry over exactly, in plain words.</summary>
        public string[] notes = new string[0];

        public const string Format = "terraforge.unity_effect";
        public const int SupportedVersion = 1;
        public const string Extension = ".effect.json";

        public Quaternion Rotation =>
            rotation != null && rotation.Length == 4
                ? new Quaternion(rotation[0], rotation[1], rotation[2], rotation[3])
                : Quaternion.identity;

        /// <summary>Read and check an exported effect. Throws with a plain message when it cannot.</summary>
        public static EffectFile Read(string path)
        {
            if (!File.Exists(path))
                throw new FileNotFoundException($"There is no effect file at {path}.");
            var effect = JsonUtility.FromJson<EffectFile>(File.ReadAllText(path));
            if (effect == null || effect.format != Format)
                throw new InvalidDataException($"{Path.GetFileName(path)} is not a TerraForge effect export.");
            if (effect.version > SupportedVersion)
                throw new InvalidDataException(
                    $"{Path.GetFileName(path)} was written by a newer TerraForge (version {effect.version}). Update the companion package.");
            return effect;
        }
    }

    [Serializable]
    public class EffectSystem
    {
        public string name = "";
        public bool enabled = true;
        /// <summary>"Always", "TouchWater" or "FromOtherEmitter".</summary>
        public string startOn = "Always";
        /// <summary>Index of the system this one sits under (for sub-emitters), or -1.</summary>
        public int parent = -1;

        public float duration = 1f;
        public bool looping = true;
        public float[] startLifetime = { 1f, 1f };
        public float[] startSpeed = { 1f, 1f };
        public float[] startSize = { 0.1f, 0.1f };
        /// <summary>Radians.</summary>
        public float[] startRotation = { 0f, 0f };
        public bool rotation3d;
        public float[] startColorA = { 1f, 1f, 1f, 1f };
        public float[] startColorB = { 1f, 1f, 1f, 1f };
        public float gravityModifier;
        public bool worldSpace = true;
        public int maxParticles = 1000;

        public float rateOverTime;
        public float rateOverDistance;
        public EffectBurst[] bursts = new EffectBurst[0];

        /// <summary>"Sphere", "Hemisphere", "Cone", "Box", "Circle" or "SingleSidedEdge".</summary>
        public string shapeType = "Sphere";
        public float radius = 0.001f;
        public float radiusThickness = 1f;
        /// <summary>Degrees.</summary>
        public float angle;
        public float[] boxSize = { 1f, 1f, 1f };
        /// <summary>Degrees, Unity Euler angles.</summary>
        public float[] shapeRotation = { 0f, 0f, 0f };

        public float drag;
        /// <summary>Wind Zone multiplier (External Forces module).</summary>
        public float windMultiplier;
        public float noiseStrength;
        public float noiseFrequency = 1f;
        /// <summary>Radians per second around the system's Y axis.</summary>
        public float orbitalY;
        public bool hasForceField;
        public float[] forceFieldPosition = { 0f, 0f, 0f };
        public float forceFieldGravity;
        public float forceFieldRange = 1000f;

        public EffectColorKey[] colorKeys = new EffectColorKey[0];
        public EffectCurveKey[] sizeKeys = new EffectCurveKey[0];
        /// <summary>Radians per second.</summary>
        public EffectCurveKey[] spinMinKeys = new EffectCurveKey[0];
        public EffectCurveKey[] spinMaxKeys = new EffectCurveKey[0];

        public bool sheetEnabled;
        public int tilesX = 1;
        public int tilesY = 1;
        public float sheetCycles;
        public bool randomStartFrame;

        /// <summary>"Billboard", "HorizontalBillboard", "Stretch" or "Mesh".</summary>
        public string renderMode = "Billboard";
        public float lengthScale = 1f;
        public float velocityScale;
        public string texture = "";
        public string mesh = "";
        /// <summary>"Alpha" or "Additive".</summary>
        public string blend = "Alpha";
        /// <summary>A material from TerraForge's Materials mode, by name. Empty = the plain particle look.</summary>
        public string material = "";

        public bool trailsEnabled;
        /// <summary>Trail lifetime as a share of the particle's lifetime.</summary>
        public float trailRatio;
        public float trailMinVertexDistance = 0.1f;
        public float trailWidth = 0.1f;
        public EffectColorKey[] trailKeys = new EffectColorKey[0];

        public bool collisionEnabled;
        public float collisionBounce;
        /// <summary>1 = particles end when they hit.</summary>
        public float collisionLifetimeLoss;
        /// <summary>Ripples asked of the water: 0 = none.</summary>
        public float rippleStrength;
        public float rippleRadius;

        public EffectSub[] subEmitters = new EffectSub[0];
        /// <summary>Share of a parent particle's speed kept (Inherit Velocity module).</summary>
        public float inheritVelocity;
    }

    [Serializable]
    public class EffectBurst
    {
        public float time;
        public int minCount = 1;
        public int maxCount = 1;
        /// <summary>0 = forever.</summary>
        public int cycleCount = 1;
        public float repeatInterval = 0.01f;
    }

    [Serializable]
    public class EffectCurveKey
    {
        public float time;
        public float value;
        public float inTangent;
        public float outTangent;
    }

    /// <summary>One gradient key: a colour key and an alpha key at the same time.</summary>
    [Serializable]
    public class EffectColorKey
    {
        public float time;
        public float[] color = { 1f, 1f, 1f, 1f };
    }

    [Serializable]
    public class EffectSub
    {
        /// <summary>"Birth", "Death" or "Collision".</summary>
        public string type = "Birth";
        /// <summary>Index into <see cref="EffectFile.systems"/>.</summary>
        public int system;
        public float probability = 1f;
    }
}
