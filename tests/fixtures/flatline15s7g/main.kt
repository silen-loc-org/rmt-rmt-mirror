fun total(xs: MutableList<List<Pair<String, Int>>>): Int {
    return xs.apply { add(listOf("x" to 2)) }.flatten().fold(0) { acc, next -> acc + next.first.length }
}

fun main() {
    println(total(mutableListOf(listOf("ab" to 1))))
}
