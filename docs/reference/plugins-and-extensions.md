# Plugins & Extensions Overview

J2V delivers broadcast-quality programmatic video with native throughput by cleanly decoupling **declarative authoring logic** from the **rasterization loop**. The extension architecture provides four complementary extension mechanisms tailored to different production requirements:

```mermaid
flowchart TD
    subgraph Phase1["Phase 1: Project Load Time (j2v-template::expander)"]
        direction TB
        RawJSON["Raw Project JSON"] --> Registry["Template Discovery & Schema Validation"]
        Registry --> ASTExpand["Macro Expansion ({{ expr }} & fragments)"]
        ASTExpand --> SlotRoute["Slot Routing (slot)"]
        SlotRoute --> Namespace["ID & Timeline Ref Namespacing (__tpl_)"]
        Namespace --> Hoist["Hoist ={{ expr }} to frameExprs"]
    end

    subgraph DAG["Timeline DAG Resolution (j2v-timeline)"]
        Hoist --> ResolveDAG["Topological Sort & Narration Sync"]
    end

    subgraph Phase2["Phase 2: Post-Timeline Pre-Baking (j2v-template::frame_baker)"]
        direction TB
        ResolveDAG --> ActiveWindow["Determine Active Window [start, end)"]
        ActiveWindow --> SeqEval["Sequential Evaluation of onFrame & ={{ expr }}"]
        SeqEval --> AudioOptIn["Opt-In Audio FFT & RMS Analysis"]
        AudioOptIn --> BakeTable["Generate BakedNodeFrames (Vec<FrameOverride>)"]
    end

    subgraph Phase3["Phase 3: Parallel Skia Render Loop (j2v-render)"]
        direction TB
        BakeTable --> Worker1["Worker Thread 1: O(1) Lookup"]
        BakeTable --> Worker2["Worker Thread 2: O(1) Lookup"]
        BakeTable --> WorkerN["Worker Thread N: O(1) Lookup"]
        Worker1 --> ExtPlugins["Dynamic C ABI Plugins (RaTeX Math / Kiss3d 3D)"]
        Worker2 --> ExtPlugins
        WorkerN --> ExtPlugins
    end
```

---

## 1. Extension Mechanisms Matrix

| Mechanism | Primary Purpose | Execution Timing | Recompilation Required | Performance Characteristics | Reference Documentation |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Component Templates** | Modular UI components (`<ui-card>`, `<leaderboard>`) | Phase 1 (Project Load) | **No** (JSON + Rhai) | Expands once to native AST primitives | [**Templates Reference**](templates.md) |
| **Rhai Scripting** | Sandboxed data formatting, math, colors, string manipulation | Phase 1 & Phase 2 | **No** (Embedded VM) | Resource-limited sandboxed execution | [**Rhai Scripting Reference**](rhai-scripting.md) |
| **Frame Dynamics** | Kinetic math expressions, physics accumulators, audio reactivity | Phase 2 (Pre-Baking) | **No** (Declarative expressions) | Pre-baked into $O(1)$ frame lookup table | [**Frame Dynamics Reference**](frame-dynamics.md) |
| **Dynamic C ABI Plugins** | LaTeX math layout (RaTeX) and 3D scenes (Kiss3d/WGPU) | Phase 3 (Render Loop) | **Yes** (Shared `cdylib`) | Native Rust/C++ throughput, GPU acceleration | [**Dynamic Plugins Reference**](dynamic-plugins.md) |

---

## 2. Documentation Navigation Hub

Explore the dedicated technical reference for each extension system:

### 1. [Reusable Component Templates (`docs/reference/templates.md`)](templates.md)
Learn how to define, register, and instantiate custom semantic tags:
- **Discovery Order**: Auto-discovery in `<project>/templates/` vs explicit `project.templates` registration.
- **Component Schema**: Property validation schemas (`PropSpec`), default values, and required types.
- **Slot Distribution**: Named and default `'slot'` routing with fallback content.
- **Instance Namespacing**: Automatic ID prefixing preventing collision across multiple instances.
- **Data-Driven Loops**: Programmatic node generation and fragments via `fragment(name, vars)`.

### 2. [Embedded Rhai Scripting (`docs/reference/rhai-scripting.md`)](rhai-scripting.md)
Author deterministic, sandboxed scripting logic without security risks:
- **Execution Limits**: Strict opcode caps (50k load / 10k frame), recursion depth (32), and memory limits.
- **Authoring Rules**: Double quotes vs single quotes, backtick interpolation, and boolean handling.
- **Standard Library**: Built-in formatters (`format_currency`, `format_compact`), math (`lerp`, `clamp`, `spring`, `noise2d`), easings, and Oklab color manipulation.

### 3. [Frame Dynamics & Pre-Baking (`docs/reference/frame-dynamics.md`)](frame-dynamics.md)
Drive visual properties with continuous math, physics, or audio analysis:
- **Reactive Expressions**: Syntax for inline `={{ ... }}` expressions on styles and attributes.
- **Procedural Hooks**: Multi-property mutations and stateful physics integration using `onFrame`.
- **Evaluation Scope**: Complete scope variables (`t`, `dt`, `progress`, `duration`, `frame`, `global_time`, `state`, `audio`).
- **Audio Reactivity**: Sliding-window RMS amplitude, peak detection, and 8-band FFT spectrum.
- **Pre-Baked Storage**: The `BakedNodeFrames` data structure and table-internal restrictions.

### 4. [Dynamic C ABI Plugins (`docs/reference/dynamic-plugins.md`)](dynamic-plugins.md)
Extend J2V with heavy native graphics and math compilation:
- **Platform Artifacts**: Shared library filenames (`j2v_math.dll` / `libj2v_math.so` and `j2v_3d.dll` / `libj2v_3d.so`).
- **Discovery Order**: Search precedence across environment overrides, executable paths, and working directories.
- **C ABI Signatures**: Strict `extern "C"` functions for RaTeX DisplayList generation, embedded font access, and Kiss3d 3D scene lifecycle.
- **Premultiplied Alpha**: Color compositing invariants preventing dark fringe artifacts.
- **Fallback Preview Cards**: Graceful degradation to stylized preview cards without aborting video rendering.

---

## 3. Core Architectural Invariants

When extending J2V or authoring templates, the engine preserves four fundamental performance guarantees:

1. **Zero Scripting Inside Render Workers**: Skia worker threads never initialize or run the Rhai virtual machine. All scripting dynamics are resolved at load time or pre-baked into flat arrays before frame rendering starts.
2. **$O(1)$ Frame Override Lookups**: During rendering, workers perform an instant constant-time index lookup to apply pre-baked property patches.
3. **Sequential State Continuity**: For physics simulations (e.g. spring accumulators), the pre-baking pass evaluates frames in strict timeline order, ensuring deterministic output regardless of how parallel render workers partition frames.
4. **Deterministic Graceful Degradation**: Missing dynamic extensions or unresolvable assets never cause render crashes or aborted video generation. Fallback preview cards preserve visual pacing and timeline synchronization.
