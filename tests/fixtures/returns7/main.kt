fun greeting(name: String): String {
    return "Hello, $name"
}

fun twice(n: Int): Int = n * 2

fun label(n: Int): String = "n=$n"

fun main() {
    println(greeting("Ada"))
    println(twice(21))
    println(label(3))
}
