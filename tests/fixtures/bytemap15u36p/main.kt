// An inline `map` over a `ByteArray` and a `ShortArray`: the lambda's parameter is a `Byte` or a `Short`, read from the
// erased element with its own accessor (`byteValue`, `shortValue`), and its result is an `Int`.
fun main() {
    val bytes = byteArrayOf(100, 100, 100, -128)
    println(bytes.map { it.toInt() and 0xFF })
    val shorts = shortArrayOf(7, -3)
    println(shorts.map { it + 1 })
}
