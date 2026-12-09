fun pick(n: Int, xs: List<String>): Pair<Int, String> = Pair(n, xs.getOrElse(2) { "" })

fun main() {
    println(pick(1, listOf("a", "b", "c")))
}
