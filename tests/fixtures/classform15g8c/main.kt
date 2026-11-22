object SB {
    inline fun f(x: String, n: Int): (String) -> String = { s -> s + x + n }
}

fun main() {
    println("a")
}
