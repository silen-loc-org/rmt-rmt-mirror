// Histogram and statistics: DoubleArray math, sorted percentiles, Map of Lists, and a generic min/max helper.
import java.util.TreeMap

class Stats(samples: DoubleArray) {
    private val sorted: DoubleArray = samples.copyOf().also { it.sort() }
    val count: Int = samples.size

    val mean: Double = if (count == 0) Double.NaN else samples.sum() / count

    val variance: Double
        get() {
            if (count < 2) return 0.0
            var acc = 0.0
            for (x in sorted) acc += (x - mean) * (x - mean)
            return acc / (count - 1)
        }

    fun percentile(p: Int): Double {
        require(p in 0..100) { "percentile out of range: $p" }
        if (count == 0) return Double.NaN
        val idx = (p * (count - 1)) / 100
        return sorted[idx]
    }

    fun median(): Double = percentile(50)

    fun histogram(buckets: Int, lo: Double, hi: Double): IntArray {
        val out = IntArray(buckets)
        val width = (hi - lo) / buckets
        for (x in sorted) {
            if (x < lo || x >= hi) continue
            val b = ((x - lo) / width).toInt().coerceIn(0, buckets - 1)
            out[b]++
        }
        return out
    }
}

fun <T : Comparable<T>> extremes(items: Iterable<T>): Pair<T, T>? {
    val it = items.iterator()
    if (!it.hasNext()) return null
    var lo = it.next()
    var hi = lo
    while (it.hasNext()) {
        val x = it.next()
        if (x < lo) lo = x
        if (x > hi) hi = x
    }
    return lo to hi
}

fun bars(hist: IntArray): List<String> = hist.mapIndexed { i, n ->
    "%2d | %s (%d)".format(i, "*".repeat(n), n)
}

fun main() {
    val data = doubleArrayOf(3.5, 1.25, 9.0, 4.75, 4.75, 2.0, 7.5, 6.25, 0.5, 8.0)
    val st = Stats(data)
    println("count=${st.count} mean=%.3f".format(st.mean))
    println("variance=%.4f".format(st.variance))
    println("median=${st.median()} p90=${st.percentile(90)} p0=${st.percentile(0)}")
    println(runCatching { st.percentile(101) }.exceptionOrNull()?.message)

    val hist = st.histogram(4, 0.0, 10.0)
    println(hist.toList())
    bars(hist).forEach(::println)

    val empty = Stats(DoubleArray(0))
    println(empty.mean.isNaN())
    println(empty.variance)

    println(extremes(listOf(5, -2, 11, 3)))
    println(extremes(listOf("kiwi", "apple", "mango")))
    println(extremes(emptyList<Int>()))

    val byDecile = TreeMap<Int, MutableList<Double>>()
    for (x in data.sortedArray()) {
        byDecile.getOrPut((x / 2.5).toInt()) { mutableListOf() }.add(x)
    }
    for ((k, v) in byDecile) println("bin $k: $v")
    println(byDecile.firstKey() to byDecile.lastKey())
    println(data.maxOrNull())
    println(data.indices.filter { data[it] > 6.0 })
    println(DoubleArray(3) { it * 0.5 }.toList())
    println(data.count { it == 4.75 })
}
