fun show(x: Long) = println(x)

fun <T> pick(a: T, b: T): T = b

fun main() {
    val m = mapOf("a" to 1, "b" to 2L)
    show(m["a"]!!)
    val v = m["b"]
    println(v)
    for ((k, x) in m) show(x)
    val mm = mapOf("b" to 2L, "a" to 1)
    val n = mapOf("a" to 1, "b" to "x")
    val o = listOf(1 to "a", 2L to 3)
    val p = mapOf(1 to "a", "b" to 2L)
    val q = mapOf("a" to 1, "b" to 2L, "c" to 3)
    val r = setOf("a" to 1, "b" to 2L)
    val s = mapOf("a" to 1, "b" to 2.0)
    val t = listOf(1, 2.toShort())
    val u = mapOf("a" to 1, "b" to 2.toByte())
    val w = hashMapOf("a" to 1, "b" to 2L)
    val x = pick("a" to 1, "b" to 2L)
    val y = listOf(Pair(1, "a"), 2L to "b")
    val z = listOf(1, 2L, 3)
    val a = listOf(1, 2)
    val b = mapOf("a" to 1)
    val c = arrayOf(1, 2L)
    val d = listOf(1, 2.0)
    val e = pick(1, 2L)
    println(listOf(mm, n, o, p, q, r, s, t, u, w, x, y, z, a, b, d, e))
    println(c.size)
}
