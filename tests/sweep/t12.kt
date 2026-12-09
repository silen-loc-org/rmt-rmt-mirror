fun main() { println(listOf(1, 2).joinToString(prefix = "[", postfix = "]", separator = "; ") { "<$it>" }) }
