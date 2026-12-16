fun main() {
    val xs = listOf(1, 2, 3, 4)
    println(xs.runningFold(0) { acc, x -> acc + x })
    println(xs.runningFold(1) { acc, x -> acc * x }.size)
    val s = listOf("a", "bb").runningFold("") { acc, x -> acc + x }
    println(s)
    var total = 0
    for (v in xs.runningFold(10L) { acc, x -> acc + x }) total += v.toInt()
    println(total)
}
