// Data classes with a type parameter bounded by a non-null type (copy checks, hashCode without a null
// check) and a List of primitive arrays (no wildcard in the Signature).
data class Labeled<T : Comparable<T>>(val label: String, val value: T)

data class Plain<T>(val item: T)

class Matrix(val rows: List<IntArray>) {
    fun total(): Int = rows.sumOf { it.size }
}

fun sumLongs(xs: List<LongArray>): Long = xs.sumOf { it.size.toLong() }

fun main() {
    val l = Labeled("speed", 3.5)
    println(l)
    println(l.copy(label = "other"))
    println(l.copy(value = 4.5).hashCode() == Labeled("speed", 4.5).hashCode())
    println(Labeled("n", "zed").value.length)
    println(Plain<String?>(null).copy(item = null))
    val rows = ArrayList<IntArray>()
    rows.add(intArrayOf(1, 2))
    rows.add(intArrayOf(3))
    println(Matrix(rows).total())
    println(sumLongs(listOf(longArrayOf(1L, 2L))))
}
