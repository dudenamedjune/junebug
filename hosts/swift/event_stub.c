/* jb_event is optional in ABI v1. The emitted Swift file still references it
 * from JunebugModule.send, so a module that does not export the symbol fails
 * to link. This weak definition satisfies that reference. A module that does
 * export jb_event supplies the strong symbol and this definition is unused.
 * See hosts/swift/BUGS.md.
 */
#include <stdint.h>

__attribute__((weak)) void jb_event(const uint8_t *bytes, int32_t len) {
    (void)bytes;
    (void)len;
}
