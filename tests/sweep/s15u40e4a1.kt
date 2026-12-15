@JvmInline
value class Qty(val n: Int)

class Box<T>(val v: T)

fun main() {
    val xs = listOf(Qty(1), Qty(2))
    xs.forEach { val a: Any = when (it.n) { 1 -> it; else -> "x" }; println(a) }
    xs.forEach { val a: Any = if (it.n == 1) it else "x"; println(a) }
    xs.forEach { val a: Any = when { it.n == 1 -> it; else -> 2 }; println(a) }
    xs.forEach { val o: Any? = it; println(o) }
    xs.forEach { println(listOf<Any>(it)) }
    val ys: List<Qty?> = listOf(Qty(1), null)
    ys.forEach { println(it?.n) }
    ys.forEach { val q = it ?: Qty(0); println(q.n) }
    xs.forEach { val p = Pair(it, it); println(p) }
    xs.forEach { val b = Box<Qty>(it); println(b.v.n) }
    val m = mutableListOf<Any>()
    xs.forEach { m.add(it) }
    println(m)
    xs.forEach { println(setOf(it)) }
    xs.forEach { println(it.toString()) }
    xs.forEach { println(it.hashCode()) }
    xs.forEach { println(listOf(it).contains(it)) }
}
