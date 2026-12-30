// AMD compiler guard, from Tequila's crates/larp-gpu/d3d12ma/seh_guard.c
// (after iceboerg00/larp-amd fdfe2bd via VGLALALA/vodka-rdna bbd26617, GPL-3.0).
// The complete SEH frame stays in C: an exception must never unwind through Rust.
#define COBJMACROS
#include <windows.h>
#include <d3d12.h>
#include <stdint.h>

typedef struct CompilerFault {
    uintptr_t instruction;
    uintptr_t module_base;
    uintptr_t read_address;
} CompilerFault;

// Only the known near-null read of amdxc64 (e.g. of 0x8) qualifies. Writes, execution,
// noncontinuable exceptions and faults anywhere else are left to Windows.
int vcrr_compiler_filter(const EXCEPTION_RECORD *record, HMODULE compiler, CompilerFault *fault) {
    MEMORY_BASIC_INFORMATION region;
    if (!compiler || !record || record->ExceptionCode != EXCEPTION_ACCESS_VIOLATION ||
        record->ExceptionFlags != 0 || record->NumberParameters < 2 ||
        record->ExceptionInformation[0] != 0 || record->ExceptionInformation[1] >= 0x10000 ||
        !VirtualQuery(record->ExceptionAddress, &region, sizeof(region)) ||
        region.Type != MEM_IMAGE || region.AllocationBase != (void *)compiler) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    fault->instruction = (uintptr_t)record->ExceptionAddress;
    fault->module_base = (uintptr_t)compiler;
    fault->read_address = record->ExceptionInformation[1];
    return EXCEPTION_EXECUTE_HANDLER;
}

// The driver may load the DLL lazily inside the first creation, so it is looked for only on a fault.
static int filter(EXCEPTION_POINTERS *ep, CompilerFault *fault) {
    if (ep->ExceptionRecord->ExceptionCode != EXCEPTION_ACCESS_VIOLATION)
        return EXCEPTION_CONTINUE_SEARCH;
    return vcrr_compiler_filter(ep->ExceptionRecord, GetModuleHandleW(L"amdxc64.dll"), fault);
}

// Only the COM call is protected. A fault may leave a partially initialized output.
HRESULT vcrr_guarded_pipeline(ID3D12Device2 *device, const D3D12_PIPELINE_STATE_STREAM_DESC *desc, REFIID iid, void **out,
                                 CompilerFault *fault) {
    __try {
        return ID3D12Device2_CreatePipelineState(device, desc, iid, out);
    } __except (filter(GetExceptionInformation(), fault)) {
        *out = NULL;
        return E_FAIL;
    }
}
