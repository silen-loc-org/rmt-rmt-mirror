fun ext(x: Int): Int = x + 1
fun dx(x: Double): Double = x * 2.0
fun lx(x: Long): Long = x * 2L
fun Int.dbl(): Int = this * 2

fun a(m: HashMap<String, Int>): Long = m.entries.sumOf { it.value.toLong() }
fun b(m: HashMap<String, Int>): Double = m.entries.sumOf { it.value * 1.5 }
fun c(m: HashMap<String, Int>): Int = m.entries.sumOf { ext(it.value) }
fun d(m: HashMap<String, Long>): Long = m.entries.sumOf { it.value + 1L }
fun e(m: HashMap<String, Double>): Double = m.entries.sumOf { it.value * 2.0 }
fun f(m: HashMap<String, Int>): String = m.entries.joinToString { it.value.toString() }
fun h(m: HashMap<String, Int>): Int = m.entries.sumOf { it.value.coerceAtLeast(0) }
fun i(m: HashMap<String, Double>): Double = m.entries.sumOf { 2.0 + it.value }
fun j(m: HashMap<String, Long>): Long = m.entries.sumOf { 1L + it.value }
fun k(m: HashMap<String, Long>): Long = m.entries.sumOf { lx(it.value) }
fun l(m: HashMap<String, Double>): Double = m.entries.sumOf { dx(it.value) }
fun n(m: HashMap<String, Int>): Int = m.entries.sumOf { it.value.dbl() }
fun o(m: HashMap<String, Int>): Int = m.entries.sumOf { 5.coerceAtLeast(it.value) }

fun main() {
    val m = HashMap<String, Int>()
    m["a"] = 3
    m["b"] = -2
    val l2 = HashMap<String, Long>()
    l2["a"] = 4L
    val d2 = HashMap<String, Double>()
    d2["a"] = 2.5
    println(a(m))
    println(b(m))
    println(c(m))
    println(d(l2))
    println(e(d2))
    println(f(m).length)
    println(h(m))
    println(i(d2))
    println(j(l2))
    println(k(l2))
    println(l(d2))
    println(n(m))
    println(o(m))
}
