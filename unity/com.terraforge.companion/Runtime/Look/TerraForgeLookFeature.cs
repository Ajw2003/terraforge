using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
#if UNITY_6000_0_OR_NEWER
using UnityEngine.Rendering.RenderGraphModule;
#endif

namespace TerraForge.Look
{
    /// <summary>
    /// Draws TerraForge's look pass (ink outlines, pen hatching, paper wash and grain, sky as paper)
    /// over the camera's picture, before Unity's own post-processing. Add it once to your URP Renderer
    /// (the Universal Renderer Data asset: Add Renderer Feature, TerraForge Look). It does nothing
    /// until a TerraForgeLook in the scene switches lines, hatching or paper on.
    /// Works with URP 14 (Unity 2022.3) and with URP 17 and later (Unity 6, render graph).
    /// </summary>
    public class TerraForgeLookFeature : ScriptableRendererFeature
    {
        [Tooltip("Also draw the look in the Scene view, not only in Game and camera views.")]
        public bool inSceneView = true;

        [SerializeField, HideInInspector] Shader shader;

        Material material;
        LookPass pass;

        public override void Create()
        {
            if (shader == null) shader = Shader.Find("Hidden/TerraForge/Look");
            pass = new LookPass { renderPassEvent = RenderPassEvent.BeforeRenderingPostProcessing };
        }

        public override void AddRenderPasses(ScriptableRenderer renderer, ref RenderingData renderingData)
        {
            if (!TerraForgeLook.NeedsPass || shader == null) return;
            var cam = renderingData.cameraData;
            if (cam.cameraType == CameraType.Preview || cam.cameraType == CameraType.Reflection) return;
            if (cam.cameraType == CameraType.SceneView && !inSceneView) return;
            if (material == null) material = CoreUtils.CreateEngineMaterial(shader);
            pass.material = material;
            // Outlines are found from depth, so ask URP for the camera's depth texture.
            pass.ConfigureInput(ScriptableRenderPassInput.Depth);
            renderer.EnqueuePass(pass);
        }

#if !UNITY_6000_0_OR_NEWER
        public override void SetupRenderPasses(ScriptableRenderer renderer, in RenderingData renderingData)
        {
            pass.source = renderer.cameraColorTargetHandle;
        }
#endif

        protected override void Dispose(bool disposing)
        {
            pass?.Dispose();
            CoreUtils.Destroy(material);
            material = null;
        }

        class LookPass : ScriptableRenderPass
        {
            public Material material;

#if UNITY_6000_0_OR_NEWER
            class PassData
            {
                public TextureHandle source;
                public Material material;
            }

            public override void RecordRenderGraph(RenderGraph renderGraph, ContextContainer frameData)
            {
                var resources = frameData.Get<UniversalResourceData>();
                if (resources.isActiveTargetBackBuffer) return;
                TextureHandle source = resources.activeColorTexture;
                var desc = renderGraph.GetTextureDesc(source);
                desc.name = "TerraForge look";
                desc.clearBuffer = false;
                TextureHandle target = renderGraph.CreateTexture(desc);

                using (var builder = renderGraph.AddRasterRenderPass<PassData>("TerraForge look", out var data))
                {
                    data.source = source;
                    data.material = material;
                    builder.UseTexture(source);
                    if (resources.cameraDepthTexture.IsValid()) builder.UseTexture(resources.cameraDepthTexture);
                    builder.UseAllGlobalTextures(true);
                    builder.SetRenderAttachment(target, 0);
                    builder.SetRenderFunc((PassData d, RasterGraphContext ctx) =>
                        Blitter.BlitTexture(ctx.cmd, d.source, new Vector4(1f, 1f, 0f, 0f), d.material, 0));
                }
                resources.cameraColor = target;
            }

            public void Dispose() { }
#else
            public RTHandle source;
            RTHandle copy;

            public override void OnCameraSetup(CommandBuffer cmd, ref RenderingData renderingData)
            {
                var desc = renderingData.cameraData.cameraTargetDescriptor;
                desc.depthBufferBits = 0;
                desc.msaaSamples = 1;
                RenderingUtils.ReAllocateIfNeeded(ref copy, desc, name: "_TerraForgeLookCopy");
                ConfigureTarget(source);
            }

            public override void Execute(ScriptableRenderContext context, ref RenderingData renderingData)
            {
                if (material == null || source == null) return;
                var cmd = CommandBufferPool.Get("TerraForge look");
                Blitter.BlitCameraTexture(cmd, source, copy);
                Blitter.BlitCameraTexture(cmd, copy, source, material, 0);
                context.ExecuteCommandBuffer(cmd);
                CommandBufferPool.Release(cmd);
            }

            public void Dispose()
            {
                copy?.Release();
                copy = null;
            }
#endif
        }
    }
}
