// Row 15u5a: constant folding of `Long` and `Double` arithmetic, and a `const val` of a `Short` sum.
const val LIMIT = Short.MAX_VALUE + 0
fun main() {
    println(1L shl 40)
    println(Long.MAX_VALUE / 2)
    println(1.0 / 0)
    println(Char.MAX_VALUE.code)
    println(LIMIT)
}
