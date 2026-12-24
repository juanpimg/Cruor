/* C prototypes for the Cruor Landlock FFI backend (linux/sandbox_linux.c, #33).
 *
 * `blood_cruor_landlock_version` returns the kernel Landlock ABI version, or 0
 * when Landlock is unavailable.
 *
 * `blood_cruor_landlock_apply` installs a deny-by-default filesystem Landlock
 * domain over the paths passed in `buf`: a sequence of
 * [flags:uint8_t][path:NUL] records, where bit 0 = writable, bit 1 = executable,
 * otherwise read-only. `allow_network` is kept for ABI symmetry and ignored
 * (network is denied at the Blood capability layer). Returns 1 on enforcement,
 * 0 when Landlock is unavailable, -1 on error.
 */
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint64_t blood_cruor_landlock_version(void);
int64_t blood_cruor_landlock_apply(
    uint64_t abi,
    const uint8_t *buf,
    uint64_t len,
    uint64_t allow_network
);

#ifdef __cplusplus
}
#endif
