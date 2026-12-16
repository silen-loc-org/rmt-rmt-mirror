fun main() {
    var prefix = "p"
    val counts = "a b a c".split(" ").groupingBy { prefix + it }.eachCount()
    println(counts.toSortedMap())
    prefix = "q"
    println(prefix)
}
