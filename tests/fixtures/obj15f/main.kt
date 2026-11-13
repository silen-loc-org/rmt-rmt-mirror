object Greeter {
    fun greet(name: String): String = "hi $name"
}

fun main() {
    println(Greeter.greet("bo"))
}
