fun pick(n: Int): String {
    return when {
        n == 1 -> "a"
        n == 2 || n == 5 -> "b"
        n == 100 -> "c"
        else -> "d"
    }
}
fun main() { println(pick(1)); println(pick(5)); println(pick(7)) }
