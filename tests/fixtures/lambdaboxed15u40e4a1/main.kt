@JvmInline
value class Qty(val n: Int)

fun main() {
    val xs = listOf(Qty(1), Qty(2))
    xs.forEach { val a: Any = when (it.n) { 1 -> it; else -> "x" }; println(a) }
    xs.forEach { val a: Any = if (it.n == 1) it else "x"; println(a) }
    val ys: List<Qty?> = listOf(Qty(1), null)
    ys.forEach { println(it?.n) }
    xs.forEach { val p = Pair(it, it); println(p) }
    xs.forEach { println(listOf(it).contains(it)) }
}
