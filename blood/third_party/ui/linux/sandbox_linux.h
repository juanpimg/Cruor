/* C prototypes for the Cruor Landlock FFI backend (linux/sandbox_linux.c, #33).
 *
 * `blood_cruor_landlock_version` returns the kernel Landlock ABI version, or 0
 * when Landlock is unavailable.
 *
 * `blood_cruor_landlock_apply` installs a deny-by-default Landlock domain over
 * the paths passed in `buf`: a sequence of
 * [flags:uint8_t][path:NUL] records, where bit 0 = writable, bit 1 = executable,
 * otherwise read-only. When `allow_network == 0` and the kernel ABI >= 4,
 * `handled_access_net` handles TCP bind/connect with no allow rules, denying
 * network access; ABI < 4 fails closed with -2 instead of installing a
 * filesystem-only domain. When `allow_network != 0`, `handled_access_net` is 0
 * and network stays unrestricted.
 *
 * Returns 1 (filesystem + network enforced), 2 (filesystem only),
 * 0 (Landlock unavailable), -1 (error), or -2 (network denial unsupported).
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
