fun main() {
    var prefix = "z"
    var calls = 0
    val words = "b a c".split(" ")
    val byPrefix = compareBy<String> { calls += 1; prefix + it }
    prefix = "y"
    println(words.sortedWith(byPrefix))
    println(words.sortedBy { prefix + it })
    println(words.sortedByDescending { prefix + it })
    println(words.sortedWith(compareByDescending<String> { prefix + it }))
    println(words.sortedWith(compareBy<String> { it.length }.thenBy { prefix + it }))
    println(words.maxByOrNull { prefix + it })
    println(calls)
}
