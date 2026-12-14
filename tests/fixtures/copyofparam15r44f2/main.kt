fun g1(s: DoubleArray): Int {
    val t = s.copyOf()
    return t.size
}

fun g2(s: DoubleArray) {
    println(s.copyOf().toList())
}

fun main() {
    g1(doubleArrayOf(1.0))
    g2(doubleArrayOf(1.0))
}
