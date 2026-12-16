fun main() {
    println(listOf(1, 2, 3, 4).runningFold(0) { acc, x -> acc + x })
}
