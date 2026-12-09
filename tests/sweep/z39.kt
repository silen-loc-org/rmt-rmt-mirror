// Generic data classes and a generic class with a private MutableList of pairs: component destructuring of Int/Long
// data, Triple and Pair destructuring, a Table<K, V> over primitives, an extension on Stat<T : Number>.
data class Stat<T>(val label: String, val value: T)

fun <T : Number> Stat<T>.scaled(k: Int): Double = value.toDouble() * k

class Table<K, V>(private val rows: MutableList<Pair<K, V>> = mutableListOf()) {
    fun put(k: K, v: V) {
        rows.add(k to v)
    }

    fun values(): List<V> = rows.map { it.second }

    fun firstKey(): K = rows.first().first
}

fun split3(p: Triple<Int, Long, Double>): String {
    val (a, b, c) = p
    return "$a/$b/$c"
}

fun main() {
    val s1 = Stat("int", 5)
    val s2 = Stat("long", 6_000_000_000L)
    val (lbl, v) = s1
    println("$lbl $v")
    println(s1.scaled(3))
    println(s2.scaled(2))
    println(s2.value + s1.value)
    val t = Table<String, Int>()
    t.put("a", 1)
    t.put("b", 20)
    println(t.values().sum())
    println(t.firstKey().length)
    val tl = Table<Int, Long>()
    tl.put(3, 4L)
    println(tl.values().single() * 2)
    val p = Pair(7, 8L)
    val (x, y) = p
    println(x * y)
    println(split3(Triple(1, 2L, 3.5)))
    val (q, r) = 17 to 5
    println(q / r + q % r)
    val list = listOf(Pair(1, 'a'), Pair(2, 'b'))
    for ((n, ch) in list) print("$n$ch ")
    println()
    val m = mapOf(1 to 2.0, 3 to 4.5)
    for ((k, vv) in m) println(k + vv)
    println(Stat("nested", Stat("in", 2L)).value.value * 3)
}
