// `inv()` of Int and Long constants and the bitwise operators on the folded results: all are
// @IntrinsicConstEvaluation members of Int and Long (libraries/stdlib/src/kotlin/Primitives.kt).
fun main() {
    println(0xAB.inv())
    println(0xAB.inv() and 0xFF)
    println(1.inv())
    println(-1L.inv())
    println(5L.inv() and 7L)
    println(Int.MAX_VALUE.inv())
    println(Long.MIN_VALUE.inv())
    println(0xAB and 0xFF)
    println(0xAB or 0x100)
    println(1 shl 33)
}
