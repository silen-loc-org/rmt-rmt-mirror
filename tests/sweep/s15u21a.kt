fun main() {
    val words = "one two three two one two".split(" ")
    val sums = words.groupingBy { it }.fold(0) { acc, _ -> acc + 1 }
    println(sums)
    val agg = words.groupingBy { it.length }.aggregate { _, acc: Int?, _, first -> if (first) 1 else acc!! + 1 }
    println(agg)
    val red = words.groupingBy { it.first() }.reduce { _, acc, e -> acc + e }
    println(red)
}
