fun main() {
    val cmp = Comparator<Int> { a, b -> if (a > b) 1 else -1 }
    println(listOf(1, 5, 3).sortedWith(cmp))
    val c2 = Comparator<Long> { a, b -> 0 }
    println(c2.compare(1L, 2L))
}
