using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>Messages that would otherwise be pop-ups. They wait in the window's Notices list.</summary>
    public static class TerraForgeNotices
    {
        public static readonly List<string> Items = new List<string>();
        public static void Add(string text)
        {
            if (!Items.Contains(text)) Items.Add(text);
        }
    }

    /// <summary>
    /// Window > TerraForge (also TerraForge > Open TerraForge window). One window with a fixed
    /// layout: a list of pages down the left side (they never move), and on the right the page's
    /// title, a one-line guide, its step-by-step tutorial (folded away once you know it), the
    /// page's buttons and settings, and a status line at the bottom that keeps the last thing
    /// that happened. The tutorials come from Documentation~/Tutorials.md in this package, so the
    /// window and the written guide always say the same thing.
    /// </summary>
    public partial class TerraForgeWindow : EditorWindow
    {
        // The page list, the frame around the pages and the help tools are in TerraForgeWindowShell.cs;
        // the pages rebuilt in UI Toolkit are in TerraForgeWindowNative.cs.

        static string AssetLabel(TerraForgeScene scene, string id)
        {
            AssetInfo a = scene.FindAsset(id);
            return a != null && !string.IsNullOrEmpty(a.name) ? a.name : id;
        }

        // ---------- Plants ----------

        static string PlantLabel(string id)
        {
            if (string.IsNullOrEmpty(id)) return "(no name)";
            string t = id.Replace('_', ' ');
            return char.ToUpperInvariant(t[0]) + t.Substring(1);
        }
    }
}
