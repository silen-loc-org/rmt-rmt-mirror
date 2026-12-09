fun main() { val words = listOf("apple", "bob", "kayak", "x"); println(words.filter { it == it.reversed() }); println(words.map { it.length }.sorted()) }
