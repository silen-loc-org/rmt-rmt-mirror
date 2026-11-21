fun g(x: String): Int = x.length

fun pair(a: String, b: String): String = a + b

fun pick(): Any = ::g

fun pick2(): Any = ::pair

fun main() {
    println(pick())
    println(pick2())
}
