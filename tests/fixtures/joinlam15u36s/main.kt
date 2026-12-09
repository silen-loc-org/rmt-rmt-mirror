fun main() {
    val text = "alpha,beta;;gamma,  delta"
    println(text.split(Regex("[,;]+")).joinToString("|") { it.take(3) })
    println(listOf(7, 42).joinToString(", ") { "<$it>" })
    println(listOf(7, 42).joinToString(separator = " / ", prefix = "<", postfix = ">") { "$it" })
}
