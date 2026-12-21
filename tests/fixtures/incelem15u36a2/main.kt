class H(val a: IntArray) {
    fun bump(i: Int) { a[i]++ }
    fun pre(i: Int): Int = ++a[i]
}

class K(var a: LongArray)

fun bumpLong(h: K, i: Int) { h.a[i]++ }
fun postLong(h: K, i: Int): Long = h.a[i]++
fun arr(): LongArray = LongArray(3)
fun bumpCall(i: Int) { arr()[i]++ }
var g = IntArray(3)
fun bumpGlobal(i: Int) { g[i]++ }
fun sumIdx(h: K, i: Int, j: Int) { h.a[i + j]++ }
fun callIdx(i: Int, j: Int): Long = arr()[i + j]++
fun twice(h: K, i: Int) { h.a[i]++; h.a[i]-- }

fun main() {
    val h = H(intArrayOf(1, 2, 3))
    h.bump(1)
    println(h.a.toList())
    println(h.pre(2))
    val k = K(longArrayOf(1L, 2L, 3L))
    bumpLong(k, 0)
    println(postLong(k, 1))
    sumIdx(k, 0, 1)
    twice(k, 2)
    println(k.a.toList())
    bumpCall(1)
    println(callIdx(0, 1))
    bumpGlobal(2)
    println(g.toList())
}
