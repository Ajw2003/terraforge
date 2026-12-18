using System;
using Object = UnityEngine.Object;

namespace TerraForge
{
    /// <summary>
    /// Finds the active objects of a type in the open scenes, in no particular order. Unity 6.6
    /// replaced the FindObjectsByType calls that take a sort order with ones that don't; this
    /// uses whichever the editor has, so the package builds without warnings on both.
    /// </summary>
    public static class TerraForgeFind
    {
        public static T[] All<T>() where T : Object
        {
#if UNITY_6000_6_OR_NEWER
            return Object.FindObjectsByType<T>();
#else
            return Object.FindObjectsByType<T>(UnityEngine.FindObjectsSortMode.None);
#endif
        }

        public static Object[] All(Type type)
        {
#if UNITY_6000_6_OR_NEWER
            return Object.FindObjectsByType(type, UnityEngine.FindObjectsInactive.Exclude);
#else
            return Object.FindObjectsByType(type, UnityEngine.FindObjectsInactive.Exclude,
                UnityEngine.FindObjectsSortMode.None);
#endif
        }
    }
}
