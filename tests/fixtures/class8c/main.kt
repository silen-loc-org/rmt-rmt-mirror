class Greeter(val name: String) {
    fun greet(): String = "Hello, $name"
}

fun main() {
    println(Greeter("Ada").greet())
}
