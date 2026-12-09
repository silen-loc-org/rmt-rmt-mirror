fun a(): String {
    println("a")
    return "["
}

fun main() {
    println(listOf(1, 2).joinToString(prefix = "[", postfix = "]", separator = "; ") { "<$it>" })
    println(listOf(1, 2).joinToString(prefix = "[", separator = "; ") { "<$it>" })
    println(listOf(1, 2).joinToString(prefix = a(), separator = "; ") { "<$it>" })
}
