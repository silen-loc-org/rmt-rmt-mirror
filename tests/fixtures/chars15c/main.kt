fun isX(c: Char): Int {
    if (c == 'x') return 1
    return 2
}

fun greet(name: String): String = "hi ${name}!"

fun main() {
    println('a')
    println('\'')
    println(isX('x'))
    println(greet("bo"))
    println("tab\tend\u0041")
}
