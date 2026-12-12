// Destructured `for` over a SortedMap, a NavigableMap and a TreeMap with primitive values: the value is a platform
// `Integer`, `Long` or `Double` (kept as its wrapper), used in println, in arithmetic, in a template and in a sum.
import java.util.NavigableMap
import java.util.SortedMap
import java.util.TreeMap

class Stock(val counts: SortedMap<String, Int>, val weights: NavigableMap<String, Long>) {
    fun report(): String {
        val out = StringBuilder()
        for ((name, count) in counts) {
            out.append("$name=$count;")
            if (count > 1) out.append("many;")
        }
        for ((name, w) in weights) println("$name w=$w")
        return out.toString()
    }

    fun total(): Long {
        var sum = 0L
        for ((_, w) in weights) sum += w
        return sum
    }

    fun doubled(): List<Int> {
        val res = mutableListOf<Int>()
        for ((_, c) in counts) res.add(c * 2)
        return res
    }
}

fun scale(m: SortedMap<String, Double>, k: Double) {
    for ((key, v) in m) println("$key ${v * k}")
}

fun keysOf(m: TreeMap<String, Int>): String {
    var s = ""
    for ((k, v) in m) s += k + v
    return s
}

fun main() {
    val counts = TreeMap<String, Int>()
    counts["pear"] = 3
    counts["apple"] = 1
    counts["fig"] = 2
    val weights = TreeMap<String, Long>()
    weights["b"] = 10L
    weights["a"] = 20L
    val s = Stock(counts, weights)
    println(s.report())
    println(s.total())
    println(s.doubled())
    val ds = TreeMap<String, Double>()
    ds["x"] = 1.5
    ds["y"] = 2.25
    scale(ds, 2.0)
    println(keysOf(TreeMap(counts)))
    val nav: NavigableMap<String, Int> = counts
    for ((k, v) in nav) println(k.length + v)
}
