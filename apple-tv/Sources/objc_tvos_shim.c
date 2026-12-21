#include <objc/message.h>
#include <objc/runtime.h>
#include <stddef.h>
#include <stdint.h>

/*
 * Compatibility shim for Rust `objc 0.2.7` (used by `wgpu-hal` -> `metal 0.32`) on `aarch64-apple-tvos`.
 * `objc 0.2.7` checks `any(target_os = "macos", target_os = "ios")` instead of `target_vendor = "apple"`,
 * emitting GNUstep `objc_msg_lookup` / `objc_msg_lookup_super` calls on tvOS.
 * Mapping them directly to Apple's `class_getMethodImplementation(object_getClass(...), op)` works
 * for both instance and class methods on ARM64 tvOS (where all return types share one ABI).
 */
static uintptr_t psvl_nil_imp(void) {
    return 0;
}

IMP objc_msg_lookup(id receiver, SEL op) {
    if (receiver == nil) {
        return (IMP)psvl_nil_imp;
    }
    return class_getMethodImplementation(object_getClass(receiver), op);
}

IMP objc_msg_lookup_super(struct objc_super *sup, SEL op) {
    if (sup == NULL || sup->receiver == nil) {
        return (IMP)psvl_nil_imp;
    }
    return class_getMethodImplementation(sup->super_class, op);
}
