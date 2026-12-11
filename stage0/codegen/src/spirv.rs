use std::collections::BTreeSet;
use std::fmt::Write as _;

use mulk_ast::Module;

use crate::ir::{collect_tensor_kernel_plans, verify_backend_ir, IrTensorOpKind, IrTensorShape};

/// Emits open SPIR-V 1.5 compute shader assembly (Vulkan 1.2+ / GLSL450) lowered from verified
/// `MulkIR v0.2` tensor kernel plans with `Workgroup` 16x16 shared-memory tiling, exact static
/// `K` constants, and multi-entrypoint support.
///
/// The module must pass `spirv-val --target-env spv1.5` and `vulkan1.2`/`vulkan1.3` (P1-35): from
/// SPIR-V 1.4 every global a shader touches is listed on its `OpEntryPoint`, and storage buffers use
/// the Vulkan explicit layout (`Block` struct, member `Offset`, runtime-array `ArrayStride`). Vulkan
/// 1.0/1.1 (SPIR-V ≤ 1.3) cannot load a 1.5 module.
pub fn emit_spirv(main_module: &Module, imported_modules: &[Module]) -> String {
    let ir = verify_backend_ir(main_module, imported_modules, None);
    let plans = collect_tensor_kernel_plans(&ir);
    let default_shape = IrTensorShape {
        m: 4,
        n: 4,
        k: 4,
        elem: "f32".to_string(),
    };
    let entries: Vec<(String, IrTensorOpKind, IrTensorShape)> = if plans.is_empty() {
        vec![(
            "mulk_policy_kernel".to_string(),
            IrTensorOpKind::Add,
            default_shape,
        )]
    } else {
        plans
            .into_iter()
            .map(|(f, op, sh)| (f.name.clone(), op, sh))
            .collect()
    };

    let any_matmul = entries
        .iter()
        .any(|(_, op, _)| matches!(op, IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd));
    let any_bias = entries
        .iter()
        .any(|(_, op, _)| *op == IrTensorOpKind::MatmulAdd);

    // Static GEMM extents (`M`, `N`, `K`) become `OpConstant`s shared across entry points.
    let mut k_consts = BTreeSet::new();
    for (_, op, sh) in &entries {
        if matches!(op, IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd) {
            k_consts.insert(sh.m.max(1));
            k_consts.insert(sh.n.max(1));
            k_consts.insert(sh.k.max(1));
        } else {
            k_consts.insert((sh.m.max(1)) * (sh.n.max(1)));
        }
    }

    let mut out = String::new();
    out.push_str("; SPIR-V\n");
    out.push_str("; Version: 1.5\n");
    out.push_str("; Generator: mulkc stage0 (MLIR linalg -> Workgroup Tiled SPIR-V via MulkIR)\n");
    out.push_str("; Bound: 128\n");
    out.push_str("; Schema: 0\n");
    out.push_str("              OpCapability Shader\n");
    out.push_str("              OpMemoryModel Logical GLSL450\n");

    for (idx, (name, op, _)) in entries.iter().enumerate() {
        let fn_id = if idx == 0 {
            "%main".to_string()
        } else {
            format!("%fn_{idx}")
        };
        // SPIR-V 1.4+: the interface lists every global variable the entry point references.
        let mut iface = String::from("%gl_GlobalInvocationID %buf_a %buf_b %buf_out");
        if matches!(op, IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd) {
            iface.push_str(" %gl_LocalInvocationID %wg_a %wg_b");
        }
        if *op == IrTensorOpKind::MatmulAdd {
            iface.push_str(" %buf_bias");
        }
        let _ = writeln!(out, "              OpEntryPoint GLCompute {fn_id} \"{name}\" {iface}");
    }
    for (idx, (_, op, _)) in entries.iter().enumerate() {
        let fn_id = if idx == 0 {
            "%main".to_string()
        } else {
            format!("%fn_{idx}")
        };
        if matches!(op, IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd) {
            let _ = writeln!(out, "              OpExecutionMode {fn_id} LocalSize 16 16 1");
        } else {
            let _ = writeln!(out, "              OpExecutionMode {fn_id} LocalSize 64 1 1");
        }
    }
    for (idx, (name, _, _)) in entries.iter().enumerate() {
        let fn_id = if idx == 0 {
            "%main".to_string()
        } else {
            format!("%fn_{idx}")
        };
        let _ = writeln!(out, "              OpName {fn_id} \"{name}\"");
    }

    out.push_str("              OpDecorate %gl_GlobalInvocationID BuiltIn GlobalInvocationId\n");
    out.push_str("              OpDecorate %gl_LocalInvocationID BuiltIn LocalInvocationId\n");
    // Vulkan explicit layout for the storage-buffer block (`struct { float data[]; }`).
    out.push_str("              OpDecorate %r_arr_f32 ArrayStride 4\n");
    out.push_str("              OpMemberDecorate %ssbo 0 Offset 0\n");
    out.push_str("              OpDecorate %ssbo Block\n");
    out.push_str("              OpDecorate %buf_a DescriptorSet 0\n");
    out.push_str("              OpDecorate %buf_a Binding 0\n");
    out.push_str("              OpDecorate %buf_b DescriptorSet 0\n");
    out.push_str("              OpDecorate %buf_b Binding 1\n");
    out.push_str("              OpDecorate %buf_out DescriptorSet 0\n");
    out.push_str("              OpDecorate %buf_out Binding 2\n");
    if any_bias {
        out.push_str("              OpDecorate %buf_bias DescriptorSet 0\n");
        out.push_str("              OpDecorate %buf_bias Binding 3\n");
    }

    out.push_str(
        "%void       = OpTypeVoid\n\
         %fn_t       = OpTypeFunction %void\n\
         %u32        = OpTypeInt 32 0\n\
         %f32        = OpTypeFloat 32\n\
         %bool       = OpTypeBool\n\
         %v3u32      = OpTypeVector %u32 3\n\
         %ptr_in_v3  = OpTypePointer Input %v3u32\n\
         %r_arr_f32  = OpTypeRuntimeArray %f32\n\
         %ssbo       = OpTypeStruct %r_arr_f32\n\
         %ptr_ssbo   = OpTypePointer StorageBuffer %ssbo\n\
         %ptr_f32    = OpTypePointer StorageBuffer %f32\n\
         %ptr_fn_f32 = OpTypePointer Function %f32\n\
         %ptr_fn_u32 = OpTypePointer Function %u32\n\
         %u32_0      = OpConstant %u32 0\n\
         %u32_1      = OpConstant %u32 1\n\
         %u32_2      = OpConstant %u32 2\n\
         %u32_16     = OpConstant %u32 16\n\
         %u32_256    = OpConstant %u32 256\n\
         %u32_264    = OpConstant %u32 264\n\
         %f32_0      = OpConstant %f32 0.0\n",
    );
    for k in &k_consts {
        if !matches!(*k, 0 | 1 | 2 | 16 | 256 | 264) {
            let _ = writeln!(out, "%u32_k_{k:<5} = OpConstant %u32 {k}");
        }
    }
    if any_matmul {
        out.push_str(
            "%wg_arr     = OpTypeArray %f32 %u32_256\n\
             %ptr_wg_arr = OpTypePointer Workgroup %wg_arr\n\
             %ptr_wg_f32 = OpTypePointer Workgroup %f32\n\
             %wg_a       = OpVariable %ptr_wg_arr Workgroup\n\
             %wg_b       = OpVariable %ptr_wg_arr Workgroup\n",
        );
    }
    out.push_str(
        "%gl_GlobalInvocationID = OpVariable %ptr_in_v3 Input\n\
         %gl_LocalInvocationID  = OpVariable %ptr_in_v3 Input\n\
         %buf_a      = OpVariable %ptr_ssbo StorageBuffer\n\
         %buf_b      = OpVariable %ptr_ssbo StorageBuffer\n\
         %buf_out    = OpVariable %ptr_ssbo StorageBuffer\n",
    );
    if any_bias {
        out.push_str("%buf_bias   = OpVariable %ptr_ssbo StorageBuffer\n");
    }

    for (idx, (name, op_kind, shape)) in entries.iter().enumerate() {
        let fn_id = if idx == 0 {
            "%main".to_string()
        } else {
            format!("%fn_{idx}")
        };
        let pfx = format!("k{idx}");
        if matches!(op_kind, IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd) {
            emit_spirv_tiled_matmul(&mut out, &fn_id, &pfx, name, *op_kind, shape);
        } else {
            emit_spirv_elemwise(&mut out, &fn_id, &pfx, name, *op_kind, shape);
        }
    }

    out
}

fn k_const_ref(k: usize) -> String {
    match k {
        0 => "%u32_0".to_string(),
        1 => "%u32_1".to_string(),
        2 => "%u32_2".to_string(),
        16 => "%u32_16".to_string(),
        256 => "%u32_256".to_string(),
        264 => "%u32_264".to_string(),
        _ => format!("%u32_k_{k}"),
    }
}

/// Emits a 16x16 shared-memory tiled GEMM: `out[M x N] = A[M x K] * B[K x N] (+ bias[M x N])`, row-major.
///
/// Same schedule and dispatch convention as the PTX backend: one invocation per output element, with
/// `row = GlobalInvocationId.y` and `col = GlobalInvocationId.x` (dispatch `ceil(N/16) x ceil(M/16) x 1`).
/// Each K-tile is staged through `Workgroup` memory; out-of-range loads read `0.0` and only in-range
/// invocations store, so oversized workgroups never touch memory outside the buffers. Both barriers are
/// in uniform control flow (outside the guarded selections), as Vulkan requires.
fn emit_spirv_tiled_matmul(
    out: &mut String,
    fn_id: &str,
    pfx: &str,
    name: &str,
    op_kind: IrTensorOpKind,
    shape: &IrTensorShape,
) {
    let m_id = k_const_ref(shape.m.max(1));
    let n_id = k_const_ref(shape.n.max(1));
    let k_id = k_const_ref(shape.k.max(1));
    let _ = writeln!(
        out,
        "; Tiled 16x16 Workgroup GEMM `{name}` [{}x{}] * [{}x{}] ({}; f32 storage)",
        shape.m, shape.k, shape.k, shape.n, shape.elem
    );
    let p = pfx;
    let _ = writeln!(
        out,
        "{fn_id}       = OpFunction %void None %fn_t
%{p}_entry = OpLabel
%{p}_acc   = OpVariable %ptr_fn_f32 Function
%{p}_t     = OpVariable %ptr_fn_u32 Function
%{p}_kk    = OpVariable %ptr_fn_u32 Function
%{p}_va    = OpVariable %ptr_fn_f32 Function
%{p}_vb    = OpVariable %ptr_fn_f32 Function
              OpStore %{p}_acc %f32_0
              OpStore %{p}_t %u32_0
%{p}_gid   = OpLoad %v3u32 %gl_GlobalInvocationID
%{p}_lid   = OpLoad %v3u32 %gl_LocalInvocationID
%{p}_col   = OpCompositeExtract %u32 %{p}_gid 0
%{p}_row   = OpCompositeExtract %u32 %{p}_gid 1
%{p}_lx    = OpCompositeExtract %u32 %{p}_lid 0
%{p}_ly    = OpCompositeExtract %u32 %{p}_lid 1
%{p}_lrow  = OpIMul %u32 %{p}_ly %u32_16
%{p}_lidx  = OpIAdd %u32 %{p}_lrow %{p}_lx
%{p}_rowok = OpULessThan %bool %{p}_row {m_id}
%{p}_colok = OpULessThan %bool %{p}_col {n_id}
              OpBranch %{p}_thdr
%{p}_thdr  = OpLabel
%{p}_tv    = OpLoad %u32 %{p}_t
%{p}_tcond = OpULessThan %bool %{p}_tv {k_id}
              OpLoopMerge %{p}_tend %{p}_tcont None
              OpBranchConditional %{p}_tcond %{p}_tbody %{p}_tend
%{p}_tbody = OpLabel
%{p}_ak    = OpIAdd %u32 %{p}_tv %{p}_lx
%{p}_akok  = OpULessThan %bool %{p}_ak {k_id}
%{p}_aok   = OpLogicalAnd %bool %{p}_rowok %{p}_akok
              OpStore %{p}_va %f32_0
              OpSelectionMerge %{p}_amrg None
              OpBranchConditional %{p}_aok %{p}_ald %{p}_amrg
%{p}_ald   = OpLabel
%{p}_arow  = OpIMul %u32 %{p}_row {k_id}
%{p}_aidx  = OpIAdd %u32 %{p}_arow %{p}_ak
%{p}_pa    = OpAccessChain %ptr_f32 %buf_a %u32_0 %{p}_aidx
%{p}_ga    = OpLoad %f32 %{p}_pa
              OpStore %{p}_va %{p}_ga
              OpBranch %{p}_amrg
%{p}_amrg  = OpLabel
%{p}_wga   = OpAccessChain %ptr_wg_f32 %wg_a %{p}_lidx
%{p}_sva   = OpLoad %f32 %{p}_va
              OpStore %{p}_wga %{p}_sva
%{p}_bk    = OpIAdd %u32 %{p}_tv %{p}_ly
%{p}_bkok  = OpULessThan %bool %{p}_bk {k_id}
%{p}_bok   = OpLogicalAnd %bool %{p}_bkok %{p}_colok
              OpStore %{p}_vb %f32_0
              OpSelectionMerge %{p}_bmrg None
              OpBranchConditional %{p}_bok %{p}_bld %{p}_bmrg
%{p}_bld   = OpLabel
%{p}_brow  = OpIMul %u32 %{p}_bk {n_id}
%{p}_bidx  = OpIAdd %u32 %{p}_brow %{p}_col
%{p}_pb    = OpAccessChain %ptr_f32 %buf_b %u32_0 %{p}_bidx
%{p}_gb    = OpLoad %f32 %{p}_pb
              OpStore %{p}_vb %{p}_gb
              OpBranch %{p}_bmrg
%{p}_bmrg  = OpLabel
%{p}_wgb   = OpAccessChain %ptr_wg_f32 %wg_b %{p}_lidx
%{p}_svb   = OpLoad %f32 %{p}_vb
              OpStore %{p}_wgb %{p}_svb
              OpControlBarrier %u32_2 %u32_2 %u32_264
              OpStore %{p}_kk %u32_0
              OpBranch %{p}_khdr
%{p}_khdr  = OpLabel
%{p}_kv    = OpLoad %u32 %{p}_kk
%{p}_kcond = OpULessThan %bool %{p}_kv %u32_16
              OpLoopMerge %{p}_kend %{p}_kcont None
              OpBranchConditional %{p}_kcond %{p}_kbody %{p}_kend
%{p}_kbody = OpLabel
%{p}_ai    = OpIAdd %u32 %{p}_lrow %{p}_kv
%{p}_bkr   = OpIMul %u32 %{p}_kv %u32_16
%{p}_bi    = OpIAdd %u32 %{p}_bkr %{p}_lx
%{p}_psa   = OpAccessChain %ptr_wg_f32 %wg_a %{p}_ai
%{p}_psb   = OpAccessChain %ptr_wg_f32 %wg_b %{p}_bi
%{p}_sa    = OpLoad %f32 %{p}_psa
%{p}_sb    = OpLoad %f32 %{p}_psb
%{p}_prod  = OpFMul %f32 %{p}_sa %{p}_sb
%{p}_prev  = OpLoad %f32 %{p}_acc
%{p}_next  = OpFAdd %f32 %{p}_prev %{p}_prod
              OpStore %{p}_acc %{p}_next
              OpBranch %{p}_kcont
%{p}_kcont = OpLabel
%{p}_knext = OpIAdd %u32 %{p}_kv %u32_1
              OpStore %{p}_kk %{p}_knext
              OpBranch %{p}_khdr
%{p}_kend  = OpLabel
              OpControlBarrier %u32_2 %u32_2 %u32_264
              OpBranch %{p}_tcont
%{p}_tcont = OpLabel
%{p}_tnext = OpIAdd %u32 %{p}_tv %u32_16
              OpStore %{p}_t %{p}_tnext
              OpBranch %{p}_thdr
%{p}_tend  = OpLabel
%{p}_inok  = OpLogicalAnd %bool %{p}_rowok %{p}_colok
              OpSelectionMerge %{p}_smrg None
              OpBranchConditional %{p}_inok %{p}_sdo %{p}_smrg
%{p}_sdo   = OpLabel
%{p}_orow  = OpIMul %u32 %{p}_row {n_id}
%{p}_oidx  = OpIAdd %u32 %{p}_orow %{p}_col
%{p}_fin   = OpLoad %f32 %{p}_acc"
    );
    let stored = if op_kind == IrTensorOpKind::MatmulAdd {
        let _ = writeln!(
            out,
            "%{p}_pbias = OpAccessChain %ptr_f32 %buf_bias %u32_0 %{p}_oidx
%{p}_vbias = OpLoad %f32 %{p}_pbias
%{p}_outv  = OpFAdd %f32 %{p}_fin %{p}_vbias"
        );
        format!("%{p}_outv")
    } else {
        format!("%{p}_fin")
    };
    let _ = writeln!(
        out,
        "%{p}_pc    = OpAccessChain %ptr_f32 %buf_out %u32_0 %{p}_oidx
              OpStore %{p}_pc {stored}
              OpBranch %{p}_smrg
%{p}_smrg  = OpLabel
              OpReturn
              OpFunctionEnd"
    );
}

/// Emits an elementwise kernel over `M x N` elements, one invocation per element (`GlobalInvocationId.x`);
/// invocations past the end of the tensor do nothing.
fn emit_spirv_elemwise(
    out: &mut String,
    fn_id: &str,
    pfx: &str,
    name: &str,
    op_kind: IrTensorOpKind,
    shape: &IrTensorShape,
) {
    let p = pfx;
    let len_id = k_const_ref(shape.m.max(1) * shape.n.max(1));
    let op_instr = match op_kind {
        IrTensorOpKind::Sub => format!("OpFSub %f32 %{p}_va %{p}_vb"),
        IrTensorOpKind::Mul | IrTensorOpKind::Matmul | IrTensorOpKind::MatmulAdd => {
            format!("OpFMul %f32 %{p}_va %{p}_vb")
        }
        IrTensorOpKind::Add => format!("OpFAdd %f32 %{p}_va %{p}_vb"),
    };
    let _ = writeln!(out, "; Elementwise kernel `{name}` ({} elements)", shape.m.max(1) * shape.n.max(1));
    let _ = writeln!(
        out,
        "{fn_id}       = OpFunction %void None %fn_t
%{p}_entry = OpLabel
%{p}_gid   = OpLoad %v3u32 %gl_GlobalInvocationID
%{p}_idx   = OpCompositeExtract %u32 %{p}_gid 0
%{p}_inok  = OpULessThan %bool %{p}_idx {len_id}
              OpSelectionMerge %{p}_smrg None
              OpBranchConditional %{p}_inok %{p}_sdo %{p}_smrg
%{p}_sdo   = OpLabel
%{p}_pa    = OpAccessChain %ptr_f32 %buf_a %u32_0 %{p}_idx
%{p}_pb    = OpAccessChain %ptr_f32 %buf_b %u32_0 %{p}_idx
%{p}_pc    = OpAccessChain %ptr_f32 %buf_out %u32_0 %{p}_idx
%{p}_va    = OpLoad %f32 %{p}_pa
%{p}_vb    = OpLoad %f32 %{p}_pb
%{p}_res   = {op_instr}
              OpStore %{p}_pc %{p}_res
              OpBranch %{p}_smrg
%{p}_smrg  = OpLabel
              OpReturn
              OpFunctionEnd"
    );
}
