fun cap(s: String) = s.replaceFirstChar(Char::uppercaseChar)

fun capLambda(s: String) = s.replaceFirstChar { it.uppercaseChar() }

fun main() {
    println(cap("hello"))
    println(capLambda("world"))
}
