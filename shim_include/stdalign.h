/* stdalign.h shim for MSVC 2019 which supports C11 but lacks this header */
#ifndef __STDALIGN_H
#define __STDALIGN_H

#ifndef __cplusplus
#ifdef _MSC_VER
#define alignas(x) __declspec(align(x))
#define alignof __alignof
#else
#define alignas _Alignas
#define alignof _Alignof
#endif
#define __alignas_is_defined 1
#define __alignof_is_defined 1
#endif

#endif /* __STDALIGN_H */
