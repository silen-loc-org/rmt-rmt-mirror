fun main() {
    val a = Array(4) { i ->
        val sq = i * i
        sq + 1
    }
    println(a.joinToString())
}
