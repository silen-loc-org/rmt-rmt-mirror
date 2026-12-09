fun total(): Int {
    val xs = listOf("a", "bc")
    return xs.fold(0) { acc, s -> acc + s.length }
}

fun split(xs: MutableList<Pair<String, Int>>): Int {
    val ys = xs.apply { add("x" to 2) }
    return ys.fold(0) { acc, next -> acc + next.first.length }
}

fun main() {
    println(total())
    println(split(mutableListOf("ab" to 1)))
}
