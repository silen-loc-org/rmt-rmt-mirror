object SB {
    inline fun f(x: String): (String) -> String = { s -> s + x }
}

fun main() {
    val h = SB.f("a")
    println(h("b"))
}
