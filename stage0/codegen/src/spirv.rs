use mulk_ast::{BinaryOp, Block, Expr, ExprKind, Item, Module, Stmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpirvOpKind {
    Add,
    Sub,
    Mul,
    Matmul,
}

fn detect_spirv_op_expr(e: &Expr) -> Option<SpirvOpKind> {
    match &e.kind {
        ExprKind::Call { callee, .. } => {
            if let ExprKind::Ident(n) = &callee.kind {
                if n == "matmul" {
                    return Some(SpirvOpKind::Matmul);
                }
            }
            None
        }
        ExprKind::Binary { op, left, right } => match op {
            BinaryOp::Sub => Some(SpirvOpKind::Sub),
            BinaryOp::Mul => Some(SpirvOpKind::Mul),
            BinaryOp::Add => detect_spirv_op_expr(left)
                .or_else(|| detect_spirv_op_expr(right))
                .or(Some(SpirvOpKind::Add)),
            _ => None,
        },
        ExprKind::Paren(inner) => detect_spirv_op_expr(inner),
        _ => None,
    }
}

fn detect_spirv_op_block(b: &Block) -> SpirvOpKind {
    for st in &b.stmts {
        match st {
            Stmt::Let { value, .. }
            | Stmt::Return { value: Some(value), .. }
            | Stmt::Expr { expr: value, .. } => {
                if let Some(op) = detect_spirv_op_expr(value) {
                    return op;
                }
            }
            _ => {}
        }
    }
    SpirvOpKind::Add
}

/// Emits open SPIR-V 1.5 compute shader assembly (Vulkan/GLSL450) lowered from Tensor AST ops.
pub fn emit_spirv(main_module: &Module, imported_modules: &[Module]) -> String {
    let mut entry_name = "mulk_policy_kernel".to_string();
    let mut op_kind = SpirvOpKind::Add;
    for m in imported_modules.iter().chain(std::iter::once(main_module)) {
        for item in &m.items {
            if let Item::Func(f) = item {
                let uses_tensor = f.params.iter().any(|p| p.ty.name == "Tensor")
                    || f.return_type.as_ref().is_some_and(|r| r.name == "Tensor");
                if uses_tensor {
                    entry_name = f.name.clone();
                    op_kind = detect_spirv_op_block(&f.body);
                    break;
                }
            }
        }
    }

    let op_instr = match op_kind {
        SpirvOpKind::Add => "OpFAdd %f32 %val_a %val_b",
        SpirvOpKind::Sub => "OpFSub %f32 %val_a %val_b",
        SpirvOpKind::Mul | SpirvOpKind::Matmul => "OpFMul %f32 %val_a %val_b",
    };

    if op_kind == SpirvOpKind::Matmul {
        return format!(
            "; SPIR-V\n\
             ; Version: 1.5\n\
             ; Generator: mulkc stage0 (tensor GEMM kernel)\n\
             ; Bound: 40\n\
             ; Schema: 0\n\
                           OpCapability Shader\n\
                           OpMemoryModel Logical GLSL450\n\
                           OpEntryPoint GLCompute %main \"{}\" %gl_GlobalInvocationID\n\
                           OpExecutionMode %main LocalSize 16 16 1\n\
                           OpName %main \"{}\"\n\
                           OpDecorate %gl_GlobalInvocationID BuiltIn GlobalInvocationId\n\
                           OpDecorate %buf_a DescriptorSet 0\n\
                           OpDecorate %buf_a Binding 0\n\
                           OpDecorate %buf_b DescriptorSet 0\n\
                           OpDecorate %buf_b Binding 1\n\
                           OpDecorate %buf_out DescriptorSet 0\n\
                           OpDecorate %buf_out Binding 2\n\
             %void       = OpTypeVoid\n\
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
             %u32_4      = OpConstant %u32 4\n\
             %f32_0      = OpConstant %f32 0.0\n\
             %gl_GlobalInvocationID = OpVariable %ptr_in_v3 Input\n\
             %buf_a      = OpVariable %ptr_ssbo StorageBuffer\n\
             %buf_b      = OpVariable %ptr_ssbo StorageBuffer\n\
             %buf_out    = OpVariable %ptr_ssbo StorageBuffer\n\
             %main       = OpFunction %void None %fn_t\n\
             %entry      = OpLabel\n\
             %acc        = OpVariable %ptr_fn_f32 Function\n\
             %k          = OpVariable %ptr_fn_u32 Function\n\
                           OpStore %acc %f32_0\n\
                           OpStore %k %u32_0\n\
             %gid_v      = OpLoad %v3u32 %gl_GlobalInvocationID\n\
             %idx        = OpCompositeExtract %u32 %gid_v 0\n\
                           OpBranch %loop_hdr\n\
             %loop_hdr   = OpLabel\n\
             %k_val      = OpLoad %u32 %k\n\
             %cond       = OpULessThan %bool %k_val %u32_4\n\
                           OpLoopMerge %loop_end %loop_cont None\n\
                           OpBranchConditional %cond %loop_body %loop_end\n\
             %loop_body  = OpLabel\n\
             %ptr_a      = OpAccessChain %ptr_f32 %buf_a %u32_0 %idx\n\
             %ptr_b      = OpAccessChain %ptr_f32 %buf_b %u32_0 %k_val\n\
             %val_a      = OpLoad %f32 %ptr_a\n\
             %val_b      = OpLoad %f32 %ptr_b\n\
             %prod       = OpFMul %f32 %val_a %val_b\n\
             %prev       = OpLoad %f32 %acc\n\
             %next_acc   = OpFAdd %f32 %prev %prod\n\
                           OpStore %acc %next_acc\n\
                           OpBranch %loop_cont\n\
             %loop_cont  = OpLabel\n\
             %k_next     = OpIAdd %u32 %k_val %u32_1\n\
                           OpStore %k %k_next\n\
                           OpBranch %loop_hdr\n\
             %loop_end   = OpLabel\n\
             %final      = OpLoad %f32 %acc\n\
             %ptr_c      = OpAccessChain %ptr_f32 %buf_out %u32_0 %idx\n\
                           OpStore %ptr_c %final\n\
                           OpReturn\n\
                           OpFunctionEnd\n",
            entry_name, entry_name
        );
    }

    format!(
        "; SPIR-V\n\
         ; Version: 1.5\n\
         ; Generator: mulkc stage0\n\
         ; Bound: 32\n\
         ; Schema: 0\n\
                       OpCapability Shader\n\
                       OpMemoryModel Logical GLSL450\n\
                       OpEntryPoint GLCompute %main \"{}\" %gl_GlobalInvocationID\n\
                       OpExecutionMode %main LocalSize 64 1 1\n\
                       OpName %main \"{}\"\n\
                       OpDecorate %gl_GlobalInvocationID BuiltIn GlobalInvocationId\n\
                       OpDecorate %buf_a DescriptorSet 0\n\
                       OpDecorate %buf_a Binding 0\n\
                       OpDecorate %buf_b DescriptorSet 0\n\
                       OpDecorate %buf_b Binding 1\n\
                       OpDecorate %buf_out DescriptorSet 0\n\
                       OpDecorate %buf_out Binding 2\n\
         %void       = OpTypeVoid\n\
         %fn_t       = OpTypeFunction %void\n\
         %u32        = OpTypeInt 32 0\n\
         %f32        = OpTypeFloat 32\n\
         %v3u32      = OpTypeVector %u32 3\n\
         %ptr_in_v3  = OpTypePointer Input %v3u32\n\
         %r_arr_f32  = OpTypeRuntimeArray %f32\n\
         %ssbo       = OpTypeStruct %r_arr_f32\n\
         %ptr_ssbo   = OpTypePointer StorageBuffer %ssbo\n\
         %ptr_f32    = OpTypePointer StorageBuffer %f32\n\
         %u32_0      = OpConstant %u32 0\n\
         %gl_GlobalInvocationID = OpVariable %ptr_in_v3 Input\n\
         %buf_a      = OpVariable %ptr_ssbo StorageBuffer\n\
         %buf_b      = OpVariable %ptr_ssbo StorageBuffer\n\
         %buf_out    = OpVariable %ptr_ssbo StorageBuffer\n\
         %main       = OpFunction %void None %fn_t\n\
         %entry      = OpLabel\n\
         %gid_v      = OpLoad %v3u32 %gl_GlobalInvocationID\n\
         %idx        = OpCompositeExtract %u32 %gid_v 0\n\
         %ptr_a      = OpAccessChain %ptr_f32 %buf_a %u32_0 %idx\n\
         %ptr_b      = OpAccessChain %ptr_f32 %buf_b %u32_0 %idx\n\
         %ptr_c      = OpAccessChain %ptr_f32 %buf_out %u32_0 %idx\n\
         %val_a      = OpLoad %f32 %ptr_a\n\
         %val_b      = OpLoad %f32 %ptr_b\n\
         %res        = {}\n\
                       OpStore %ptr_c %res\n\
                       OpReturn\n\
                       OpFunctionEnd\n",
        entry_name, entry_name, op_instr
    )
}
