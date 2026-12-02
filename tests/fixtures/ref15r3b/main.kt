fun greet(name: String): String = "hi $name"

fun main() {
    val f = ::greet
    println(f("x"))
}
