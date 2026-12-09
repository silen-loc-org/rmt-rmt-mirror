// Array<Long> and Array<Double>: compound assignment, fold, generic average over Number.
fun <T : Number> avg(xs: Array<T>): Double {
    var s = 0.0
    for (x in xs) s += x.toDouble()
    return s / xs.size
}

fun scale(xs: Array<Long>, k: Long) {
    for (i in xs.indices) xs[i] = xs[i] * k
}

fun main() {
    val longs: Array<Long> = arrayOf(1L, 2L, 3_000_000_000L)
    scale(longs, 4L)
    println(longs.joinToString(" "))
    longs[0] += 5L
    println(longs[0])
    val total = longs.fold(0L) { acc, v -> acc + v }
    println(total)
    val ds: Array<Double> = Array(3) { it * 1.5 }
    println(ds.toList())
    println(avg(ds))
    println(avg(longs))
    ds[2] = ds[2] / 2
    println(ds[2] > ds[1])
    val mixed = arrayOf(1.25, 2.5)
    println(mixed.sum())
    println(ds.max() + mixed[0])
    var m = longs[1]
    m = m shl 2
    println(m)
}
