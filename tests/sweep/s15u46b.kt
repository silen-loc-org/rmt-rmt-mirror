// Array literal arguments of generic calls: the temporaries of earlier literals are free for later ones.
fun <T> interleave(a: Array<T>, b: Array<T>): List<T?> {
    val out = arrayOfNulls<Any?>(a.size + b.size)
    for (i in a.indices) {
        out[2 * i] = a[i]
        if (i < b.size) out[2 * i + 1] = b[i]
    }
    @Suppress("UNCHECKED_CAST")
    return (out as Array<T?>).toList()
}

fun <T : Comparable<T>> largest(a: Array<T>): T? {
    if (a.isEmpty()) return null
    var best = a[0]
    for (x in a) if (x > best) best = x
    return best
}

fun main() {
    println(interleave(arrayOf(1, 2), arrayOf(10, 20, 30)))
    println(interleave(arrayOf("p"), arrayOf("q", "r")))
    println(largest(arrayOf<Long>()))
    println(largest(arrayOf(3, 11, 7)))
    println(largest(arrayOf("pear", "fig")))
    val n = interleave(arrayOf(1), arrayOf(2)).size
    println(n)
}
