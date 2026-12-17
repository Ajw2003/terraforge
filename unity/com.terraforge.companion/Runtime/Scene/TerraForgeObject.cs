using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// Marks a GameObject as a TerraForge object. Move, turn and resize it with Unity's own tools;
    /// "Save back to TerraForge" writes its place, turn and size. Delete it and it is removed in TerraForge too.
    /// </summary>
    [DisallowMultipleComponent]
    [AddComponentMenu("TerraForge/TerraForge Object")]
    public class TerraForgeObject : MonoBehaviour
    {
        [Tooltip("TerraForge's number for this object. It never changes. 0 means new: a number is given on save.")]
        public long id;

        [Tooltip("Which object from the drawer this is.")]
        public string asset = "";

        [Tooltip("How much the object leans with the slope of the ground: 0 = straight up, 1 = fully with the ground.")]
        [Range(0f, 1f)] public float slopeFollow;

        /// <summary>The object's data as TerraForge stores it.</summary>
        public ObjectInfo ToInfo(TerraForgeScene scene)
        {
            Vector3 tf = TerraForgeSpace.FromUnity(transform.position);
            float ground = scene != null ? scene.GroundHeight(tf.x, tf.z) : 0f;
            // Yaw only: the slope lean is worked out again from the ground in both programs.
            Vector3 fwd = transform.rotation * Vector3.forward;
            Vector3 flat = new Vector3(fwd.x, 0f, fwd.z);
            float unityYaw = flat.sqrMagnitude > 1e-8f ? Mathf.Atan2(flat.x, flat.z) * Mathf.Rad2Deg : 0f;
            return new ObjectInfo
            {
                id = id,
                asset = asset,
                x = tf.x,
                z = tf.z,
                ground_offset = tf.y - ground,
                yaw = Mathf.Repeat(TerraForgeSpace.YawFromUnity(unityYaw), 360f),
                scale = transform.lossyScale.y,
                slope_follow = slopeFollow,
            };
        }

        /// <summary>Places this GameObject from TerraForge data.</summary>
        public void Apply(ObjectInfo info, TerraForgeScene scene)
        {
            id = info.id;
            asset = info.asset;
            slopeFollow = Mathf.Clamp01(info.slope_follow);
            float ground = scene != null ? scene.GroundHeight(info.x, info.z) : 0f;
            transform.position = TerraForgeSpace.ToUnity(new Vector3(info.x, ground + info.ground_offset, info.z));
            Quaternion yaw = Quaternion.Euler(0f, TerraForgeSpace.YawToUnity(info.yaw), 0f);
            if (scene != null && slopeFollow > 0f)
            {
                Vector3 n = TerraForgeSpace.ToUnity(scene.GroundNormal(info.x, info.z));
                Vector3 up = Vector3.Slerp(Vector3.up, n, slopeFollow);
                yaw = Quaternion.FromToRotation(Vector3.up, up) * yaw;
            }
            transform.rotation = yaw;
            float s = info.scale > 0f ? info.scale : 1f;
            transform.localScale = new Vector3(s, s, s);
        }
    }
}
