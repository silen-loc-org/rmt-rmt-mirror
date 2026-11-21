fun String.shout(): String = this + "!"

fun String.len2(): Int = length * 2

fun pick(): Any = String::shout

fun pick2(): Any {
    val f: (String) -> Int = String::len2
    return f
}

fun main() {
    println(pick())
    println(pick2())
}
