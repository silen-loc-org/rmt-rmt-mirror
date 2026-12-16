fun main() {
    var prefix = "z"
    val s = "b a c".split(" ")
    val sorted = s.sortedBy { prefix + it }
    val sortedDesc = s.sortedByDescending { prefix + it }
    val cmp = compareBy<String> { prefix + it }
    val cmpDesc = compareByDescending<String> { prefix + it }
    val thenCmp = compareBy<String> { it.length }.thenBy { prefix + it }
    prefix = "y"
    println(sorted)
    println(sortedDesc)
    println(s.sortedWith(cmp))
    println(s.sortedWith(cmpDesc))
    println(s.sortedWith(thenCmp))
    println(s.maxByOrNull { prefix + it })
}
