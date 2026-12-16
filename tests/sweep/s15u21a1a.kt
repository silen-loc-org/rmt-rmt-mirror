fun counts(words: List<String>): Map<String, Int> {
    var prefix = "p"
    val grouped = words.groupingBy { prefix + it }.eachCount()
    prefix = "q"
    return grouped
}

fun sortedCopy(words: List<String>): List<String> {
    var suffix = "!"
    val sorted = words.sortedBy { it + suffix }
    suffix = "?"
    return sorted
}

fun main() {
    var prefix = "p"
    val counts = "a b a c".split(" ").groupingBy { prefix + it }.eachCount()
    println(counts.toSortedMap())
    prefix = "q"
    println(prefix)
    var n = 1
    val m = listOf("x", "y", "x").groupingBy { n.toString() + it }.eachCount()
    n = 2
    println(m.toSortedMap())
    println(n)
    println(counts("b a b".split(" ")).toSortedMap())
    println(sortedCopy(listOf("b", "a")))
}
