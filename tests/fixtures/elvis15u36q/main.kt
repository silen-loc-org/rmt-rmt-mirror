// An elvis of a generic call's `Long?` result (`minOrNull` is `T?` with `T : Comparable<T>`, erased to `Comparable`),
// with a primitive right side: the left is cast to `Long`, then unboxed where it is not null.
fun main() {
    println(listOf(3L, -1L).minOrNull() ?: 0L)
    val xs = listOf(8L, 2L)
    println(xs.maxOrNull() ?: -1L)
    println(listOf(4, 9).minOrNull() ?: 0)
}
