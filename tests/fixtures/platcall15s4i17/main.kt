fun ai(n: Int) = Integer.valueOf(n)

fun list(n: Int): List<Int> = listOf(ai(n))

fun pair(n: Int): Pair<Int, Int> = Pair(ai(n), ai(n + 1))

fun main() {
    println(list(4))
    println(pair(4))
}
