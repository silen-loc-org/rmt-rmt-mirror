object SB {
    inline fun f(): (String) -> String = { s -> s + "y" }
    inline fun <reified T> g(): (String) -> String = { s -> T::class.java.name + s }
}

fun main() {
    println("a")
}
