using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// A hidden object whose step number goes into Unity's undo list, so Ctrl+Z and Ctrl+Y take
    /// back and put back model paint strokes and layer changes. The pictures themselves stay in
    /// <see cref="ModelPainting"/>, which swaps them when Unity moves this step.
    /// </summary>
    public class PaintUndoState : ScriptableObject
    {
        public int step;
    }
}
