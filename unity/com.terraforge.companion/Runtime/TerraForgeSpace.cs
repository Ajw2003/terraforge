using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// Converts between TerraForge space and Unity space.
    ///
    /// TerraForge is right-handed with Y up (the same as glTF). Unity is left-handed with Y up.
    /// The mapping is Unity = (-x, y, z): the same flip Unity's glTF importers use, so terrain,
    /// objects and glTF meshes all line up. Shared notes: export-notes.md, section 0.1a.
    /// </summary>
    public static class TerraForgeSpace
    {
        /// <summary>A position or direction from TerraForge space to Unity space.</summary>
        public static Vector3 ToUnity(Vector3 tf) => new Vector3(-tf.x, tf.y, tf.z);

        /// <summary>A position or direction from Unity space to TerraForge space.</summary>
        public static Vector3 FromUnity(Vector3 u) => new Vector3(-u.x, u.y, u.z);

        /// <summary>An (x, z) pair from TerraForge space to Unity space.</summary>
        public static Vector2 ToUnityXZ(Vector2 tf) => new Vector2(-tf.x, tf.y);

        /// <summary>An (x, z) pair from Unity space to TerraForge space.</summary>
        public static Vector2 FromUnityXZ(Vector2 u) => new Vector2(-u.x, u.y);

        /// <summary>A compass angle in degrees (0 = +Z, 90 = +X in TerraForge) to a Unity heading.</summary>
        public static float HeadingToUnity(float degrees) => Mathf.Repeat(-degrees, 360f);

        /// <summary>A Unity heading back to a TerraForge compass angle in degrees.</summary>
        public static float HeadingFromUnity(float degrees) => Mathf.Repeat(-degrees, 360f);

        /// <summary>A turn about Y in degrees from TerraForge to Unity (the flip reverses the direction).</summary>
        public static float YawToUnity(float degrees) => -degrees;

        /// <summary>A Unity turn about Y in degrees back to TerraForge.</summary>
        public static float YawFromUnity(float degrees) => -degrees;
    }
}
