fun pick(): Any = String::isEmpty

fun pick3(): Any {
    val f: (String) -> Int = String::toInt
    return f
}

fun main() {
    println(pick())
    println(pick3())
}
