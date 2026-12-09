fun label(i: Int): String = "n$i"

fun twice(i: Int): Long = i.toLong() * 2L

fun main() {
    val f: (Int) -> Int = { it * 5 }
    val b = IntArray(3, f)
    println(b.sum())
    val c = Array(2, ::label)
    println(c.joinToString())
    val d = Array(3, f)
    println(d[2])
    val e = LongArray(2, ::twice)
    println(e[1])
}
