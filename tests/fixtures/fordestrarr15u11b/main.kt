// A destructured `for` over an array of data classes or pairs: kotlinc indexes the array, and the element is a
// temporary read by each component (`aaload; astore; aload; component1`).
data class P(val x: Int, val y: String, val z: Long)

fun first(arr: Array<Pair<Int, String>>): String {
    var out = ""
    for ((a, b) in arr) out += "$a$b"
    return out
}

fun sumPairs() {
    for ((a, b) in arrayOf(Pair(1, 2))) println(a + b)
}

fun fields() {
    for ((x, y, z) in arrayOf(P(1, "a", 2L))) println("$x$y$z")
}

fun stopAt() {
    val pairs = arrayOf(Pair(1, "a"), Pair(2, "b"))
    for ((a, b) in pairs) {
        if (a > 1) break
        println("$a$b")
    }
}

fun second() {
    for ((_, b) in arrayOf(Pair(1, 2))) println(b)
}

fun main() {
    sumPairs()
    fields()
    stopAt()
    second()
    println(first(arrayOf(Pair(1, "a"), Pair(2, "b"))))
}
