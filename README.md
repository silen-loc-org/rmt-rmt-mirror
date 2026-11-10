# RMT

Respect my time, I do not want to wait anymore for builds in Kotlin... the compiler is too slow.
The goal is clear: rewrite kotlinc in rust to see what we can achieve.

Goals:

- Byte for byte compat
- 4 times faster compile times
- Gradle integration

Non goals:

- Kotlin WASM
- Kotlin JS
- Kotlin Native
- Backwards compatibility
