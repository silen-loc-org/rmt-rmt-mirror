class Greeter {
    fun greet(name: String): String = "Hello, $name"
    fun twice(n: Int): Int = n * 2
}

fun main() {
    println(Greeter().greet("Ada"))
    println(Greeter().twice(21))
}
