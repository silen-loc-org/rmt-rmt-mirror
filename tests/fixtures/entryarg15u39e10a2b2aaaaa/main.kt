fun ext(x: Int): Int = x + 1
fun dx(x: Double): Double = x * 2.0
fun lx(x: Long): Long = x * 2L
fun Int.dbl(): Int = this * 2

fun argInt(m: HashMap<String, Int>): Int = m.entries.sumOf { ext(it.value) }
fun argLong(m: HashMap<String, Long>): Long = m.entries.sumOf { lx(it.value) }
fun argDouble(m: HashMap<String, Double>): Double = m.entries.sumOf { dx(it.value) }
fun recvInt(m: HashMap<String, Int>): Int = m.entries.sumOf { it.value.dbl() }
fun recvCoerce(m: HashMap<String, Int>): Int = m.entries.sumOf { it.value.coerceAtLeast(0) }
fun leftDouble(m: HashMap<String, Double>): Double = m.entries.sumOf { it.value * 2.0 }
fun rightLong(m: HashMap<String, Long>): Long = m.entries.sumOf { 1L + it.value }

fun main() {
    val m = HashMap<String, Int>()
    m["a"] = 3
    val l = HashMap<String, Long>()
    l["a"] = 4L
    val d = HashMap<String, Double>()
    d["a"] = 2.5
    println(argInt(m))
    println(argLong(l))
    println(argDouble(d))
    println(recvInt(m))
    println(recvCoerce(m))
    println(leftDouble(d))
    println(rightLong(l))
}
