// A value class over an IntArray: an operator get, boxing into Any, and the hashCode of the value.
@JvmInline
value class Row3(val v: IntArray) {
    operator fun get(i: Int): Int = v[i]
}

fun main() {
    val r = Row3(intArrayOf(9, 8))
    println(r[1])
    val boxed: Any = r
    println(boxed)
    println(boxed.hashCode() == r.hashCode())
    println(r.v.size)
}
