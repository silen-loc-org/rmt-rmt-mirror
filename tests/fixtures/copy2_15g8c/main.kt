object SB {
    inline fun <reified T> g(): (String) -> String = { s -> T::class.java.name + s }
}

fun main() {
    val h = SB.g<String>()
    println(h("b"))
}
