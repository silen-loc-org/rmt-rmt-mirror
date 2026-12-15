// `LongArray.getOrElse` with a constant `Long` lambda (row 15u45ab): the lambda's `5L` is a primitive with no box,
// so the library's `checkcast Number; longValue` after its `invoke` goes. Both in-bounds and out-of-bounds indexes.
fun main() {
    val inb = System.getenv("RMT_NOPE_15U45AB")?.length ?: 1
    val out = System.getenv("RMT_NOPE_15U45AB")?.length ?: 3
    println(longArrayOf(1L, 2L).getOrElse(out) { 5L })
    println(longArrayOf(1L, 2L).getOrElse(inb) { 5L })
    val v = longArrayOf(1L, 2L).getOrElse(out) { 5L }
    println(v)
    val w = longArrayOf(1L, 2L).getOrElse(inb) { 5L }
    println(w + 1L)
    println(longArrayOf(1L, 2L).getOrElse(out) { 5L } + 2L)
    println(longArrayOf(1L, 2L).getOrElse(0) { 5L })
    println(longArrayOf(1L, 2L).getOrElse(out) { 0L })
    println(longArrayOf(1L, 2L).getOrElse(out) { -5L })
    println(longArrayOf(1L, 2L).getOrElse(out) { 5000000000L })
    println(longArrayOf(1L, 2L).getOrElse(out) { it.toLong() })
    println(longArrayOf(1L, 2L).getOrElse(out) { it.toLong() + 5L })
    println(longArrayOf(1L, 2L).getOrElse(out) { 5.0.toLong() })
    println(longArrayOf(1L, 2L).getOrElse(out) { 5L + 1L })
    println(longArrayOf(1L, 2L).getOrElse(out) { if (out > 1) 5L else 6L })
    println(longArrayOf(1L, 2L).getOrElse(out) { _ -> 5L })
    println("${longArrayOf(1L, 2L).getOrElse(out) { 5L }}")
    val a = longArrayOf(1L, 2L)
    println(a.getOrElse(out) { 5L })
    if (v > 1L) println(v)
    println(listOf(1L, 2L).getOrElse(out) { 5L })
    println(doubleArrayOf(1.0, 2.0).getOrElse(out) { 5.0 })
    println(intArrayOf(1, 2).getOrElse(out) { 5 })
    println(floatArrayOf(1f, 2f).getOrElse(out) { 5f })
}
